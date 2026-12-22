//! A primeira passada: as assinaturas de todas as funções do arquivo.

use std::collections::HashMap;

use crate::ast;
use crate::checker::{Checked, Reported, SemanticError, names};
use crate::ty::Ty;

/// O que o verificador sabe de uma função antes de olhar o corpo dela.
pub struct Function {
    /// Os tipos dos parâmetros. `None` é um tipo inválido, já relatado.
    pub params: Vec<Option<Ty>>,
    /// Idem.
    pub return_type: Option<Ty>,
}

/// As funções do arquivo, pelo nome.
pub type Functions<'a> = HashMap<&'a str, Function>;

pub fn collect<'a>(
    functions: &'a [ast::Function],
    errors: &mut Vec<SemanticError>,
) -> Functions<'a> {
    let mut collected = Functions::new();
    for function in functions {
        let mut report = |symbol: &str, message: String| {
            errors.push(SemanticError {
                function: function.name.clone(),
                symbol: symbol.to_string(),
                message,
            });
            Reported
        };
        if let Some(reason) = names::why_not_declarable(&function.name) {
            report(&function.name, reason.to_string());
        }
        let params = function
            .params
            .iter()
            .map(|param| resolve_type(&param.ty, &mut report).ok())
            .collect();
        let return_type = resolve_type(&function.return_type, &mut report).ok();
        let declared = Function {
            params,
            return_type,
        };
        if collected.contains_key(function.name.as_str()) {
            report(
                &function.name,
                "função declarada mais de uma vez".to_string(),
            );
        } else {
            collected.insert(function.name.as_str(), declared);
        }
    }
    collected
}

/// Troca um tipo escrito no fonte pelo tipo canônico.
pub fn resolve_type(
    ty: &ast::Type,
    report: &mut impl FnMut(&str, String) -> Reported,
) -> Checked<Ty> {
    let promise = "`Promise` só pode ser o tipo de retorno de um Workflow ou de um Step, \
                   nunca o de um valor";
    match ty {
        ast::Type::Promise(_) => Err(report("Promise", promise.to_string())),
        ast::Type::Named { name, dims } => {
            let base = match name.as_str() {
                "int" => Ty::Int,
                "float" => Ty::Float,
                "boolean" => Ty::Bool,
                "string" => Ty::Str,
                "void" => Ty::Void,
                "Promise" => return Err(report("Promise", promise.to_string())),
                _ => return Err(report(name, "tipo desconhecido".to_string())),
            };
            Ok((0..*dims).fold(base, |element, _| Ty::List(Box::new(element))))
        }
    }
}
