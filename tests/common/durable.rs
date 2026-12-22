//! Execuções duráveis nos testes: rodar um Workflow com o estado num arquivo,
//! derrubá-lo num Ponto de suspensão e retomá-lo, processo a processo.
//!
//! As funções daqui não sabem qual é a estratégia de retomada. Quem sabe é o
//! [`Executor`], que só monta o comando: o Replay ([`Replay`]) guarda o estado
//! no log, e outro executor pode guardá-lo num Checkpoint.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use super::oracle::TIME_SCALE;

/// O código de saída de uma queda simulada.
pub const CRASHED: i32 = 3;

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
        let mut command = Command::new(env!("CARGO_BIN_EXE_dormant"));
        command
            .current_dir(env!("CARGO_MANIFEST_DIR"))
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
    pub fn of(command: &mut Command) -> Finished {
        let output = command
            .output()
            .unwrap_or_else(|err| panic!("não consegui rodar {command:?}: {err}"));
        Finished {
            code: output.status.code(),
            stdout: String::from_utf8(output.stdout).expect("stdout em UTF-8"),
            stderr: String::from_utf8(output.stderr).expect("stderr em UTF-8"),
        }
    }

    /// Falha o teste, mostrando o `stderr`, se o código de saída é outro.
    #[track_caller]
    pub fn expect_code(self, code: i32) -> Finished {
        assert_eq!(self.code, Some(code), "{self:#?}");
        self
    }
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
