//! A avaliação de expressões e comandos: tudo o que executa sem suspender.
//!
//! Percorre a árvore tipada diretamente (*tree-walking*): cada nó vira um
//! valor a partir dos valores dos filhos. O verificador já garantiu os tipos,
//! e por isso um operando de tipo errado aqui é defeito do compilador.

use std::borrow::Cow;
use std::fmt;
use std::io::{self, Write};

use crate::typed::{
    BinaryOp, Expr, ExprKind, LogicalOp, Step, StepBody, Stmt, TypedProgram, UnaryOp, Var, VarId,
};
use crate::value::{Value, format_log, format_value};

/// Uma operação sem resultado definido (divisão inteira ou resto por zero,
/// índice fora dos limites), que interrompe o programa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeError {
    /// A função que estava executando.
    pub function: String,
    pub message: String,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "função `{}`: {}", self.function, self.message)
    }
}

/// Por que a avaliação parou antes do fim.
#[derive(Debug)]
pub enum Stop {
    Runtime(RuntimeError),
    /// O `stdout` do programa não aceitou a escrita.
    Output(io::Error),
}

/// Quantos nós da árvore podem estar em avaliação ao mesmo tempo. A recursão
/// do programa vira recursão do interpretador, e estourar a pilha derrubaria o
/// processo sem diagnóstico. Contar nós, e não chamadas, cobre também uma
/// chamada feita de dentro de uma expressão muito aninhada.
///
/// Dá para mais de 15 mil chamadas aninhadas de uma função recursiva simples,
/// um pouco mais do que o Node aguenta na pilha padrão dele.
const MAX_DEPTH: usize = 50_000;

/// O tamanho da pilha em que o interpretador precisa rodar para que
/// [`MAX_DEPTH`] seja atingido antes do fim dela, com folga: no build de debug
/// cada nó ocupa até 5 KB. O sistema só reserva o espaço, e a memória é
/// ocupada conforme o uso.
pub const STACK_SIZE: usize = 512 * 1024 * 1024;

type Eval<T> = Result<T, Stop>;

/// O que acontece depois de um comando.
pub enum Flow {
    Next,
    Return(Value),
}

/// As variáveis de uma chamada em andamento.
pub struct Frame<'p> {
    function: &'p str,
    /// Indexadas por [`VarId`]. O verificador recusa a leitura de uma variável
    /// antes da declaração, então o valor inicial nunca é visto.
    vars: Vec<Value>,
}

impl<'p> Frame<'p> {
    /// Os parâmetros são as primeiras variáveis da função, na ordem.
    pub fn new(function: &'p str, vars: &[Var], args: Vec<Value>) -> Frame<'p> {
        let mut values = args;
        values.resize(vars.len(), Value::Void);
        Frame {
            function,
            vars: values,
        }
    }

    pub fn set(&mut self, var: VarId, value: Value) {
        self.vars[var.0] = value;
    }

    fn error(&self, message: impl Into<String>) -> Stop {
        Stop::Runtime(RuntimeError {
            function: self.function.to_string(),
            message: message.into(),
        })
    }
}

pub struct Evaluator<'p, 'o> {
    program: &'p TypedProgram,
    /// Para onde vai o `console.log`.
    out: &'o mut dyn Write,
    /// Quantos nós estão em avaliação agora.
    depth: usize,
}

impl<'p, 'o> Evaluator<'p, 'o> {
    pub fn new(program: &'p TypedProgram, out: &'o mut dyn Write) -> Evaluator<'p, 'o> {
        Evaluator {
            program,
            out,
            depth: 0,
        }
    }

    /// Executa o corpo de um Step.
    pub fn step(&mut self, step: &'p Step, args: Vec<Value>) -> Eval<Value> {
        let name = &step.signature.name;
        match &step.body {
            StepBody::Local { vars, body } => self.function(name, vars, body, args),
            StepBody::External => Err(Stop::Runtime(RuntimeError {
                function: name.clone(),
                message: "o interpretador não executa Steps externos".to_string(),
            })),
        }
    }

