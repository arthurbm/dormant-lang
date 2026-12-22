//! A segunda passada, nas expressões: tipos dos operadores, promoção de `int`
//! para `float`, listas e chamadas.
//!
//! O tipo de quase toda expressão se descobre de baixo para cima, sem saber
//! onde ela está. A exceção é o literal de lista: `[1, 2]` pode ser `int[]` ou
//! `float[]`, e `[]` pode ser uma lista de qualquer coisa. Por isso a
//! verificação tem duas etapas: [`Checker::draft`] monta um rascunho
//! ([`Draft`]) em que os literais de lista ainda não têm tipo, e
//! [`Checker::settle`] os fixa quando o contexto diz qual é.

use std::fmt;

use crate::ast;
use crate::checker::names::{self, Prelude};
use crate::checker::signatures::Role;
use crate::checker::{Checked, Checker, Reported, all, escapes};
use crate::ty::Ty;
use crate::typed::{BinaryOp, Expr, ExprKind, LogicalOp, Purity, UnaryOp};

pub const WORKFLOW_CALL: &str = "Workflow não pode ser chamado por outra função";

/// Uma expressão verificada, com os literais de lista ainda por tipar.
pub enum Draft {
    Done(Expr),
    List(Vec<Draft>),
}

/// O que já se sabe do tipo de um [`Draft`].
#[derive(Clone)]
enum Shape {
    /// O elemento de `[]`: nada se sabe.
    Unknown,
    Scalar(Ty),
    List(Box<Shape>),
}

impl Shape {
    fn of(ty: &Ty) -> Shape {
        match ty {
            Ty::List(element) => Shape::List(Box::new(Shape::of(element))),
            scalar => Shape::Scalar(scalar.clone()),
        }
    }

    /// O tipo, se não sobrou nada desconhecido.
    fn known(self) -> Option<Ty> {
        match self {
            Shape::Unknown => None,
            Shape::Scalar(ty) => Some(ty),
            Shape::List(element) => Some(Ty::List(Box::new(element.known()?))),
        }
    }

    /// O menor tipo que serve para os dois, ou o par que não combina.
    fn join(self, other: Shape) -> Result<Shape, (Shape, Shape)> {
        match (self, other) {
            (Shape::Unknown, known) | (known, Shape::Unknown) => Ok(known),
            (Shape::List(a), Shape::List(b)) => match a.join(*b) {
                Ok(element) => Ok(Shape::List(Box::new(element))),
                Err((a, b)) => Err((Shape::List(Box::new(a)), Shape::List(Box::new(b)))),
            },
            (Shape::Scalar(a), Shape::Scalar(b)) if a == b => Ok(Shape::Scalar(a)),
            (Shape::Scalar(Ty::Int), Shape::Scalar(Ty::Float))
            | (Shape::Scalar(Ty::Float), Shape::Scalar(Ty::Int)) => Ok(Shape::Scalar(Ty::Float)),
            (a, b) => Err((a, b)),
        }
    }
}

/// Como o [`Ty`]; o elemento desconhecido não aparece, e `[]` fica `[]`.
impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Shape::Unknown => Ok(()),
            Shape::Scalar(ty) => write!(f, "{ty}"),
            Shape::List(element) => write!(f, "{element}[]"),
        }
    }
}

impl<'a> Checker<'a> {
    /// Verifica uma expressão num lugar que não impõe um tipo. `symbol` é quem
    /// aparece no erro.
    pub fn infer(&mut self, expr: &ast::Expr, symbol: &str) -> Checked<Expr> {
        let draft = self.draft(expr)?;
        self.settle_alone(draft, symbol)
    }

    /// Verifica uma expressão num lugar que exige o tipo `ty`.
    pub fn expect(&mut self, expr: &ast::Expr, ty: &Ty, symbol: &str) -> Checked<Expr> {
        let draft = self.draft(expr)?;
        self.settle(draft, ty, symbol)
    }

