//! Como os testes chamam o Node.

use std::process::{Command, Output};

/// Um comando `node` com a raiz do repositório como pasta atual, para que os
/// caminhos `./runtime/…` valham em qualquer teste.
pub fn node() -> Command {
    let mut command = Command::new("node");
    command.current_dir(env!("CARGO_MANIFEST_DIR"));
    command
}

/// Falha o teste com as duas saídas do processo se ele não terminou bem.
#[track_caller]
pub fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
