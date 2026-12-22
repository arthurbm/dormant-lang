//! `dormant check [--islands] <arquivo.ts>`: verifica o programa e imprime o
//! Effect set conservador de cada Workflow.

use std::process::ExitCode;

pub fn run(args: &[String]) -> ExitCode {
    let load = match args {
        [flag, path] | [path, flag] if flag == "--islands" && !path.starts_with("--") => {
            super::load_typed_islands(path)
        }
        [path] if !path.starts_with("--") => super::load_typed_program(path),
        _ => return super::usage_error(),
    };
    let program = match load {
        Ok(program) => program,
        Err(code) => return code,
    };
    for workflow in &program.workflows {
        let steps = workflow.effect_set();
        let steps = if steps.is_empty() {
            "(nenhum)".to_string()
        } else {
            steps.join(", ")
        };
        println!("{}: {steps}", workflow.signature.name);
    }
    ExitCode::SUCCESS
}