    /// Fixa um rascunho no tipo `ty`, promovendo `int` para `float` se
    /// preciso. Num literal de lista, a promoção é elemento a elemento; uma
    /// lista que já tem tipo não é convertida (listas são invariantes).
    fn settle(&mut self, draft: Draft, ty: &Ty, symbol: &str) -> Checked<Expr> {
        match (draft, ty) {
            (Draft::List(items), Ty::List(element)) => {
                let items = all(items
                    .into_iter()
                    .map(|item| self.settle(item, element, symbol)))?;
                Ok(Expr {
                    kind: ExprKind::List(items),
                    ty: ty.clone(),
                })
            }
            (Draft::List(_), _) => {
                Err(self.error(symbol, format!("esperava `{ty}`, encontrou uma lista")))
            }
            (Draft::Done(expr), _) if expr.ty == *ty => Ok(expr),
            (Draft::Done(expr), Ty::Float) if expr.ty == Ty::Int => Ok(promote(expr)),
            (Draft::Done(expr), _) => {
                let message = format!("esperava `{ty}`, encontrou `{}`", expr.ty);
                Err(self.error(symbol, message))
            }
        }
    }

    /// Fixa um rascunho no tipo que os próprios elementos determinam.
    fn settle_alone(&mut self, draft: Draft, symbol: &str) -> Checked<Expr> {
        if let Draft::Done(expr) = draft {
            return Ok(expr);
        }
        match self.shape(&draft, symbol)?.known() {
            Some(ty) => self.settle(draft, &ty, symbol),
            None => Err(self.error(
                symbol,
                "não dá para saber o tipo da lista vazia `[]`; anote o tipo (`const xs: int[] = []`)",
            )),
        }
    }

    fn shape(&mut self, draft: &Draft, symbol: &str) -> Checked<Shape> {
        match draft {
            Draft::Done(expr) => Ok(Shape::of(&expr.ty)),
            Draft::List(items) => {
                let mut element = Shape::Unknown;
                for item in items {
                    let item = self.shape(item, symbol)?;
                    element = element.join(item).map_err(|(a, b)| {
                        let message = format!("lista com elementos de tipos `{a}` e `{b}`");
                        self.error(symbol, message)
                    })?;
                }
                Ok(Shape::List(Box::new(element)))
            }
        }
    }

    fn draft(&mut self, expr: &ast::Expr) -> Checked<Draft> {
        if let ast::Expr::List(items) = expr {
            let items = all(items.iter().map(|item| self.draft(item)))?;
            return Ok(Draft::List(items));
        }
        let (kind, ty) = match expr {
            ast::Expr::List(_) => unreachable!("tratado acima"),
            ast::Expr::Int(n) => (ExprKind::Int(*n), Ty::Int),
            ast::Expr::Float(x) => (ExprKind::Float(*x), Ty::Float),
            ast::Expr::Bool(b) => (ExprKind::Bool(*b), Ty::Bool),
            ast::Expr::Str(raw) => {
                let text = escapes::decode(raw)
                    .map_err(|invalid| self.error(&invalid.escape, invalid.reason))?;
                (ExprKind::Str(text), Ty::Str)
            }
            ast::Expr::Ident(name) => self.ident(name)?,
            ast::Expr::Unary { op, operand } => self.unary(*op, operand)?,
            ast::Expr::Binary { op, lhs, rhs } => self.binary(*op, lhs, rhs)?,
            ast::Expr::Call { callee, args } => self.call(callee, args)?,
            ast::Expr::Index { target, index } => self.index(target, index)?,
            ast::Expr::Member { .. } => {
                return Err(self.error(
                    &callee_text(expr),
                    "acesso com `.` só existe na chamada `console.log(…)`",
                ));
            }
        };
        Ok(Draft::Done(Expr { kind, ty }))
    }

