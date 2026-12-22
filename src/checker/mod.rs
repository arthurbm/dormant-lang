//! O verificador de tipos: recebe a AST e devolve a [`TypedProgram`], ou a
//! lista dos erros semânticos.
//!
//! São duas passadas. A primeira ([`signatures`]) coleta as assinaturas de
//! todas as funções, para que uma função possa chamar outra declarada mais
//! abaixo no arquivo. A segunda ([`statements`] e [`expressions`]) verifica os
//! corpos e, no mesmo percurso, constrói a árvore tipada.
//!
//! O verificador não para no primeiro erro: relata todos, na ordem do fonte.
//! Um erro já relatado não gera outros em cascata (ver [`Reported`]).

mod escapes;
mod expressions;
mod names;
mod scopes;
mod signatures;
mod statements;

use std::fmt;

use crate::ast;
use crate::typed::{Helper, Param, Signature, TypedProgram, Var};

use scopes::Scope;
use signatures::{Function, Functions};

/// Um erro semântico. A AST não guarda posições, então o erro é localizado
/// pela função e pelo símbolo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticError {
    /// A função em que o erro está.
    pub function: String,
    /// O nome, operador ou comando problemático.
    pub symbol: String,
    pub message: String,
}

impl fmt::Display for SemanticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "função `{}`: `{}`: {}",
            self.function, self.symbol, self.message
        )
    }
}

impl std::error::Error for SemanticError {}

/// A prova de que um erro já foi anotado em [`Checker::errors`]. É o `Err` de
/// toda função interna do verificador: quem o recebe desiste da construção que
/// estava montando, sem relatar nada de novo.
#[derive(Debug, Clone, Copy)]
struct Reported;

type Checked<T> = Result<T, Reported>;

/// Junta os resultados, percorrendo todos mesmo depois de uma falha. O
/// `collect` direto pararia na primeira e deixaria erros sem relatar.
fn all<T>(results: impl Iterator<Item = Checked<T>>) -> Checked<Vec<T>> {
    let results: Vec<_> = results.collect();
    results.into_iter().collect()
}

/// Verifica um programa. É a porta de entrada do módulo.
pub fn check_program(program: &ast::Program) -> Result<TypedProgram, Vec<SemanticError>> {
    let mut errors = Vec::new();
    let functions = signatures::collect(&program.functions, &mut errors);

    let mut helpers = Vec::new();
    for function in &program.functions {
        let Some(declared) = functions.get(function.name.as_str()) else {
            continue;
        };
        let mut checker = Checker::new(function, declared, &functions, &mut errors);
        if let Ok(body) = checker.function_body(&function.body)
            && let Some(signature) = signature(function, declared)
        {
            helpers.push(Helper {
                signature,
                vars: checker.vars,
                body,
            });
        }
    }

    if errors.is_empty() {
        Ok(TypedProgram {
            workflows: Vec::new(),
            steps: Vec::new(),
            helpers,
        })
    } else {
        Err(errors)
    }
}

/// A assinatura para a árvore tipada, se todos os tipos dela eram válidos.
fn signature(function: &ast::Function, declared: &Function) -> Option<Signature> {
    let params = function.params.iter().zip(&declared.params);
    Some(Signature {
        name: function.name.clone(),
        export: function.export,
        params: params
            .map(|(param, ty)| {
                Some(Param {
                    name: param.name.clone(),
                    ty: ty.clone()?,
                })
            })
            .collect::<Option<_>>()?,
        return_type: declared.return_type.clone()?,
    })
}

/// O estado da verificação do corpo de uma função.
struct Checker<'a> {
    function: &'a str,
    declared: &'a Function,
    functions: &'a Functions<'a>,
    /// As variáveis criadas até aqui; a posição é o `VarId`.
    vars: Vec<Var>,
    /// Os escopos abertos, do mais externo ao mais interno.
    scopes: Vec<Scope<'a>>,
    errors: &'a mut Vec<SemanticError>,
}
