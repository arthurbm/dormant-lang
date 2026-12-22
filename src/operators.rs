//! O que se sabe de cada operador, num lugar só: o texto, a pureza e o
//! resultado sobre valores já calculados.
//!
//! O interpretador e o dobramento de constantes chamam as mesmas funções.
//! Assim, uma conta feita em compilação dá o que daria em execução.
//!
//! A pureza decide duas coisas: se uma auxiliar pode falhar, no verificador, e
//! se a DCE pode remover uma instrução, no otimizador. Se as duas respostas
//! fossem escritas à parte e discordassem, a DCE apagaria um erro. Os `match`
//! daqui não têm caso padrão, e um operador novo não compila sem a dele.

use crate::ast;
use crate::typed::{BinaryOp, LogicalOp, Purity, UnaryOp};
use crate::value::{Value, format_value};

/// O operador do fonte, na árvore tipada.
pub(crate) enum SourceOp {
    /// Sempre avalia os dois lados. O `+` sai como [`BinaryOp::Add`]: só quem
    /// sabe os tipos dos operandos o distingue de [`BinaryOp::Concat`].
    Binary(BinaryOp),
    Logical(LogicalOp),
}

impl From<ast::BinaryOp> for SourceOp {
    fn from(op: ast::BinaryOp) -> SourceOp {
        SourceOp::Binary(match op {
            ast::BinaryOp::And => return SourceOp::Logical(LogicalOp::And),
            ast::BinaryOp::Or => return SourceOp::Logical(LogicalOp::Or),
            ast::BinaryOp::StrictEq => BinaryOp::Eq,
            ast::BinaryOp::StrictNe => BinaryOp::Ne,
            ast::BinaryOp::Lt => BinaryOp::Lt,
            ast::BinaryOp::Le => BinaryOp::Le,
            ast::BinaryOp::Gt => BinaryOp::Gt,
            ast::BinaryOp::Ge => BinaryOp::Ge,
            ast::BinaryOp::Add => BinaryOp::Add,
            ast::BinaryOp::Sub => BinaryOp::Sub,
            ast::BinaryOp::Mul => BinaryOp::Mul,
            ast::BinaryOp::Div => BinaryOp::Div,
            ast::BinaryOp::Rem => BinaryOp::Rem,
        })
    }
}

impl UnaryOp {
    /// O texto no fonte.
    pub(crate) fn symbol(self) -> &'static str {
        match self {
            UnaryOp::Not => "!",
            UnaryOp::Neg => "-",
        }
    }
}

impl LogicalOp {
    /// O texto no fonte.
    pub(crate) fn symbol(self) -> &'static str {
        match self {
            LogicalOp::And => "&&",
            LogicalOp::Or => "||",
        }
    }
}

impl BinaryOp {
    /// O texto no fonte. Fora `idiv`, que é uma função, é também o operador do
    /// JavaScript.
    pub(crate) fn symbol(self) -> &'static str {
        match self {
            BinaryOp::Add | BinaryOp::Concat => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Rem => "%",
            BinaryOp::Idiv => "idiv",
            BinaryOp::Eq => "===",
            BinaryOp::Ne => "!==",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::Ge => ">=",
        }
    }

    /// O que a operação pode causar além de um valor. É [`Purity::MayTrap`]
    /// exatamente quando [`binary`] pode devolver um erro.
    pub(crate) fn purity(self) -> Purity {
        match self {
            BinaryOp::Rem | BinaryOp::Idiv => Purity::MayTrap,
            BinaryOp::Add
            | BinaryOp::Concat
            | BinaryOp::Sub
            | BinaryOp::Mul
            | BinaryOp::Div
            | BinaryOp::Eq
            | BinaryOp::Ne
            | BinaryOp::Lt
            | BinaryOp::Le
            | BinaryOp::Gt
            | BinaryOp::Ge => Purity::Pure,
        }
    }
}

/// A pureza de `target[index]`, que falha com o índice fora dos limites.
pub(crate) const INDEX_PURITY: Purity = Purity::MayTrap;

pub(crate) fn unary(op: UnaryOp, operand: &Value) -> Value {
    match (op, operand) {
        (UnaryOp::Not, Value::Bool(b)) => Value::Bool(!b),
        (UnaryOp::Neg, Value::Num(n)) => Value::Num(-n),
        _ => ill_typed(),
    }
}

/// O `Err` é a mensagem do erro de execução.
pub(crate) fn binary(op: BinaryOp, lhs: &Value, rhs: &Value) -> Result<Value, &'static str> {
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

pub(crate) fn num(value: &Value) -> f64 {
    match value {
        Value::Num(n) => *n,
        _ => ill_typed(),
    }
}

/// # Panics
///
/// Sempre. O verificador garante o tipo dos operandos, e um tipo errado é
/// defeito do compilador.
pub(crate) fn ill_typed() -> ! {
    unreachable!("o verificador garante o tipo dos operandos")
}