    /// Um nome usado como valor.
    fn ident(&mut self, name: &str) -> Checked<(ExprKind, Ty)> {
        if let Some(var) = self.read(name)? {
            return Ok((ExprKind::Var(var), self.vars[var.0].ty.clone()));
        }
        match names::prelude(name) {
            Some(Prelude::Constant(value)) => return Ok((ExprKind::Int(value), Ty::Int)),
            Some(Prelude::Console) => {
                return Err(self.error(name, "só existe na chamada `console.log(…)`"));
            }
            Some(Prelude::Idiv | Prelude::Sleep) => {
                return Err(self.error(name, "é uma função, e funções não são valores"));
            }
            None => {}
        }
        Err(if self.functions.get(name).is_some() {
            self.error(name, "é uma função, e funções não são valores")
        } else {
            self.undeclared(name, "nome não declarado")
        })
    }

    pub fn undeclared(&mut self, name: &str, message: &str) -> Reported {
        if names::is_js_reserved(name) {
            self.error(
                name,
                "palavra reservada do JavaScript, fora do subconjunto da linguagem",
            )
        } else {
            self.error(name, message)
        }
    }

    fn unary(&mut self, op: ast::UnaryOp, operand: &ast::Expr) -> Checked<(ExprKind, Ty)> {
        let (op, operand) = match op {
            ast::UnaryOp::Not => (UnaryOp::Not, self.expect(operand, &Ty::Bool, "!")?),
            ast::UnaryOp::Neg => {
                let operand = self.infer(operand, "-")?;
                if !is_numeric(&operand.ty) {
                    let message = format!("esperava um número, encontrou `{}`", operand.ty);
                    return Err(self.error("-", message));
                }
                (UnaryOp::Neg, operand)
            }
        };
        let ty = operand.ty.clone();
        let operand = Box::new(operand);
        Ok((ExprKind::Unary { op, operand }, ty))
    }

