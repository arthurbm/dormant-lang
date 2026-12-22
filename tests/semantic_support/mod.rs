//! Apoio dos testes do verificador: rodam `check_program` sobre um texto e
//! perguntam pelo que se observa de fora (aceito, recusado e por quê, tipos).
#![allow(dead_code)]

use dormant::typed::{Expr, ExprKind, Helper, Stmt, TypedProgram, Var};
use dormant::{SemanticError, Ty, check_program, parse_program};

pub fn check(source: &str) -> Result<TypedProgram, Vec<SemanticError>> {
    let program = parse_program(source).unwrap_or_else(|err| panic!("sintaxe: {err}\n{source}"));
    check_program(&program)
}

/// O programa precisa ser aceito.
#[track_caller]
pub fn accepts(source: &str) -> TypedProgram {
    check(source).unwrap_or_else(|errors| panic!("recusado: {errors:#?}\n{source}"))
}

/// O programa precisa ser recusado com exatamente um erro, na função e no
/// símbolo dados. Devolve a mensagem.
#[track_caller]
pub fn rejects(source: &str, function: &str, symbol: &str) -> String {
    let errors = match check(source) {
        Ok(_) => panic!("aceito por engano:\n{source}"),
        Err(errors) => errors,
    };
    assert_eq!(
        errors.len(),
        1,
        "esperava um erro só: {errors:#?}\n{source}"
    );
    assert_eq!(
        (errors[0].function.as_str(), errors[0].symbol.as_str()),
        (function, symbol),
        "{errors:#?}\n{source}"
    );
    errors[0].message.clone()
}

/// Põe `body` numa auxiliar `f(): void`.
pub fn in_helper(body: &str) -> String {
    format!("function f(): void {{ {body} }}")
}

/// O tipo com que a variável `name` ficou na auxiliar `f`.
#[track_caller]
pub fn type_in_f(body: &str, name: &str) -> String {
    let program = accepts(&in_helper(body));
    var(&program.helper("f").unwrap().vars, name).ty.to_string()
}

#[track_caller]
pub fn var<'a>(vars: &'a [Var], name: &str) -> &'a Var {
    vars.iter()
        .find(|var| var.name == name)
        .unwrap_or_else(|| panic!("não há variável `{name}` em {vars:?}"))
}

/// A expressão devolvida pelo último comando da auxiliar.
#[track_caller]
pub fn returned(helper: &Helper) -> &Expr {
    match helper.body.last() {
        Some(Stmt::Return(Some(expr))) => expr,
        other => panic!("esperava um return com valor, veio {other:?}"),
    }
}

pub fn expr(kind: ExprKind, ty: Ty) -> Expr {
    Expr { kind, ty }
}
