//! O log de Replay: um arquivo JSON Lines (um objeto JSON por linha) com o
//! cabeçalho da execução e um evento por Ponto de suspensão já atingido.
//!
//! O arquivo só cresce. Cada linha é gravada de uma vez e forçada para o disco
//! antes de a execução seguir, então uma queda no meio da escrita só pode
//! estragar a última.
//!
//! Na retomada, o Workflow roda de novo desde o início, e cada Ponto de
//! suspensão consome o próximo evento do log. Se o evento não é o que o código
//! pediria agora, o log conta a história de outro programa, e seguir daria um
//! resultado que nenhuma das duas versões produziria: é um
//! [`ReplayDivergenceError`].

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::vec;

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::ty::Ty;
use crate::typed::{Param, Signature, SuspensionId};
use crate::value::{Value, decode};

/// O log não corresponde ao que o código atual faz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayDivergenceError {
    /// A linha do log, contada de 1.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ReplayDivergenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ReplayDivergenceError: linha {} do log: {}",
            self.line, self.message
        )
    }
}

impl std::error::Error for ReplayDivergenceError {}

type Replayed<T> = Result<T, ReplayDivergenceError>;

/// Por que o log não abriu.
pub enum OpenError {
    Io(io::Error),
    Divergence(ReplayDivergenceError),
}

impl From<io::Error> for OpenError {
    fn from(err: io::Error) -> OpenError {
        OpenError::Io(err)
    }
}

impl From<ReplayDivergenceError> for OpenError {
    fn from(err: ReplayDivergenceError) -> OpenError {
        OpenError::Divergence(err)
    }
}

/// Uma linha do log. `V` é a forma dos valores do programa: [`Value`] ao
/// gravar, e JSON ainda sem tipo ao ler, porque quem sabe o tipo de cada um é
/// o Ponto de suspensão que o consome.
#[derive(Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Record<V> {
    /// A primeira linha: o que foi pedido.
    Header { workflow: String, args: Vec<V> },
    /// Um Step concluído, gravado depois do efeito.
    Step {
        index: u64,
        suspension_id: u32,
        name: String,
        args: Vec<V>,
        result: V,
    },
    /// Um `sleep` iniciado, gravado antes da espera.
    Sleep {
        index: u64,
        suspension_id: u32,
        duration_ms: V,
        /// O instante de acordar, em milissegundos desde 1970. É absoluto para
        /// que o tempo com o processo parado também conte.
        wake_at: V,
    },
}

impl<V: Serialize> Record<V> {
    /// O valor de `kind`.
    fn kind(&self) -> &'static str {
        match self {
            Record::Header { .. } => "header",
            Record::Step { .. } => "step",
            Record::Sleep { .. } => "sleep",
        }
    }
}

/// Um evento já gravado, com a linha em que está.
struct Recorded {
    line: usize,
    record: Record<Json>,
}

pub struct Log {
    file: File,
    /// Os eventos gravados por processos anteriores e ainda não consumidos.
    recorded: vec::IntoIter<Recorded>,
    /// A posição do próximo evento, contada de 0. O cabeçalho não conta.
    index: u64,
}

impl Log {
    /// Abre o log em `path`. Se ele não existe, cria-o com o cabeçalho; se
    /// existe, confere que é desta execução.
    pub fn open(path: &Path, workflow: &Signature, args: &[Value]) -> Result<Log, OpenError> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let contents = read_records(&bytes)?;

        let mut records = contents.records.into_iter();
        let header = records.next();
        if let Some(header) = &header {
            check_header(header, workflow, args)?;
        }
        // Só depois de saber que o arquivo é mesmo um log desta execução.
        contents.tail.repair(&mut file)?;

