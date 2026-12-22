//! A classe de pureza de cada função auxiliar, pelo grafo de chamadas.
//!
//! O que uma auxiliar faz depende do que fazem as que ela chama, e estas podem
//! chamá-la de volta. Por isso a conta é um **ponto fixo**: parte-se do que
//! cada corpo chama diretamente e repete-se "quem eu alcanço inclui quem eles
//! alcançam" até nada mais mudar. Com esses conjuntos prontos, uma auxiliar é
//! recursiva se alcança a si mesma, e a classe dela é a pior entre as das
//! auxiliares que alcança.
//!
//! A conta usa a AST, e não a árvore tipada, porque precisa estar pronta antes
//! de o primeiro corpo ser verificado: é ela que decide se um Workflow pode
//! chamar uma auxiliar. Um corpo com erro de tipo não atrapalha, pois a
//! verificação dele vai recusar o programa de qualquer jeito.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::ast::{self, Else, Expr, Stmt};
use crate::checker::expressions::is_console_log;
use crate::checker::names::{self, Prelude};
use crate::operators::{INDEX_PURITY, SourceOp};
use crate::typed::{BinaryOp, Purity};

/// O que se vê no corpo de uma auxiliar, sem olhar para as que ela chama.
struct Direct<'a> {
    purity: Purity,
    calls: BTreeSet<&'a str>,
}

/// Classifica as auxiliares (as funções sem diretiva).
pub fn classify(functions: &[ast::Function]) -> HashMap<&str, Purity> {
    let direct: BTreeMap<&str, Direct> = functions
        .iter()
        .filter(|function| function.directive.is_none())
        .map(|function| {
            let mut direct = Direct {
                purity: Purity::Pure,
                calls: BTreeSet::new(),
            };
            direct.block(&function.body);
            (function.name.as_str(), direct)
        })
        .collect();

    let reached = reached(&direct);
    let alone = |name: &str| {
        if reached[name].contains(name) {
            direct[name].purity.max(Purity::MayTrap)
        } else {
            direct[name].purity
        }
    };
    reached
        .iter()
        .map(|(&name, callees)| {
            let callees = callees.iter().map(|callee| alone(callee));
            (name, callees.fold(alone(name), Purity::max))
        })
        .collect()
}

/// As auxiliares que cada uma alcança, direta ou indiretamente. Uma chamada a
/// algo que não é auxiliar não entra.
fn reached<'a>(direct: &BTreeMap<&'a str, Direct<'a>>) -> BTreeMap<&'a str, BTreeSet<&'a str>> {
    let mut reached: BTreeMap<&str, BTreeSet<&str>> = direct
        .iter()
        .map(|(&name, direct_of_name)| {
            let calls = direct_of_name.calls.iter().copied();
            (name, calls.filter(|c| direct.contains_key(c)).collect())
        })
        .collect();
    loop {
        let mut changed = false;
        for name in direct.keys() {
            let indirect: BTreeSet<&str> = reached[name]
                .iter()
                .flat_map(|callee| reached[callee].iter().copied())
                .collect();
            let of_name = reached.get_mut(name).expect("mesmas chaves de `direct`");
            let before = of_name.len();
            of_name.extend(indirect);
            changed |= of_name.len() > before;
        }
        if !changed {
            return reached;
        }
    }
}

impl<'a> Direct<'a> {
    fn at_least(&mut self, purity: Purity) {
        self.purity = self.purity.max(purity);
    }

    fn block(&mut self, block: &'a [Stmt]) {
        for stmt in block {
            match stmt {
                Stmt::VarDecl { value, .. }
                | Stmt::Assign { value, .. }
                | Stmt::ExprStmt(value) => self.expr(&value.expr),
                Stmt::If(if_stmt) => self.if_stmt(if_stmt),
                Stmt::While { cond, body } => {
                    self.at_least(Purity::MayTrap);
                    self.expr(cond);
                    self.block(body);
                }
                Stmt::Return(value) => value.iter().for_each(|value| self.expr(value)),
            }
        }
    }

    fn if_stmt(&mut self, if_stmt: &'a ast::If) {
        self.expr(&if_stmt.cond);
        self.block(&if_stmt.then_block);
        match &if_stmt.else_branch {
            None => {}
            Some(Else::Block(block)) => self.block(block),
            Some(Else::If(nested)) => self.if_stmt(nested),
        }
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Int(_) | Expr::Float(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Ident(_) => {}
            Expr::List(items) => items.iter().for_each(|item| self.expr(item)),
            Expr::Unary { operand, .. } => self.expr(operand),
            Expr::Binary { op, lhs, rhs } => {
                if let SourceOp::Binary(op) = SourceOp::from(*op) {
                    self.at_least(op.purity());
                }
                self.expr(lhs);
                self.expr(rhs);
            }
            Expr::Index { target, index } => {
                self.at_least(INDEX_PURITY);
                self.expr(target);
                self.expr(index);
            }
            Expr::Member { object, .. } => self.expr(object),
            Expr::Call { callee, args } => {
                match &**callee {
                    Expr::Ident(name) if names::prelude(name) == Some(Prelude::Idiv) => {
                        self.at_least(BinaryOp::Idiv.purity());
                    }
                    Expr::Ident(name) => {
                        self.calls.insert(name);
                    }
                    callee if is_console_log(callee) => self.at_least(Purity::Impure),
                    callee => self.expr(callee),
                }
                args.iter().for_each(|arg| self.expr(arg));
            }
        }
    }
}
