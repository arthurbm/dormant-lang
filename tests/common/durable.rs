//! Execuções duráveis nos testes: rodar um Workflow com o estado num arquivo,
//! derrubá-lo num Ponto de suspensão e retomá-lo, processo a processo.
//!
//! As funções daqui não sabem qual é a estratégia de retomada. Quem sabe é o
//! [`Executor`], que só monta o comando: o Replay ([`Replay`]) guarda o estado
//! no log, e outro executor pode guardá-lo num Checkpoint.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::cli::dormant_command;
use super::oracle::TIME_SCALE;

/// O código de saída de uma queda simulada.
pub const CRASHED: i32 = 3;

/// O tempo máximo de um processo de teste. Nenhum deles chega perto disso.
const DEADLINE: Duration = Duration::from_secs(30);

/// Agora, em milissegundos desde 1970, como o `wakeAt` de um `sleep`.
pub fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as f64
}

/// Uma forma de executar Workflows que sobrevivem ao fim do processo.
pub trait Executor {
    /// O comando que inicia a execução ou, se `state` já existe, a retoma.
    /// As flags de queda e de tempo são as mesmas em todos os executores, e
    /// quem chama as acrescenta.
    fn command(&self, function: &str, args: &str, state: &Path) -> Command;
}

/// `dormant run`: o interpretador, com o estado num log de Replay.
pub struct Replay {
    source: PathBuf,
}

impl Replay {
    /// `source` é relativo à raiz do repositório, ou absoluto.
    pub fn new(source: impl AsRef<Path>) -> Replay {
        Replay {
            source: source.as_ref().to_path_buf(),
        }
    }
}

impl Executor for Replay {
    fn command(&self, function: &str, args: &str, state: &Path) -> Command {
        let mut command = dormant_command();
        command
            .arg("run")
            .arg(&self.source)
            .args(["--fn", function, "--args", args, "--log"])
            .arg(state);
        command
    }
}

/// O que um processo devolveu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Finished {
    /// Roda o comando até o fim. Se ele passa de [`DEADLINE`], é morto e o
    /// teste falha: um `sleep` esperado por engano poderia levar dias.
    #[track_caller]
    pub fn of(command: &mut Command) -> Finished {
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|err| panic!("não consegui rodar {command:?}: {err}"));
        // As saídas são lidas em paralelo, para que um processo que imprime
        // muito não trave com o pipe cheio.
        let stdout = read_in_background(child.stdout.take().unwrap());
        let stderr = read_in_background(child.stderr.take().unwrap());
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if start.elapsed() > DEADLINE {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("passou de {DEADLINE:?}: {command:?}");
            }
            thread::sleep(Duration::from_millis(1));
        };
        Finished {
            code: status.code(),
            stdout: stdout.join().unwrap(),
            stderr: stderr.join().unwrap(),
        }
    }

    /// Falha o teste, mostrando o `stderr`, se o código de saída é outro.
    #[track_caller]
    pub fn expect_code(self, code: i32) -> Finished {
        assert_eq!(self.code, Some(code), "{self:#?}");
        self
    }
}

fn read_in_background(mut pipe: impl Read + Send + 'static) -> JoinHandle<String> {
    thread::spawn(move || {
        let mut text = String::new();
        pipe.read_to_string(&mut text).expect("saída em UTF-8");
        text
    })
}

/// Uma execução durável: o Workflow, os argumentos e o arquivo de estado. Cada
/// [`Run::process`] é um processo novo sobre o mesmo arquivo.
pub struct Run<'a> {
    executor: &'a dyn Executor,
    function: &'a str,
    args: &'a str,
    pub state: TempPath,
}

impl<'a> Run<'a> {
    /// Uma execução que ainda não começou: o arquivo de estado não existe.
    pub fn new(executor: &'a dyn Executor, function: &'a str, args: &'a str) -> Run<'a> {
        Run {
            executor,
            function,
            args,
            state: TempPath::new("state"),
        }
    }

    /// Roda um processo até ele sair, com os `sleep`s acelerados como no
    /// oráculo.
    pub fn process(&self, flags: &[&str]) -> Finished {
        Finished::of(self.command(flags).args(["--time-scale", TIME_SCALE]))
    }

    /// O comando de um processo, sem `--time-scale`.
    pub fn command(&self, flags: &[&str]) -> Command {
        let mut command = self
            .executor
            .command(self.function, self.args, &self.state.0);
        command.args(flags);
        command
    }
}

/// Derruba a execução logo depois do `n`-ésimo Ponto de suspensão e a retoma
/// noutro processo, até o fim. Devolve o `stdout` dos dois, em sequência.
#[track_caller]
pub fn crash_after_and_resume(
    executor: &dyn Executor,
    function: &str,
    args: &str,
    n: usize,
) -> String {
    let run = Run::new(executor, function, args);
    let crashed = run
        .process(&["--crash-after", &n.to_string()])
        .expect_code(CRASHED);
    let resumed = run.process(&[]).expect_code(0);
    crashed.stdout + &resumed.stdout
}

/// Derruba a execução em todos os Pontos de suspensão, um por processo.
/// Devolve o que cada processo imprimiu; só o último chega ao fim.
#[track_caller]
pub fn crash_at_every_point(executor: &dyn Executor, function: &str, args: &str) -> Vec<String> {
    let run = Run::new(executor, function, args);
    let mut outputs = Vec::new();
    loop {
        // Cada processo conta os pontos novos a partir de 1.
        let finished = run.process(&["--crash-after", "1"]);
        let done = finished.code != Some(CRASHED);
        if done {
            finished.clone().expect_code(0);
        }
        outputs.push(finished.stdout);
        if done {
            return outputs;
        }
        assert!(outputs.len() < 100, "a execução não avança: {outputs:?}");
    }
}

/// Um caminho único para um arquivo temporário, que é apagado no fim do teste.
/// Criar o arquivo fica por conta de quem o usa.
pub struct TempPath(pub PathBuf);

impl TempPath {
    pub fn new(label: &str) -> TempPath {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        TempPath(Path::new(env!("CARGO_TARGET_TMPDIR")).join(name))
    }

    /// Um arquivo temporário com este conteúdo.
    pub fn with(label: &str, content: impl AsRef<[u8]>) -> TempPath {
        let path = TempPath::new(label);
        fs::write(&path.0, content).unwrap();
        path
    }
}

impl Drop for TempPath {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
