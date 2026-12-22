//! O interpretador: executa um Workflow da árvore tipada, com retomada por
//! Replay.

mod clock;
mod eval;
mod log;

use std::fmt;
use std::io::{self, Write};
use std::path::Path;

use crate::typed::{Expr, SuspensionId, TypedProgram, Workflow, WorkflowStmt};
use crate::value::Value;

pub use eval::RuntimeError;
use eval::{Evaluator, Flow, Frame, STACK_SIZE, Stop};
use log::Log;

/// Como executar, fora o programa.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunOptions {
    /// Divide a duração de todo `sleep`. Finito e maior que zero.
    pub time_scale: f64,
}

/// Por que uma execução não chegou ao `return` do Workflow.
#[derive(Debug)]
pub enum RunError {
    Runtime(RuntimeError),
    /// O `stdout` do programa não aceitou a escrita.
    Output(io::Error),
    /// O sistema não deu a pilha de que o interpretador precisa.
    Stack(io::Error),
    /// O log não abriu.
    OpenLog(io::Error),
    /// O log não aceitou um evento novo.
    WriteLog(io::Error),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Runtime(err) => write!(f, "erro de execução: {err}"),
            RunError::Output(err) => write!(f, "não consegui escrever a saída: {err}"),
            RunError::Stack(err) => write!(f, "não consegui reservar a pilha: {err}"),
            RunError::OpenLog(err) => write!(f, "não consegui abrir o log: {err}"),
            RunError::WriteLog(err) => write!(f, "não consegui gravar no log: {err}"),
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

/// Executa `workflow` até o `return`, registrando cada Ponto de suspensão no
/// log em `log`. O que os Steps imprimem vai para `out`.
///
/// `args` precisa ter os tipos dos parâmetros do Workflow.
pub fn run_workflow(
    program: &TypedProgram,
    workflow: &Workflow,
    args: Vec<Value>,
    log: &Path,
    options: RunOptions,
    out: &mut (dyn Write + Send),
) -> Result<Value, RunError> {
    let log = Log::open(log, &workflow.signature, &args).map_err(RunError::OpenLog)?;
    let run = move || {
        let mut execution = Execution {
            program,
            evaluator: Evaluator::new(program, out),
            log,
            options,
        };
        execution.run(workflow, args)
    };
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK_SIZE)
            .spawn_scoped(scope, run)
            .map_err(RunError::Stack)?
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

/// Uma execução em andamento neste processo.
struct Execution<'p, 'o> {
    program: &'p TypedProgram,
    evaluator: Evaluator<'p, 'o>,
    log: Log,
    options: RunOptions,
}

impl<'p> Execution<'p, '_> {
    fn run(&mut self, workflow: &'p Workflow, args: Vec<Value>) -> Result<Value, RunError> {
        let mut frame = Frame::new(&workflow.signature.name, &workflow.vars, args);
        for stmt in &workflow.body {
            match stmt {
                WorkflowStmt::Stmt(stmt) => {
                    if let Flow::Return(value) = self.evaluator.stmt(stmt, &mut frame)? {
                        return Ok(value);
                    }
                }
                WorkflowStmt::StepCall {
                    suspension_id,
                    dst,
                    step,
                    args,
                } => {
                    let result = self.step(*suspension_id, step, args, &frame)?;
                    if let Some(dst) = dst {
                        frame.set(*dst, result);
                    }
                }
                WorkflowStmt::Sleep {
                    suspension_id,
                    duration,
                } => {
                    let duration = self.evaluator.value(duration, &frame)?;
                    self.sleep(*suspension_id, duration)?;
                }
            }
        }
        Ok(Value::Void)
    }

    fn step(
        &mut self,
        id: SuspensionId,
        name: &str,
        args: &'p [Expr],
        frame: &Frame<'p>,
    ) -> Result<Value, RunError> {
        let args = self.evaluator.values(args, frame)?;
        let step = self
            .program
            .step(name)
            .expect("o verificador resolve toda chamada");
        let result = self.evaluator.step(step, args.clone())?;
        self.log
            .record_step(id, &step.signature, args, result.clone())
            .map_err(RunError::WriteLog)?;
        Ok(result)
    }

    fn sleep(&mut self, id: SuspensionId, duration: Value) -> Result<(), RunError> {
        let Value::Num(duration_ms) = duration else {
            unreachable!("o verificador garante que a duração é `int`")
        };
        let wake_at = clock::now_ms() + duration_ms / self.options.time_scale;
        self.log
            .record_sleep(id, duration, wake_at)
            .map_err(RunError::WriteLog)?;
        clock::sleep_until(wake_at);
        Ok(())
    }
}