    fn binary(
        &mut self,
        op: ast::BinaryOp,
        lhs: &ast::Expr,
        rhs: &ast::Expr,
    ) -> Checked<(ExprKind, Ty)> {
        use ast::BinaryOp as Op;
        let symbol = operator_text(op);

        let logical = match op {
            Op::And => Some(LogicalOp::And),
            Op::Or => Some(LogicalOp::Or),
            _ => None,
        };
        if let Some(op) = logical {
            let lhs = self.expect(lhs, &Ty::Bool, symbol);
            let rhs = self.expect(rhs, &Ty::Bool, symbol);
            let (lhs, rhs) = (Box::new(lhs?), Box::new(rhs?));
            return Ok((ExprKind::Logical { op, lhs, rhs }, Ty::Bool));
        }

        let lhs = self.infer(lhs, symbol);
        let rhs = self.infer(rhs, symbol);
        let (lhs, rhs) = (lhs?, rhs?);
        let types = format!("`{}` e `{}`", lhs.ty, rhs.ty);
        let numeric = is_numeric(&lhs.ty) && is_numeric(&rhs.ty);
        // `None` no tipo do resultado: o mesmo dos operandos.
        let (op, result) = match op {
            Op::Add if numeric => (BinaryOp::Add, None),
            Op::Add if can_concat(&lhs.ty, &rhs.ty) => {
                let (lhs, rhs) = (Box::new(lhs), Box::new(rhs));
                let op = BinaryOp::Concat;
                return Ok((ExprKind::Binary { op, lhs, rhs }, Ty::Str));
            }
            Op::Add => {
                let message = format!(
                    "soma dois números ou concatena `string` com um escalar, encontrou {types}"
                );
                return Err(self.error(symbol, message));
            }
            Op::Sub if numeric => (BinaryOp::Sub, None),
            Op::Mul if numeric => (BinaryOp::Mul, None),
            Op::Rem if numeric => (BinaryOp::Rem, None),
            Op::Div if numeric => {
                let (lhs, rhs) = (Box::new(to_float(lhs)), Box::new(to_float(rhs)));
                let op = BinaryOp::Div;
                return Ok((ExprKind::Binary { op, lhs, rhs }, Ty::Float));
            }
            Op::Lt if numeric => (BinaryOp::Lt, Some(Ty::Bool)),
            Op::Le if numeric => (BinaryOp::Le, Some(Ty::Bool)),
            Op::Gt if numeric => (BinaryOp::Gt, Some(Ty::Bool)),
            Op::Ge if numeric => (BinaryOp::Ge, Some(Ty::Bool)),
            Op::StrictEq | Op::StrictNe => {
                if matches!((&lhs.ty, &rhs.ty), (Ty::List(_), _) | (_, Ty::List(_))) {
                    let message = "lista não pode ser comparada: em JavaScript a igualdade \
                                   seria entre referências, e não entre os elementos";
                    return Err(self.error(symbol, message));
                }
                let same_scalar = lhs.ty == rhs.ty && lhs.ty != Ty::Void;
                if !numeric && !same_scalar {
                    let message = format!("não dá para comparar {types}");
                    return Err(self.error(symbol, message));
                }
                let op = if op == Op::StrictEq {
                    BinaryOp::Eq
                } else {
                    BinaryOp::Ne
                };
                (op, Some(Ty::Bool))
            }
            Op::Sub | Op::Mul | Op::Div | Op::Rem | Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                let message = format!("esperava dois números, encontrou {types}");
                return Err(self.error(symbol, message));
            }
            Op::And | Op::Or => unreachable!("tratados acima"),
        };
        let (lhs, rhs) = if lhs.ty == rhs.ty {
            (lhs, rhs)
        } else {
            (to_float(lhs), to_float(rhs))
        };
        let ty = result.unwrap_or_else(|| lhs.ty.clone());
        let (lhs, rhs) = (Box::new(lhs), Box::new(rhs));
        Ok((ExprKind::Binary { op, lhs, rhs }, ty))
    }

    fn index(&mut self, target: &ast::Expr, index: &ast::Expr) -> Checked<(ExprKind, Ty)> {
        let target = self.infer(target, "[]");
        let index = self.expect(index, &Ty::Int, "[]");
        let (target, index) = (Box::new(target?), Box::new(index?));
        match target.ty.clone() {
            Ty::List(element) => Ok((ExprKind::Index { target, index }, *element)),
            other => {
                let message = format!("só listas podem ser indexadas, encontrou `{other}`");
                Err(self.error("[]", message))
            }
        }
    }

    fn call(&mut self, callee: &ast::Expr, args: &[ast::Expr]) -> Checked<(ExprKind, Ty)> {
        let name = match callee {
            ast::Expr::Ident(name) => name.as_str(),
            _ if is_console_log(callee) => return self.log(args),
            ast::Expr::Member { .. } => {
                return Err(self.error(
                    &callee_text(callee),
                    "acesso com `.` só existe na chamada `console.log(…)`",
                ));
            }
            _ => return Err(self.error("()", "só uma função, pelo nome, pode ser chamada")),
        };
        if self.read(name)?.is_some() {
            return Err(self.error(name, "é uma variável, e só funções podem ser chamadas"));
        }
        match names::prelude(name) {
            Some(Prelude::Idiv) => {
                let params = [Some(Ty::Int), Some(Ty::Int)];
                let mut args = self.args(name, &params, args)?.into_iter();
                let (Some(lhs), Some(rhs)) = (args.next(), args.next()) else {
                    unreachable!("`args` confere a aridade");
                };
                let (op, lhs, rhs) = (BinaryOp::Idiv, Box::new(lhs), Box::new(rhs));
                return Ok((ExprKind::Binary { op, lhs, rhs }, Ty::Int));
            }
            Some(Prelude::Sleep) => return Err(self.call_without_await(name)),
            Some(Prelude::Constant(_) | Prelude::Console) => {
                return Err(self.error(name, "não é uma função"));
            }
            None => {}
        }
        let functions = self.functions;
        let Some(function) = functions.get(name) else {
            return Err(self.undeclared(name, "função não declarada"));
        };
        match function.role {
            Role::Helper(Purity::Impure) if self.function.role == Role::Workflow => {
                return Err(self.error(
                    name,
                    "Workflow não pode chamar uma função que chega a `console.log`; chame-a de \
                     um Step",
                ));
            }
            Role::Helper(_) => {}
            Role::Step => return Err(self.call_without_await(name)),
            Role::Workflow => return Err(self.error(name, WORKFLOW_CALL)),
        }
        let params: Vec<_> = function.params.iter().map(|(_, ty)| ty.clone()).collect();
        let args = self.args(name, &params, args)?;
        let ty = function.return_type.clone().ok_or(Reported)?;
        let helper = name.to_string();
        Ok((ExprKind::Call { helper, args }, ty))
    }

    /// Um Step ou `sleep` chamado como se fosse uma função comum.
    fn call_without_await(&mut self, name: &str) -> Reported {
        self.error(
            name,
            match self.function.role {
                Role::Workflow => {
                    "falta o `await`: um Step ou `sleep` só pode ser chamado com `await`, no \
                     nível superior do Workflow"
                }
                Role::Step => "Step não pode chamar outro Step nem `sleep`",
                Role::Helper(_) => "função sem diretiva não pode chamar um Step nem `sleep`",
            },
        )
    }

    /// `console.log` aceita qualquer quantidade de valores de qualquer tipo.
    fn log(&mut self, args: &[ast::Expr]) -> Checked<(ExprKind, Ty)> {
        if self.function.role == Role::Workflow {
            return Err(self.error(
                "console.log",
                "Workflow não pode ter efeitos colaterais; imprima num Step",
            ));
        }
        let args = all(args.iter().map(|arg| self.infer(arg, "console.log")))?;
        Ok((ExprKind::Log(args), Ty::Void))
    }

    /// Confere a quantidade e os tipos dos argumentos de `callee`.
    pub fn args(
        &mut self,
        callee: &str,
        params: &[Option<Ty>],
        args: &[ast::Expr],
    ) -> Checked<Vec<Expr>> {
        if args.len() != params.len() {
            let (expected, found) = (params.len(), args.len());
            let message = format!("esperava {expected} argumento(s), recebeu {found}");
            return Err(self.error(callee, message));
        }
        all(args.iter().zip(params).map(|(arg, ty)| match ty {
            Some(ty) => self.expect(arg, ty, callee),
            None => self.draft(arg).and(Err(Reported)),
        }))
    }
}

