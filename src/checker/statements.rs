//! A segunda passada, nos comandos: corpos de função, blocos e retornos.

use crate::ast;
use crate::checker::scopes::Scope;
use crate::checker::signatures::{self, Function, Functions, Role};
use crate::checker::{Checked, Checker, Reported, SemanticError, all};
use crate::ty::Ty;
use crate::typed::Stmt;

impl<'a> Checker<'a> {
    /// Abre o escopo da função e declara os parâmetros, que ficam com os
    /// primeiros `VarId`s.
    pub fn new(
        function: &'a Function<'a>,
        functions: &'a Functions<'a>,
        errors: &'a mut Vec<SemanticError>,
    ) -> Self {
        let mut checker = Checker {
            function,
            functions,
            vars: Vec::new(),
            scopes: vec![Scope::of_block(function.body.unwrap_or_default())],
            suspensions: 0,
            errors,
        };
        for (name, ty) in &function.params {
            // Se falhar, o erro já está anotado.
            let _ = checker.declare(name, ty.clone(), false);
        }
        checker
    }

    /// Anota um erro nesta função.
    pub fn error(&mut self, symbol: &str, message: impl Into<String>) -> Reported {
        self.errors.push(SemanticError {
            function: self.function.name.to_string(),
            symbol: symbol.to_string(),
            message: message.into(),
        });
        Reported
    }

