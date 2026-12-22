//! O interpretador: executa um Workflow da árvore tipada, com retomada por
//! Replay.

mod eval;

use std::fmt;
use std::io::{self, Write};

use crate::typed::{TypedProgram, Workflow, WorkflowStmt};
use crate::value::Value;

pub use eval::RuntimeError;
use eval::{Evaluator, Flow, Frame, Stop};

/// Por que uma execução não chegou ao `return` do Workflow.
#[derive(Debug)]
pub enum RunError {
    Runtime(RuntimeError),
    /// O `stdout` do programa não aceitou a escrita.
    Output(io::Error),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Runtime(err) => write!(f, "erro de execução: {err}"),
            RunError::Output(err) => write!(f, "não consegui escrever a saída: {err}"),
        }
    }
}

impl std::error::Error for RunError {}

impl From<Stop> for RunError {
    fn from(stop: Stop) -> RunError {
        match stop {
            Stop::Runtime(err) => RunError::Runtime(err),
            Stop::Output(err) => RunError::Output(err),
        }
    }
}

/// Executa `workflow` até o `return`. O que os Steps imprimem vai para `out`.
pub fn run_workflow(
    program: &TypedProgram,
    workflow: &Workflow,
    args: Vec<Value>,
    out: &mut dyn Write,
) -> Result<Value, RunError> {
    let mut evaluator = Evaluator::new(program, out);
    let mut frame = Frame::new(&workflow.signature.name, &workflow.vars, args);
    for stmt in &workflow.body {
        match stmt {
            WorkflowStmt::Stmt(stmt) => {
                if let Flow::Return(value) = evaluator.stmt(stmt, &mut frame)? {
                    return Ok(value);
                }
            }
            WorkflowStmt::StepCall {
                dst, step, args, ..
            } => {
                let args = evaluator.values(args, &frame)?;
                let step = program
                    .step(step)
                    .expect("o verificador resolve toda chamada");
                let result = evaluator.step(step, args)?;
                if let Some(dst) = dst {
                    frame.set(*dst, result);
                }
            }
            WorkflowStmt::Sleep { duration, .. } => {
                evaluator.value(duration, &frame)?;
            }
        }
    }
    Ok(Value::Void)
}