        let is_new = header.is_none();
        let mut log = Log {
            file,
            recorded: records,
            index: 0,
        };
        if is_new {
            log.append(&Record::Header {
                workflow: workflow.name.clone(),
                args: args.to_vec(),
            })?;
        }
        Ok(log)
    }

    /// O resultado registrado do Step que o código chama agora, ou `None` se
    /// o log acabou e o Step ainda precisa rodar.
    pub fn replay_step(
        &mut self,
        id: SuspensionId,
        step: &Signature,
        args: &[Value],
    ) -> Replayed<Option<Value>> {
        let Some(Recorded { line, record }) = self.recorded.next() else {
            return Ok(None);
        };
        let check = Check { line };
        let Record::Step {
            index,
            suspension_id,
            name,
            args: recorded_args,
            result,
        } = record
        else {
            return Err(check.differs("kind", record.kind(), format!("step ({})", step.name)));
        };
        check.same("index", index, self.index)?;
        check.same("suspensionId", suspension_id, id.0)?;
        check.same("name", name.as_str(), step.name.as_str())?;
        check.args(&step.name, &recorded_args, &step.params, args)?;
        let result = check.decode("result", &result, &step.return_type)?;
        self.index += 1;
        Ok(Some(result))
    }

    /// O instante de acordar registrado para o `sleep` que o código pede
    /// agora, ou `None` se o log acabou e o `sleep` é novo.
    pub fn replay_sleep(&mut self, id: SuspensionId, duration: &Value) -> Replayed<Option<f64>> {
        let Some(Recorded { line, record }) = self.recorded.next() else {
            return Ok(None);
        };
        let check = Check { line };
        let Record::Sleep {
            index,
            suspension_id,
            duration_ms,
            wake_at,
        } = record
        else {
            return Err(check.differs("kind", record.kind(), "sleep"));
        };
        check.same("index", index, self.index)?;
        check.same("suspensionId", suspension_id, id.0)?;
        if check.decode("durationMs", &duration_ms, &Ty::Int)? != *duration {
            return Err(check.differs("durationMs", &duration_ms, json_text(duration)));
        }
        let Value::Num(wake_at) = check.decode("wakeAt", &wake_at, &Ty::Float)? else {
            unreachable!("o codec devolve um número para `float`")
        };
        self.index += 1;
        Ok(Some(wake_at))
    }

    /// Confere, depois do `return` do Workflow, que não sobrou evento.
    pub fn finish(mut self) -> Replayed<()> {
        let Some(Recorded { line, record }) = self.recorded.next() else {
            return Ok(());
        };
        let event = match &record {
            Record::Step { name, .. } => format!("step ({name})"),
            _ => record.kind().to_string(),
        };
        Err(ReplayDivergenceError {
            line,
            message: format!("sobra um evento, {event}: o código atual já terminou"),
        })
    }

    /// Grava um Step concluído.
    pub fn record_step(
        &mut self,
        id: SuspensionId,
        step: &Signature,
        args: Vec<Value>,
        result: Value,
    ) -> io::Result<()> {
        let record = Record::Step {
            index: self.index,
            suspension_id: id.0,
            name: step.name.clone(),
            args,
            result,
        };
        self.index += 1;
        self.append(&record)
    }

    /// Grava um `sleep` que vai começar.
    pub fn record_sleep(
        &mut self,
        id: SuspensionId,
        duration: Value,
        wake_at: f64,
    ) -> io::Result<()> {
        let record = Record::Sleep {
            index: self.index,
            suspension_id: id.0,
            duration_ms: duration,
            wake_at: Value::Num(wake_at),
        };
        self.index += 1;
        self.append(&record)
    }

    fn append(&mut self, record: &Record<Value>) -> io::Result<()> {
        let mut line = serde_json::to_vec(record)?;
        line.push(b'\n');
        self.file.write_all(&line)?;
        self.file.sync_data()
    }
}

/// Confere que o log em `path` é de uma execução de `name`, e que esse
/// Workflow ainda está no programa (`exists`). Se não há log, ou se a queda
/// cortou o cabeçalho, não há o que conferir. Só lê o arquivo.
pub fn check_workflow(path: &Path, name: &str, exists: bool) -> Result<(), OpenError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err.into()),
    };
    let contents = read_records(&bytes)?;
    let Some(header) = contents.records.first() else {
        return Ok(());
    };
    let (recorded, _) = header_fields(header)?;
    let check = Check { line: header.line };
    check.same("workflow", recorded, name)?;
    if !exists {
        let error = ReplayDivergenceError {
            line: header.line,
            message: format!("workflow: o log é de `{name}`, que não existe no código atual"),
        };
        return Err(error.into());
    }
    Ok(())
}

/// O que há no arquivo do log.
struct Contents {
    records: Vec<Recorded>,
    tail: Tail,
}

/// O estado do fim do arquivo, depois da última quebra de linha.
enum Tail {
    /// O arquivo acaba numa quebra de linha, ou está vazio.
    Clean,
    /// O evento está inteiro, e a queda só levou a quebra de linha.
    MissingNewline,
    /// O evento está cortado. As linhas boas acabam no byte `end`.
    Truncated { end: u64 },
}

impl Tail {
    /// Deixa o arquivo pronto para receber a próxima linha, no fim.
    fn repair(&self, file: &mut File) -> io::Result<()> {
        if let Tail::Truncated { end } = self {
            file.set_len(*end)?;
        }
        file.seek(SeekFrom::End(0))?;
        if let Tail::MissingNewline = self {
            file.write_all(b"\n")?;
        }
        Ok(())
    }
}