    fn function(
        &mut self,
        name: &'p str,
        vars: &'p [Var],
        body: &'p [Stmt],
        args: Vec<Value>,
    ) -> Eval<Value> {
        let mut frame = Frame::new(name, vars, args);
        match self.block(body, &mut frame)? {
            Flow::Return(value) => Ok(value),
            // Só uma função `void` chega ao fim do corpo sem `return`.
            Flow::Next => Ok(Value::Void),
        }
    }

    fn block(&mut self, stmts: &'p [Stmt], frame: &mut Frame<'p>) -> Eval<Flow> {
        for stmt in stmts {
            if let Flow::Return(value) = self.stmt(stmt, frame)? {
                return Ok(Flow::Return(value));
            }
        }
        Ok(Flow::Next)
    }

    /// Entra num nó da árvore. Quem entra sai com `self.depth -= 1`, menos em
    /// caso de erro, que encerra a execução inteira.
    fn enter(&mut self, frame: &Frame<'p>) -> Eval<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(frame.error("chamadas aninhadas demais"));
        }
        Ok(())
    }

    pub fn stmt(&mut self, stmt: &'p Stmt, frame: &mut Frame<'p>) -> Eval<Flow> {
        self.enter(frame)?;
        let flow = self.stmt_at_depth(stmt, frame)?;
        self.depth -= 1;
        Ok(flow)
    }

    fn stmt_at_depth(&mut self, stmt: &'p Stmt, frame: &mut Frame<'p>) -> Eval<Flow> {
        match stmt {
            Stmt::Assign { var, value } => {
                let value = self.value(value, frame)?;
                frame.set(*var, value);
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
            } => {
                let block = if self.bool(cond, frame)? {
                    then_block
                } else {
                    else_block
                };
                return self.block(block, frame);
            }
            Stmt::While { cond, body } => {
                while self.bool(cond, frame)? {
                    if let Flow::Return(value) = self.block(body, frame)? {
                        return Ok(Flow::Return(value));
                    }
                }
            }
            Stmt::Return(None) => return Ok(Flow::Return(Value::Void)),
            Stmt::Return(Some(expr)) => return Ok(Flow::Return(self.value(expr, frame)?)),
            Stmt::Expr(expr) => {
                self.expr(expr, frame)?;
            }
        }
        Ok(Flow::Next)
    }

    pub fn value(&mut self, expr: &'p Expr, frame: &Frame<'p>) -> Eval<Value> {
        self.expr(expr, frame).map(Cow::into_owned)
    }

    /// Os valores das expressões, da esquerda para a direita.
    pub fn values(&mut self, exprs: &'p [Expr], frame: &Frame<'p>) -> Eval<Vec<Value>> {
        exprs.iter().map(|expr| self.value(expr, frame)).collect()
    }

    fn bool(&mut self, expr: &'p Expr, frame: &Frame<'p>) -> Eval<bool> {
        match *self.expr(expr, frame)? {
            Value::Bool(b) => Ok(b),
            _ => ill_typed(),
        }
    }

