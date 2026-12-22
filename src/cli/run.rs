//! `dormant run <arquivo.ts> --fn <nome> --args '<json>' --log <arquivo.jsonl>`:
//! executa um Workflow no interpretador, com retomada por Replay.

use std::process::ExitCode;

use dormant::Ty;
use dormant::interpreter::run_workflow;
use dormant::value::{Value, decode};

pub fn run(args: &[String]) -> ExitCode {
    let path = &args[0];
    let program = match super::load_program(path) {
        Ok(program) => dormant::check_program(&program).unwrap(),
        Err(code) => return code,
    };
    let workflow = program.workflow(&args[2]).unwrap();
    let json: Vec<serde_json::Value> = serde_json::from_str(&args[4]).unwrap();
    let values: Vec<Value> = json
        .iter()
        .zip(&workflow.signature.params)
        .map(|(json, param): (_, _)| decode(json, &param.ty as &Ty).unwrap())
        .collect();
    match run_workflow(&program, workflow, values, &mut std::io::stdout()) {
        Ok(result) => {
            println!("{}", serde_json::to_string(&result).unwrap());
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{path}: {err}");
            ExitCode::from(super::PROGRAM_ERROR)
        }
    }
}
