//! Construtores curtos de AST para os testes escreverem a árvore esperada à
//! mão, o acesso ao binário ([`cli`]) e ao Node ([`node`]), o oráculo
//! TypeScript ([`oracle`]) e as execuções com queda e retomada ([`durable`],
//! [`snapshot`]).
#![allow(dead_code)]

pub mod cli;
pub mod durable;
pub mod node;
pub mod oracle;
pub mod snapshot;

use dormant::ast::{BinaryOp, Expr, UnaryOp};

pub fn id(name: &str) -> Expr {
    Expr::Ident(name.to_string())
}

pub fn int(n: i64) -> Expr {
    Expr::Int(n)
}

pub fn str_lit(s: &str) -> Expr {
    Expr::Str(s.to_string())
}

pub fn bin(op: BinaryOp, lhs: Expr, rhs: Expr) -> Expr {
    Expr::Binary {
        op,
        lhs: Box::new(lhs),
        rhs: Box::new(rhs),
    }
}

pub fn un(op: UnaryOp, operand: Expr) -> Expr {
    Expr::Unary {
        op,
        operand: Box::new(operand),
    }
}

pub fn call(callee: Expr, args: Vec<Expr>) -> Expr {
    Expr::Call {
        callee: Box::new(callee),
        args,
    }
}

pub fn index(target: Expr, i: Expr) -> Expr {
    Expr::Index {
        target: Box::new(target),
        index: Box::new(i),
    }
}

pub fn member(object: Expr, property: &str) -> Expr {
    Expr::Member {
        object: Box::new(object),
        property: property.to_string(),
    }
}

use dormant::ast::{Type, Value};

pub fn plain(expr: Expr) -> Value {
    Value {
        awaited: false,
        expr,
    }
}

pub fn awaited(expr: Expr) -> Value {
    Value {
        awaited: true,
        expr,
    }
}

pub fn named(name: &str, dims: usize) -> Type {
    Type::Named {
        name: name.to_string(),
        dims,
    }
}
