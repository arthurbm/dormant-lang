//! Os testes que chamam o binário `dormant`.

use std::process::Command;

use super::durable::Finished;

/// O binário, com a raiz do repositório como pasta atual, para que os caminhos
/// dos fixtures valham em qualquer teste.
pub fn dormant_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dormant"));
    command.current_dir(env!("CARGO_MANIFEST_DIR"));
    command
}

/// Roda `dormant` com estes argumentos, até o fim.
#[track_caller]
pub fn dormant(args: &[&str]) -> Finished {
    Finished::of(dormant_command().args(args))
}
