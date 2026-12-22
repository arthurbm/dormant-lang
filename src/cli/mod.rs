//! Os subcomandos da CLI e o que eles têm em comum: os códigos de saída, a
//! mensagem de uso e a leitura do arquivo-fonte.
//!
//! Lê os argumentos com a biblioteca padrão. Um parser de argumentos (como o
//! `clap`) trocaria a linha `uso: …` pelo formato dele, e essa linha faz parte
//! do contrato da CLI.

pub mod build;
pub mod check;
pub mod compat;
pub mod parse;
pub mod run;

use std::process::ExitCode;

use dormant::ast::Program;
use dormant::checker::check_program_with_external_steps;
use dormant::{ParseError, SemanticError, TypedProgram};

/// Uma linha por subcomando. A primeira é literal: os testes da Entrega 2
/// dependem dela.
const USAGE: &str = "\
uso: dormant parse <arquivo>
     dormant check [--islands] <arquivo.ts>
     dormant run <arquivo.ts> --fn <nome> --log <arquivo.jsonl> [--args '<json>']
                 [--time-scale <fator>] [--crash-after <n> | --crash-before <n>]
     dormant build <arquivo.ts> -o <dir> [--emit-tac]
     dormant build --islands <arquivo.ts> -o <dir> [--emit-tac]
     dormant compat <antigo.metadata.json> <novo.metadata.json>";

/// Código de saída para erro no programa: de sintaxe ou de semântica.
pub const PROGRAM_ERROR: u8 = 1;
/// Código de saída para uso errado da CLI ou arquivo ilegível.
pub const USAGE_ERROR: u8 = 2;
/// Código de saída para a queda simulada de `--crash-after` e `--crash-before`.
pub const SIMULATED_CRASH: u8 = 3;

/// Imprime o uso em `stderr` e devolve o código de uso errado.
pub fn usage_error() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(USAGE_ERROR)
}

/// Lê e analisa um arquivo-fonte. Se não der, já imprime o motivo em `stderr`
/// e devolve o código com que o subcomando deve sair.
pub fn load_program(path: &str) -> Result<Program, ExitCode> {
    let source = read_source(path)?;
    dormant::parse_program(&source).map_err(|err| syntax_error(path, &err))
}

/// Lê, analisa e verifica um arquivo-fonte, com o mesmo contrato de
/// [`load_program`].
pub fn load_typed_program(path: &str) -> Result<TypedProgram, ExitCode> {
    let program = load_program(path)?;
    dormant::check_program(&program).map_err(|errors| semantic_errors(path, &errors))
}

/// O mesmo que [`load_typed_program`], para um arquivo que mistura Dormant e
/// TypeScript (`--islands`).
pub fn load_typed_islands(path: &str) -> Result<TypedProgram, ExitCode> {
    let source = read_source(path)?;
    let module = dormant::parse_islands(&source).map_err(|err| syntax_error(path, &err))?;
    let program = Program {
        functions: module.workflows,
    };
    check_program_with_external_steps(&program, &module.steps).map_err(|errors| {
        let code = semantic_errors(path, &errors);
        // Uma função comum do arquivo aparece acima como "não declarada".
        eprintln!(
            "no modo `--islands`, um Workflow só enxerga os Steps, `sleep` e o resto do prelúdio"
        );
        code
    })
}

fn read_source(path: &str) -> Result<String, ExitCode> {
    std::fs::read_to_string(path).map_err(|err| {
        eprintln!("{path}: {err}");
        usage_error()
    })
}

fn syntax_error(path: &str, err: &ParseError) -> ExitCode {
    eprintln!("{path}:{err}");
    ExitCode::from(PROGRAM_ERROR)
}

fn semantic_errors(path: &str, errors: &[SemanticError]) -> ExitCode {
    for error in errors {
        eprintln!("{path}: {error}");
    }
    ExitCode::from(PROGRAM_ERROR)
}
