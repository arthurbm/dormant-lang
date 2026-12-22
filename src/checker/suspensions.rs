//! A segunda passada, no nível superior de um Workflow: cada `await` vira um
//! Ponto de suspensão numerado.

use crate::ast;
use crate::checker::expressions::{WORKFLOW_CALL, is_console_log};
use crate::checker::names::{self, Prelude};
use crate::checker::signatures::Role;
use crate::checker::{Checked, Checker, Reported, all};
use crate::ty::Ty;
use crate::typed::{Expr, ExprKind, Stmt, SuspensionId, VarId, WorkflowStmt};

/// O que um `await` espera.
enum Awaited {
    Step {
        name: String,
        args: Vec<Expr>,
        /// `None` se a assinatura do Step tinha erro.
        result: Option<Ty>,
    },
    Sleep {
        duration: Expr,
    },
}

const NOT_AWAITABLE: &str = "`await` só pode esperar a chamada de um Step ou de `sleep`";

impl<'a> Checker<'a> {
    pub fn workflow_stmts(&mut self, stmts: &'a [ast::Stmt]) -> Checked<Vec<WorkflowStmt>> {
        let stmts = all(stmts.iter().map(|stmt| self.workflow_stmt(stmt)))?;
        Ok(stmts.into_iter().flatten().collect())
    }

    /// Um comando do nível superior. Só `x = await sleep(…)` vira dois.
    fn workflow_stmt(&mut self, stmt: &'a ast::Stmt) -> Checked<Vec<WorkflowStmt>> {
        let (awaited, dst) = match stmt {
            ast::Stmt::VarDecl {
                kind,
                name,
                ty,
                value,
            } if value.awaited => {
                let awaited = self.awaited(&value.expr);
                let ty = match (ty, &awaited) {
                    (Some(annotation), _) => self.resolve_type(annotation),
                    (None, Ok(awaited)) => awaited.result().ok_or(Reported),
                    (None, Err(reported)) => Err(*reported),
                };
                let is_const = *kind == ast::DeclKind::Const;
                let var = self.declare(name, ty.ok(), is_const);
                (awaited?, Some((name, var?)))
            }
            ast::Stmt::Assign { name, value } if value.awaited => {
                let var = self.assignable(name);
                (self.awaited(&value.expr)?, Some((name, var?)))
            }
            ast::Stmt::ExprStmt(value) if value.awaited => (self.awaited(&value.expr)?, None),
            _ => return Ok(vec![WorkflowStmt::Stmt(self.stmt(stmt)?)]),
        };
        if let Some((name, var)) = dst {
            self.require_result_fits(&awaited, var, name)?;
        }
        Ok(self.suspend(awaited, dst.map(|(_, var)| var)))
    }

    /// O resultado do `await` precisa caber na variável, com a mesma promoção
    /// de `int` para `float` das outras atribuições.
    fn require_result_fits(&mut self, awaited: &Awaited, var: VarId, name: &str) -> Checked<()> {
        let result = awaited.result().ok_or(Reported)?;
        let ty = self.vars[var.0].ty.clone();
        if result == ty || (result == Ty::Int && ty == Ty::Float) {
            return Ok(());
        }
        let message = format!("esperava `{ty}`, encontrou `{result}`");
        Err(self.error(name, message))
    }

    /// Numera o Ponto de suspensão e o põe na árvore.
    fn suspend(&mut self, awaited: Awaited, dst: Option<VarId>) -> Vec<WorkflowStmt> {
        let suspension_id = SuspensionId(self.suspensions);
        self.suspensions += 1;
        match awaited {
            Awaited::Step { name, args, .. } => vec![WorkflowStmt::StepCall {
                suspension_id,
                dst,
                step: name,
                args,
            }],
            Awaited::Sleep { duration } => {
                let assign_void = dst.map(|var| {
                    WorkflowStmt::Stmt(Stmt::Assign {
                        var,
                        value: Expr {
                            kind: ExprKind::Void,
                            ty: Ty::Void,
                        },
                    })
                });
                let sleep = WorkflowStmt::Sleep {
                    suspension_id,
                    duration,
                };
                std::iter::once(sleep).chain(assign_void).collect()
            }
        }
    }

    fn awaited(&mut self, expr: &ast::Expr) -> Checked<Awaited> {
        let ast::Expr::Call { callee, args } = expr else {
            return Err(self.error("await", NOT_AWAITABLE));
        };
        let name = match &**callee {
            ast::Expr::Ident(name) => name,
            callee if is_console_log(callee) => {
                return Err(self.error("console.log", NOT_AWAITABLE));
            }
            _ => return Err(self.error("await", NOT_AWAITABLE)),
        };
        if self.read(name)?.is_some() {
            return Err(self.error(name, "é uma variável, e só funções podem ser chamadas"));
        }
        match names::prelude(name) {
            Some(Prelude::Sleep) => {
                let mut args = self.args(name, &[Some(Ty::Int)], args)?;
                let duration = args.remove(0);
                return Ok(Awaited::Sleep { duration });
            }
            Some(_) => return Err(self.error(name, NOT_AWAITABLE)),
            None => {}
        }
        let functions = self.functions;
        let Some(function) = functions.get(name) else {
            return Err(self.undeclared(name, "função não declarada"));
        };
        match function.role {
            Role::Step => {}
            Role::Workflow => return Err(self.error(name, WORKFLOW_CALL)),
            Role::Helper(_) => return Err(self.error(name, NOT_AWAITABLE)),
        }
        let params: Vec<_> = function.params.iter().map(|(_, ty)| ty.clone()).collect();
        Ok(Awaited::Step {
            name: name.clone(),
            args: self.args(name, &params, args)?,
            result: function.return_type.clone(),
        })
    }
}

impl Awaited {
    fn result(&self) -> Option<Ty> {
        match self {
            Awaited::Step { result, .. } => result.clone(),
            Awaited::Sleep { .. } => Some(Ty::Void),
        }
    }
}
