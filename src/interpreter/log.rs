//! O log de Replay: um arquivo JSON Lines (um objeto JSON por linha) com o
//! cabeçalho da execução e um evento por Ponto de suspensão já atingido.
//!
//! O arquivo só cresce. Cada linha é gravada de uma vez e forçada para o disco
//! antes de a execução seguir, então uma queda no meio da escrita só pode
//! estragar a última.

use std::fs::{File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::Path;

use serde::Serialize;

use crate::typed::{Signature, SuspensionId};
use crate::value::Value;

/// Uma linha do log. `V` é a forma dos valores do programa.
#[derive(Debug, Serialize)]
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

pub struct Log {
    file: File,
    /// A posição do próximo evento, contada de 0. O cabeçalho não conta.
    index: u64,
}

impl Log {
    /// Abre o log em `path`, criando-o com o cabeçalho se ele não existe.
    pub fn open(path: &Path, workflow: &Signature, args: &[Value]) -> io::Result<Log> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        file.seek(SeekFrom::End(0))?;
        let mut log = Log { file, index: 0 };
        log.append(&Record::Header {
            workflow: workflow.name.clone(),
            args: args.to_vec(),
        })?;
        Ok(log)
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
