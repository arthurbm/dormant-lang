//! `dormant parse <arquivo>`: imprime a AST.

use std::process::ExitCode;

pub fn run(args: &[String]) -> ExitCode {
    let [path] = args else {
        return super::usage_error();
    };
    match super::load_program(path) {
        Ok(program) => {
            println!("{program:#?}");
            ExitCode::SUCCESS
        }
        Err(code) => code,
    }
}