    /// Avalia uma expressão. O resultado é emprestado quando já está guardado
    /// numa variável, para que `xs[i]` num laço não copie a lista `xs` a cada
    /// volta.
    fn expr<'f>(&mut self, expr: &'p Expr, frame: &'f Frame<'p>) -> Eval<Cow<'f, Value>> {
        self.enter(frame)?;
        let value = self.expr_at_depth(expr, frame)?;
        self.depth -= 1;
        Ok(value)
    }

    fn expr_at_depth<'f>(&mut self, expr: &'p Expr, frame: &'f Frame<'p>) -> Eval<Cow<'f, Value>> {
        let value = match &expr.kind {
            ExprKind::Int(n) => Value::Num(*n as f64),
            ExprKind::Float(n) => Value::Num(*n),
            ExprKind::Str(s) => Value::Str(s.clone()),
            ExprKind::Bool(b) => Value::Bool(*b),
            ExprKind::Void => Value::Void,
            ExprKind::Var(var) => return Ok(Cow::Borrowed(&frame.vars[var.0])),
            ExprKind::List(items) => Value::List(self.values(items, frame)?),
            ExprKind::Promote(operand) => return self.expr(operand, frame),
            ExprKind::Unary { op, operand } => match op {
                UnaryOp::Not => Value::Bool(!self.bool(operand, frame)?),
                UnaryOp::Neg => Value::Num(-num(&*self.expr(operand, frame)?)),
            },
            ExprKind::Binary { op, lhs, rhs } => {
                let lhs = self.expr(lhs, frame)?;
                let rhs = self.expr(rhs, frame)?;
                binary(*op, &lhs, &rhs).map_err(|message| frame.error(message))?
            }
            ExprKind::Logical { op, lhs, rhs } => {
                let lhs = self.bool(lhs, frame)?;
                let decided = match op {
                    LogicalOp::And => !lhs,
                    LogicalOp::Or => lhs,
                };
                Value::Bool(if decided { lhs } else { self.bool(rhs, frame)? })
            }
            ExprKind::Index { target, index } => {
                let target = self.expr(target, frame)?;
                let index = num(&*self.expr(index, frame)?);
                return element(target, index).map_err(|message| frame.error(message));
            }
            ExprKind::Call { helper, args } => {
                let args = self.values(args, frame)?;
                let helper = self
                    .program
                    .helper(helper)
                    .expect("o verificador resolve toda chamada");
                self.function(&helper.signature.name, &helper.vars, &helper.body, args)?
            }
            ExprKind::Log(args) => {
                let line = format_log(&self.values(args, frame)?);
                writeln!(self.out, "{line}").map_err(Stop::Output)?;
                Value::Void
            }
        };
        Ok(Cow::Owned(value))
    }
}

/// O `Err` é a mensagem do erro de execução.
fn binary(op: BinaryOp, lhs: &Value, rhs: &Value) -> Result<Value, &'static str> {
    let by_zero = |message| match num(rhs) {
        0.0 => Err(message),
        _ => Ok(()),
    };
    match op {
        BinaryOp::Rem => by_zero("resto por zero")?,
        BinaryOp::Idiv => by_zero("divisão por zero")?,
        _ => {}
    }
    Ok(match op {
        BinaryOp::Add => Value::Num(num(lhs) + num(rhs)),
        BinaryOp::Concat => Value::Str(format_value(lhs) + &format_value(rhs)),
        BinaryOp::Sub => Value::Num(num(lhs) - num(rhs)),
        BinaryOp::Mul => Value::Num(num(lhs) * num(rhs)),
        BinaryOp::Div => Value::Num(num(lhs) / num(rhs)),
        BinaryOp::Rem => Value::Num(num(lhs) % num(rhs)),
        BinaryOp::Idiv => Value::Num((num(lhs) / num(rhs)).trunc()),
        BinaryOp::Eq => Value::Bool(lhs.strict_equals(rhs)),
        BinaryOp::Ne => Value::Bool(!lhs.strict_equals(rhs)),
        BinaryOp::Lt => Value::Bool(num(lhs) < num(rhs)),
        BinaryOp::Le => Value::Bool(num(lhs) <= num(rhs)),
        BinaryOp::Gt => Value::Bool(num(lhs) > num(rhs)),
        BinaryOp::Ge => Value::Bool(num(lhs) >= num(rhs)),
    })
}

/// `target[index]`, emprestado se a lista também é. O `Err` é a mensagem do
/// erro de execução.
fn element(target: Cow<'_, Value>, index: f64) -> Result<Cow<'_, Value>, String> {
    let Value::List(items) = &*target else {
        ill_typed()
    };
    // Um `int` pode ser `NaN` ou infinito, e nenhum dos dois está no intervalo.
    if !(0.0..items.len() as f64).contains(&index) {
        return Err(format!(
            "índice {} fora dos limites de uma lista de tamanho {}",
            format_value(&Value::Num(index)),
            items.len()
        ));
    }
    let position = index as usize;
    Ok(match target {
        Cow::Borrowed(Value::List(items)) => Cow::Borrowed(&items[position]),
        Cow::Owned(Value::List(mut items)) => Cow::Owned(items.swap_remove(position)),
        _ => ill_typed(),
    })
}

fn num(value: &Value) -> f64 {
    match value {
        Value::Num(n) => *n,
        _ => ill_typed(),
    }
}

fn ill_typed() -> ! {
    unreachable!("o verificador garante o tipo dos operandos")
}
