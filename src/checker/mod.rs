//! O verificador de tipos: recebe a AST e devolve a [`TypedProgram`], ou a
//! lista dos erros semânticos.
//!
//! São duas passadas. A primeira ([`signatures`]) coleta as assinaturas de
//! todas as funções, para que uma função possa chamar outra declarada mais
//! abaixo no arquivo, e classifica a pureza das auxiliares ([`purity`]). A
//! segunda ([`statements`], [`suspensions`] e [`expressions`]) verifica os
//! corpos e, no mesmo percurso, constrói a árvore tipada.
//!
//! O verificador não para no primeiro erro: relata todos, na ordem do fonte.
//! Um erro já relatado não gera outros em cascata (ver [`Reported`]).

mod escapes;
mod expressions;
mod names;
mod purity;
mod scopes;
mod signatures;
mod statements;
mod suspensions;

use std::fmt;

pub(crate) use names::is_workflow_prelude;

use crate::ast;
use crate::typed::{Helper, Step, StepBody, TypedProgram, Var, Workflow};

use scopes::Scope;
use signatures::{Function, Functions, Role};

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

/// Um Step escrito fora do Dormant, do qual só a assinatura é conhecida. A
/// assinatura ainda é a do fonte: é o verificador que a confere.
#[derive(Debug, Clone, PartialEq)]
pub struct ExternalStepDecl {
    pub name: String,
    pub is_async: bool,
    pub params: Vec<ast::Param>,
    pub return_type: ast::Type,
}

/// Verifica um programa. É a porta de entrada do módulo.
pub fn check_program(program: &ast::Program) -> Result<TypedProgram, Vec<SemanticError>> {
    check_program_with_external_steps(program, &[])
}

/// Verifica um programa cujos Workflows também podem chamar Steps externos.
/// Eles entram na árvore como [`StepBody::External`], depois dos locais.
pub fn check_program_with_external_steps(
    program: &ast::Program,
    external_steps: &[ExternalStepDecl],
) -> Result<TypedProgram, Vec<SemanticError>> {
    let mut errors = Vec::new();
    let functions = signatures::collect(program, external_steps, &mut errors);
    let mut typed = TypedProgram {
        workflows: Vec::new(),
        steps: Vec::new(),
        helpers: Vec::new(),
    };
    for function in &functions.all {
        // Se a função tem erro, ele já está em `errors`, e a árvore incompleta
        // é descartada no fim.
        let _ = check_function(function, &functions, &mut typed, &mut errors);
    }
    if errors.is_empty() {
        Ok(typed)
    } else {
        Err(errors)
    }
}

/// Verifica o corpo de uma função e a acrescenta à árvore tipada.
fn check_function<'a>(
    function: &'a Function<'a>,
    functions: &'a Functions<'a>,
    typed: &mut TypedProgram,
    errors: &'a mut Vec<SemanticError>,
) -> Checked<()> {
    let mut checker = Checker::new(function, functions, errors);
    let block = function.body.unwrap_or_default();
    match function.role {
        Role::Workflow => {
            let body = checker.function_body(block, Checker::workflow_stmts)?;
            typed.workflows.push(Workflow {
                signature: function.signature()?,
                vars: checker.vars,
                body,
            });
        }
        Role::Step => {
            let body = if function.body.is_some() {
                StepBody::Local {
                    body: checker.function_body(block, Checker::stmts)?,
                    vars: checker.vars,
                }
            } else {
                StepBody::External
            };
            typed.steps.push(Step {
                signature: function.signature()?,
                body,
            });
        }
        Role::Helper(purity) => {
            let body = checker.function_body(block, Checker::stmts)?;
            typed.helpers.push(Helper {
                signature: function.signature()?,
                purity,
                vars: checker.vars,
                body,
            });
        }
    }
    Ok(())
}

/// O estado da verificação do corpo de uma função.
struct Checker<'a> {
    function: &'a Function<'a>,
    functions: &'a Functions<'a>,
    /// As variáveis criadas até aqui; a posição é o `VarId`.
    vars: Vec<Var>,
    /// Os escopos abertos, do mais externo ao mais interno.
    scopes: Vec<Scope<'a>>,
    /// Quantos Pontos de suspensão já apareceram.
    suspensions: u32,
    errors: &'a mut Vec<SemanticError>,
}