/// Lê todas as linhas. Trabalha com bytes porque a queda pode ter cortado um
/// caractere acentuado ao meio, e o arquivo já não ser UTF-8 válido.
fn read_records(bytes: &[u8]) -> Replayed<Contents> {
    let end = bytes
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |newline| newline + 1);
    let (whole, last) = bytes.split_at(end);

    let mut records = Vec::new();
    for line in whole.split_inclusive(|byte| *byte == b'\n') {
        let number = records.len() + 1;
        let record = serde_json::from_slice(line).map_err(|err| invalid_line(number, &err))?;
        records.push(Recorded {
            line: number,
            record,
        });
    }

    let number = records.len() + 1;
    let tail = match serde_json::from_slice(last) {
        _ if last.is_empty() => Tail::Clean,
        Ok(record) => {
            records.push(Recorded {
                line: number,
                record,
            });
            Tail::MissingNewline
        }
        // Só é uma linha cortada se o JSON acabou antes da hora. JSON inteiro
        // que não é um evento veio de outro lugar, e descartá-lo esconderia a
        // divergência.
        Err(err) if !err.is_eof() || (records.is_empty() && !starts_as_header(last)) => {
            return Err(invalid_line(number, &err));
        }
        Err(_) => Tail::Truncated { end: end as u64 },
    };
    Ok(Contents { records, tail })
}

/// Se nem a primeira linha está inteira, o arquivo só é um log se ao menos
/// começa como um. Outro arquivo não pode ser apagado.
fn starts_as_header(first: &[u8]) -> bool {
    let header = br#"{"kind":"header""#;
    let len = first.len().min(header.len());
    first[..len] == header[..len]
}

fn invalid_line(line: usize, err: &serde_json::Error) -> ReplayDivergenceError {
    ReplayDivergenceError {
        line,
        message: format!("não é um evento válido: {err}"),
    }
}

/// O Workflow e os argumentos do cabeçalho.
fn header_fields(header: &Recorded) -> Replayed<(&str, &[Json])> {
    match &header.record {
        Record::Header { workflow, args } => Ok((workflow, args)),
        other => {
            let check = Check { line: header.line };
            Err(check.differs("kind", other.kind(), "header"))
        }
    }
}

fn check_header(header: &Recorded, workflow: &Signature, args: &[Value]) -> Replayed<()> {
    let check = Check { line: header.line };
    let (recorded_workflow, recorded_args) = header_fields(header)?;
    check.same("workflow", recorded_workflow, &workflow.name)?;
    check.args(&workflow.name, recorded_args, &workflow.params, args)
}

/// A conferência de uma linha do log contra o que o código pede.
struct Check {
    line: usize,
}

impl Check {
    fn same<T: PartialEq + fmt::Display>(
        &self,
        field: &str,
        recorded: T,
        current: T,
    ) -> Replayed<()> {
        if recorded == current {
            Ok(())
        } else {
            Err(self.differs(field, recorded, current))
        }
    }

    /// Compara os argumentos pela identidade (`==` de [`Value`]), e não pelo
    /// `===` da linguagem: `NaN` é igual a `NaN`, e `0` é diferente de `-0`.
    fn args(
        &self,
        function: &str,
        recorded: &[Json],
        params: &[Param],
        current: &[Value],
    ) -> Replayed<()> {
        let same = recorded.len() == current.len()
            && recorded
                .iter()
                .zip(params)
                .zip(current)
                .all(|((json, param), value)| decode(json, &param.ty).as_ref() == Ok(value));
        if same {
            return Ok(());
        }
        let field = format!("args de {function}");
        Err(self.differs(&field, json_text(recorded), json_text(current)))
    }

    fn decode(&self, field: &str, json: &Json, ty: &Ty) -> Replayed<Value> {
        decode(json, ty).map_err(|err| ReplayDivergenceError {
            line: self.line,
            message: format!("{field}: {err}"),
        })
    }

    fn differs(
        &self,
        field: &str,
        recorded: impl fmt::Display,
        current: impl fmt::Display,
    ) -> ReplayDivergenceError {
        ReplayDivergenceError {
            line: self.line,
            message: format!("{field}: o log tem {recorded}, o código atual pede {current}"),
        }
    }
}

/// O texto de um ou mais valores, para as mensagens.
fn json_text(value: &(impl Serialize + ?Sized)) -> String {
    serde_json::to_string(value).expect("um valor sempre vira JSON")
}
