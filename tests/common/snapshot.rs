//! O [`Executor`] do back-end: compila o programa com `dormant build` e roda o
//! JavaScript gerado no Node, com o estado num Checkpoint.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::durable::{Executor, Finished, Replay, TempPath};

/// Um programa compilado num diretório temporário.
pub struct Snapshot {
    dir: TempDir,
    /// O nome dos arquivos gerados, sem extensão.
    stem: String,
    /// O que vem entre `stem` e `.js` no nome do módulo.
    suffix: &'static str,
}

impl Snapshot {
    /// Compila `source`, que é relativo à raiz do repositório, ou absoluto.
    #[track_caller]
    pub fn build(source: impl AsRef<Path>) -> Snapshot {
        Snapshot::build_with(source.as_ref(), &[], "")
    }

    /// Compila um arquivo misto com `--islands`. Falta pôr em
    /// [`Snapshot::dir`] o módulo que o `tsc` geraria.
    #[track_caller]
    pub fn build_islands(source: impl AsRef<Path>) -> Snapshot {
        Snapshot::build_with(source.as_ref(), &["--islands"], ".dormant")
    }

    #[track_caller]
    fn build_with(source: &Path, flags: &[&str], suffix: &'static str) -> Snapshot {
        let dir = TempDir::new("build");
        let out = Finished::of(
            Command::new(env!("CARGO_BIN_EXE_dormant"))
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .arg("build")
                .args(flags)
                .arg(source)
                .arg("-o")
                .arg(&dir.0),
        )
        .expect_code(0);
        assert_eq!((out.stdout.as_str(), out.stderr.as_str()), ("", ""));
        let stem = source.file_stem().unwrap().to_str().unwrap().to_string();
        Snapshot { dir, stem, suffix }
    }

    /// Compila um programa escrito no teste.
    #[track_caller]
    pub fn build_source(source: &str) -> Snapshot {
        Snapshot::build(&TempPath::with("program", source).0)
    }

    pub fn dir(&self) -> &Path {
        &self.dir.0
    }

    /// O JavaScript gerado.
    pub fn module(&self) -> PathBuf {
        self.dir.0.join(format!("{}{}.js", self.stem, self.suffix))
    }

    /// O arquivo com os Stack maps e os Effect sets.
    pub fn metadata(&self) -> PathBuf {
        self.dir.0.join(format!("{}.metadata.json", self.stem))
    }
}

impl Executor for Snapshot {
    fn command(&self, function: &str, args: &str, state: &Path) -> Command {
        let mut command = Command::new("node");
        command
            .arg(self.module())
            .args(["--fn", function, "--args", args, "--checkpoint"])
            .arg(state);
        command
    }
}

/// As duas implementações do Dormant para o programa em `source`, com o nome da
/// estratégia de retomada de cada uma.
#[track_caller]
pub fn executors(source: impl AsRef<Path>) -> [(&'static str, Box<dyn Executor>); 2] {
    let source = source.as_ref();
    [
        ("Replay", Box::new(Replay::new(source))),
        ("Snapshot", Box::new(Snapshot::build(source))),
    ]
}

/// Um diretório que é apagado, com o conteúdo, no fim do teste.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(label: &str) -> TempDir {
        let path = TempPath::new(label).0.clone();
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