    /// O corpo inteiro de uma função, no escopo que [`Checker::new`] abriu.
    /// `stmts` é quem verifica os comandos do nível superior.
    pub fn function_body<S>(
        &mut self,
        body: &'a [ast::Stmt],
        stmts: impl FnOnce(&mut Self, &'a [ast::Stmt]) -> Checked<Vec<S>>,
    ) -> Checked<Vec<S>> {
        let checked = stmts(self, body);
        self.require_return(body)?;
        checked
    }

    /// Verifica todos os comandos, mesmo depois de um erro, para relatar todos.
    pub fn stmts(&mut self, stmts: &'a [ast::Stmt]) -> Checked<Vec<Stmt>> {
        all(stmts.iter().map(|stmt| self.stmt(stmt)))
    }

    fn block(&mut self, block: &'a [ast::Stmt]) -> Checked<Vec<Stmt>> {
        self.scopes.push(Scope::of_block(block));
        let checked = self.stmts(block);
        self.scopes.pop();
        checked
    }

    /// Um comando que não suspende.
    pub fn stmt(&mut self, stmt: &'a ast::Stmt) -> Checked<Stmt> {
        match stmt {
            ast::Stmt::VarDecl {
                kind,
                name,
                ty,
                value,
            } => {
                let is_const = *kind == ast::DeclKind::Const;
                let Some(annotation) = ty else {
                    let value = self
                        .without_await(value)
                        .and_then(|value| self.infer(value, name));
                    let ty = value.as_ref().ok().map(|value| value.ty.clone());
                    let var = self.declare(name, ty, is_const);
                    return Ok(Stmt::Assign {
                        var: var?,
                        value: value?,
                    });
                };
                let ty = self.resolve_type(annotation);
                let value = match &ty {
                    Ok(ty) => self
                        .without_await(value)
                        .and_then(|value| self.expect(value, ty, name)),
                    Err(reported) => Err(*reported),
                };
                let var = self.declare(name, ty.ok(), is_const);
                Ok(Stmt::Assign {
                    var: var?,
                    value: value?,
                })
            }
            ast::Stmt::Assign { name, value } => {
                let var = self.assignable(name)?;
                let ty = self.vars[var.0].ty.clone();
                let value = self.without_await(value)?;
                let value = self.expect(value, &ty, name)?;
                Ok(Stmt::Assign { var, value })
            }
            ast::Stmt::If(if_stmt) => self.if_stmt(if_stmt),
            ast::Stmt::While { cond, body } => {
                let cond = self.expect(cond, &Ty::Bool, "while");
                let body = self.block(body);
                Ok(Stmt::While {
                    cond: cond?,
                    body: body?,
                })
            }
            ast::Stmt::Return(value) => self.return_stmt(value.as_ref()),
            ast::Stmt::ExprStmt(value) => {
                let value = self.without_await(value)?;
                Ok(Stmt::Expr(self.infer(value, "[]")?))
            }
        }
    }

    /// A expressão de um comando que não pode suspender. Recusa o `await`.
    fn without_await<'v>(&mut self, value: &'v ast::Value) -> Checked<&'v ast::Expr> {
        if !value.awaited {
            return Ok(&value.expr);
        }
        Err(self.error(
            "await",
            match self.function.role {
                Role::Workflow => {
                    "só pode aparecer no nível superior do corpo do Workflow, nunca dentro de \
                     `if` ou `while`"
                }
                Role::Step | Role::Helper(_) => "só pode aparecer no corpo de um Workflow",
            },
        ))
    }

    fn if_stmt(&mut self, if_stmt: &'a ast::If) -> Checked<Stmt> {
        let cond = self.expect(&if_stmt.cond, &Ty::Bool, "if");
        let then_block = self.block(&if_stmt.then_block);
        let else_block = match &if_stmt.else_branch {
            None => Ok(Vec::new()),
            Some(ast::Else::Block(block)) => self.block(block),
            Some(ast::Else::If(nested)) => self.if_stmt(nested).map(|nested| vec![nested]),
        };
        Ok(Stmt::If {
            cond: cond?,
            then_block: then_block?,
            else_block: else_block?,
        })
    }

    fn return_stmt(&mut self, value: Option<&'a ast::Expr>) -> Checked<Stmt> {
        let function = self.function;
        match (value, &function.return_type) {
            (Some(value), Some(ty)) => Ok(Stmt::Return(Some(self.expect(value, ty, "return")?))),
            (Some(value), None) => {
                self.infer(value, "return")?;
                Err(Reported)
            }
            (None, Some(Ty::Void)) => Ok(Stmt::Return(None)),
            (None, Some(ty)) => {
                let message = format!("falta o valor: a função devolve `{ty}`");
                Err(self.error("return", message))
            }
            (None, None) => Err(Reported),
        }
    }

    fn require_return(&mut self, body: &[ast::Stmt]) -> Checked<()> {
        match &self.function.return_type {
            Some(Ty::Void) | None => Ok(()),
            Some(_) if always_leaves(body) => Ok(()),
            Some(ty) => {
                let message =
                    format!("nem todo caminho termina com um `return`, e a função devolve `{ty}`");
                Err(self.error("return", message))
            }
        }
    }

    pub fn resolve_type(&mut self, ty: &ast::Type) -> Checked<Ty> {
        signatures::resolve_type(ty, &mut |symbol, message| self.error(symbol, message))
    }
}

/// Se a execução nunca passa do fim deste bloco. A regra é a do `tsc` para o
/// que ela aceita: um `while (true)` também conta, porque a linguagem não tem
/// `break`. Outras condições constantes não são avaliadas.
fn always_leaves(block: &[ast::Stmt]) -> bool {
    block.iter().any(|stmt| match stmt {
        ast::Stmt::Return(_) => true,
        ast::Stmt::If(if_stmt) => if_always_leaves(if_stmt),
        ast::Stmt::While { cond, .. } => *cond == ast::Expr::Bool(true),
        ast::Stmt::VarDecl { .. } | ast::Stmt::Assign { .. } | ast::Stmt::ExprStmt(_) => false,
    })
}

fn if_always_leaves(if_stmt: &ast::If) -> bool {
    always_leaves(&if_stmt.then_block)
        && match &if_stmt.else_branch {
            None => false,
            Some(ast::Else::Block(block)) => always_leaves(block),
            Some(ast::Else::If(nested)) => if_always_leaves(nested),
        }
}
