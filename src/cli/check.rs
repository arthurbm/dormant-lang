//! `dormant check <arquivo.ts>`: verifica o programa e imprime o Effect set
//! conservador de cada Workflow.

use std::process::ExitCode;

pub fn run(args: &[String]) -> ExitCode {
    let [path] = args else {
        return super::usage_error();
    };
    let program = match super::load_program(path) {
        Ok(program) => program,
        Err(code) => return code,
    };
    match dormant::check_program(&program) {
        Ok(program) => {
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
        Err(errors) => {
            for error in &errors {
                eprintln!("{path}: {error}");
            }
            ExitCode::from(super::PROGRAM_ERROR)
        }
    }
}
