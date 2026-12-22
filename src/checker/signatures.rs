//! A primeira passada: as assinaturas de todas as funções do arquivo.

use std::collections::HashMap;

use crate::ast::{self, Directive};
use crate::checker::{Checked, ExternalStepDecl, Reported, SemanticError, names, purity};
use crate::ty::Ty;
use crate::typed::{Param, Purity, Signature};

/// O papel de uma função, que decide o que ela pode fazer e quem a chama.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Workflow,
    Step,
    Helper(Purity),
}

/// O que o verificador sabe de uma função antes de olhar o corpo dela.
pub struct Function<'a> {
    pub name: &'a str,
    pub export: bool,
    pub role: Role,
    /// Nome e tipo. `None` é um tipo inválido, já relatado.
    pub params: Vec<(&'a str, Option<Ty>)>,
    /// O tipo do valor devolvido, sem o `Promise`. `None` como em `params`.
    pub return_type: Option<Ty>,
    /// `None` num Step externo.
    pub body: Option<&'a [ast::Stmt]>,
}

impl Function<'_> {
    /// A assinatura para a árvore tipada, se todos os tipos eram válidos.
    pub fn signature(&self) -> Checked<Signature> {
        let param = |(name, ty): &(&str, Option<Ty>)| {
            Ok(Param {
                name: name.to_string(),
                ty: ty.clone().ok_or(Reported)?,
            })
        };
        Ok(Signature {
            name: self.name.to_string(),
            export: self.export,
            params: self.params.iter().map(param).collect::<Checked<_>>()?,
            return_type: self.return_type.clone().ok_or(Reported)?,
        })
    }
}

/// As funções do arquivo.
pub struct Functions<'a> {
    /// Todas, na ordem do fonte.
    pub all: Vec<Function<'a>>,
    /// A posição em `all`. Se um nome se repete, vale a primeira.
    by_name: HashMap<&'a str, usize>,
}

impl<'a> Functions<'a> {
    pub fn get(&self, name: &str) -> Option<&Function<'a>> {
        self.by_name.get(name).map(|&index| &self.all[index])
    }
}

/// A parte de uma declaração que não depende do corpo.
struct Header<'a> {
    name: &'a str,
    is_async: bool,
    params: &'a [ast::Param],
    return_type: &'a ast::Type,
}

pub fn collect<'a>(
    program: &'a ast::Program,
    external_steps: &'a [ExternalStepDecl],
    errors: &mut Vec<SemanticError>,
) -> Functions<'a> {
    let purity = purity::classify(&program.functions);
    let mut functions = Functions {
        all: Vec::new(),
        by_name: HashMap::new(),
    };
    for function in &program.functions {
        let header = Header {
            name: &function.name,
            is_async: function.is_async,
            params: &function.params,
            return_type: &function.return_type,
        };
        let role = match function.directive {
            Some(Directive::Workflow) => Role::Workflow,
            Some(Directive::Step) => Role::Step,
            None => Role::Helper(purity[function.name.as_str()]),
        };
        functions.add(header, role, function.export, Some(&function.body), errors);
    }
    for step in external_steps {
        let header = Header {
            name: &step.name,
            is_async: step.is_async,
            params: &step.params,
            return_type: &step.return_type,
        };
        functions.add(header, Role::Step, true, None, errors);
    }
    functions
}

impl<'a> Functions<'a> {
    fn add(
        &mut self,
        header: Header<'a>,
        role: Role,
        export: bool,
        body: Option<&'a [ast::Stmt]>,
        errors: &mut Vec<SemanticError>,
    ) {
        let name = header.name;
        let mut report = |symbol: &str, message: &str| {
            errors.push(SemanticError {
                function: name.to_string(),
                symbol: symbol.to_string(),
                message: message.to_string(),
            });
            Reported
        };
        if let Some(reason) = names::why_not_declarable(name) {
            report(name, reason);
        }
        if self.by_name.contains_key(name) {
            report(name, "função declarada mais de uma vez");
        } else {
            self.by_name.insert(name, self.all.len());
        }
        let params = header.params.iter().map(|param| {
            let ty = resolve_type(&param.ty, &mut report);
            (param.name.as_str(), ty.ok())
        });
        let params = params.collect();
        let return_type = return_type(&header, role, &mut report);
        self.all.push(Function {
            name,
            export,
            role,
            params,
            return_type: return_type.ok(),
            body,
        });
    }
}

/// O tipo devolvido, conferindo o par `async`/`Promise<T>`: Workflows e Steps
/// precisam dos dois, e auxiliares não podem ter nenhum.
fn return_type(
    header: &Header,
    role: Role,
    report: &mut impl FnMut(&str, &str) -> Reported,
) -> Checked<Ty> {
    let (is_promise, value_type) = match header.return_type {
        ast::Type::Promise(inner) => (true, &**inner),
        named => (false, named),
    };
    let ty = resolve_type(value_type, report)?;
    let role = match role {
        Role::Helper(_) => {
            if header.is_async || is_promise {
                report(
                    header.name,
                    "função sem `\"use workflow\"` nem `\"use step\"` não pode ser `async` nem \
                     devolver `Promise`",
                );
            }
            return Ok(ty);
        }
        Role::Workflow => "Workflow",
        Role::Step => "Step",
    };
    if !header.is_async || !is_promise {
        report(
            header.name,
            &format!("{role} precisa ser `async` e devolver `Promise<{ty}>`"),
        );
    }
    Ok(ty)
}

/// O erro de um tipo que passa de [`Ty::MAX_DIMS`].
pub fn too_many_dims() -> String {
    format!(
        "listas aninhadas demais: o limite é de {} níveis",
        Ty::MAX_DIMS
    )
}

/// Troca um tipo escrito no fonte pelo tipo canônico.
pub fn resolve_type(
    ty: &ast::Type,
    report: &mut impl FnMut(&str, &str) -> Reported,
) -> Checked<Ty> {
    let promise = "`Promise` só pode ser o tipo de retorno de um Workflow ou de um Step, nunca o \
                   de um valor";
    let ast::Type::Named { name, dims } = ty else {
        return Err(report("Promise", promise));
    };
    match Ty::scalar(name) {
        Some(_) if *dims > Ty::MAX_DIMS => Err(report(name, &too_many_dims())),
        Some(ty) => Ok(ty.nested(*dims)),
        None if name == "Promise" => Err(report("Promise", promise)),
        None => Err(report(name, "tipo desconhecido")),
    }
}
