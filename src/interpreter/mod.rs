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
pub use log::ReplayDivergenceError;
use log::{Log, OpenError};

/// Uma queda simulada. `n` conta de 1 os Pontos de suspensão novos deste
/// processo; os que vêm do log não entram na conta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crash {
    /// Depois do efeito do `n`-ésimo ponto e antes de gravá-lo. Num `sleep`,
    /// que não tem efeito, antes de gravar o instante de acordar.
    Before(u64),
    /// Logo depois de gravar o `n`-ésimo ponto. Num `sleep`, antes da espera.
    After(u64),
}

impl fmt::Display for Crash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Crash::Before(n) => write!(f, "antes de gravar o Ponto de suspensão {n}"),
            Crash::After(n) => write!(f, "depois de gravar o Ponto de suspensão {n}"),
        }
    }
}

/// Como executar, fora o programa.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunOptions {
    /// Divide a duração de todo `sleep`. Finito e maior que zero.
    pub time_scale: f64,
    pub crash: Option<Crash>,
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
    /// O log é de outra execução ou de outra versão do código.
    Divergence(ReplayDivergenceError),
    /// A queda pedida em [`RunOptions::crash`].
    SimulatedCrash(Crash),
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
            RunError::Divergence(err) => err.fmt(f),
            RunError::SimulatedCrash(crash) => write!(f, "queda simulada {crash}"),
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

impl From<OpenError> for RunError {
    fn from(err: OpenError) -> RunError {
        match err {
            OpenError::Io(err) => RunError::OpenLog(err),
            OpenError::Divergence(err) => RunError::Divergence(err),
        }
    }
}

impl From<ReplayDivergenceError> for RunError {
    fn from(err: ReplayDivergenceError) -> RunError {
        RunError::Divergence(err)
    }
}

/// O Workflow `name` do programa, ou `None` se ele não existe.
///
/// Se já há uma execução no log em `log`, ela precisa ser de `name`. Um
/// Workflow que foi removido ou renomeado depois que a execução começou é uma
/// divergência entre o log e o código, e não um nome errado.
pub fn find_workflow<'p>(
    program: &'p TypedProgram,
    name: &str,
    log: &Path,
) -> Result<Option<&'p Workflow>, RunError> {
    let workflow = program.workflow(name);
    log::check_workflow(log, name, workflow.is_some())?;
    Ok(workflow)
}

/// Executa `workflow` até o `return`, registrando cada Ponto de suspensão no
/// log em `log`. O que os Steps imprimem vai para `out`.
///
/// Se o log já existe, a execução é retomada: o corpo do Workflow roda de novo
/// desde o início, mas os Steps registrados devolvem o resultado do log e os
/// `sleep`s só esperam o que falta.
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
    let log = Log::open(log, &workflow.signature, &args)?;
    let run = move || {
        let mut execution = Execution {
            program,
            evaluator: Evaluator::new(program, out),
            log,
            options,
            reached: 0,
        };
        let result = execution.run(workflow, args)?;
        execution.log.finish()?;
        Ok(result)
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
    /// Quantos Pontos de suspensão novos este processo já atingiu.
    reached: u64,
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
        if let Some(result) = self.log.replay_step(id, &step.signature, &args)? {
            return Ok(result);
        }
        self.reached += 1;
        let result = self.evaluator.step(step, args.clone())?;
        self.crash_if(Crash::Before(self.reached))?;
        self.log
            .record_step(id, &step.signature, args, result.clone())
            .map_err(RunError::WriteLog)?;
        self.crash_if(Crash::After(self.reached))?;
        Ok(result)
    }

    fn sleep(&mut self, id: SuspensionId, duration: Value) -> Result<(), RunError> {
        if let Some(wake_at) = self.log.replay_sleep(id, &duration)? {
            clock::sleep_until(wake_at);
            return Ok(());
        }
        let Value::Num(duration_ms) = duration else {
            unreachable!("o verificador garante que a duração é `int`")
        };
        self.reached += 1;
        self.crash_if(Crash::Before(self.reached))?;
        let wake_at = clock::now_ms() + duration_ms / self.options.time_scale;
        self.log
            .record_sleep(id, duration, wake_at)
            .map_err(RunError::WriteLog)?;
        self.crash_if(Crash::After(self.reached))?;
        clock::sleep_until(wake_at);
        Ok(())
    }

    /// Interrompe a execução se `here` é o lugar da queda pedida.
    fn crash_if(&self, here: Crash) -> Result<(), RunError> {
        if self.options.crash == Some(here) {
            return Err(RunError::SimulatedCrash(here));
        }
        Ok(())
    }
}
