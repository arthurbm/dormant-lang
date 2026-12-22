//! O resultado dos operadores sobre valores já calculados.
//!
//! O interpretador e o dobramento de constantes chamam as mesmas funções.
//! Assim, uma conta feita em compilação dá o que daria em execução.

use crate::typed::{BinaryOp, UnaryOp};
use crate::value::{Value, format_value};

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