fn promote(expr: Expr) -> Expr {
    Expr {
        kind: ExprKind::Promote(Box::new(expr)),
        ty: Ty::Float,
    }
}

/// Um número como `float`, promovido se for `int`.
fn to_float(expr: Expr) -> Expr {
    if expr.ty == Ty::Int {
        promote(expr)
    } else {
        expr
    }
}

fn is_numeric(ty: &Ty) -> bool {
    matches!(ty, Ty::Int | Ty::Float)
}

fn can_concat(lhs: &Ty, rhs: &Ty) -> bool {
    let scalar = |ty: &Ty| matches!(ty, Ty::Str | Ty::Int | Ty::Float | Ty::Bool);
    (*lhs == Ty::Str && scalar(rhs)) || (scalar(lhs) && *rhs == Ty::Str)
}

/// `console.log`, sem os parênteses.
pub fn is_console_log(expr: &ast::Expr) -> bool {
    matches!(expr, ast::Expr::Member { object, property }
        if property == "log" && matches!(&**object, ast::Expr::Ident(name) if name == "console"))
}

/// O texto de um alvo de chamada para as mensagens: `f`, `console.error`.
pub fn callee_text(expr: &ast::Expr) -> String {
    match expr {
        ast::Expr::Ident(name) => name.clone(),
        ast::Expr::Member { object, property } => format!("{}.{property}", callee_text(object)),
        _ => String::new(),
    }
}

fn operator_text(op: ast::BinaryOp) -> &'static str {
    match op {
        ast::BinaryOp::Or => "||",
        ast::BinaryOp::And => "&&",
        ast::BinaryOp::StrictEq => "===",
        ast::BinaryOp::StrictNe => "!==",
        ast::BinaryOp::Lt => "<",
        ast::BinaryOp::Le => "<=",
        ast::BinaryOp::Gt => ">",
        ast::BinaryOp::Ge => ">=",
        ast::BinaryOp::Add => "+",
        ast::BinaryOp::Sub => "-",
        ast::BinaryOp::Mul => "*",
        ast::BinaryOp::Div => "/",
        ast::BinaryOp::Rem => "%",
    }
}
