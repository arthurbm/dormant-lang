//! Os subcomandos da CLI e o que eles têm em comum: os códigos de saída, a
//! mensagem de uso e a leitura do arquivo-fonte.
//!
//! Lê os argumentos com a biblioteca padrão. Um parser de argumentos (como o
//! `clap`) trocaria a linha `uso: …` pelo formato dele, e essa linha faz parte
//! do contrato da CLI.

pub mod check;
pub mod parse;
pub mod run;

use std::process::ExitCode;

use dormant::TypedProgram;
use dormant::ast::Program;

/// Uma linha por subcomando. A primeira é literal: os testes da Entrega 2
/// dependem dela.
const USAGE: &str = "\
uso: dormant parse <arquivo>
     dormant check <arquivo.ts>
     dormant run <arquivo.ts> --fn <nome> --log <arquivo.jsonl> [--args '<json>']
                 [--time-scale <fator>] [--crash-after <n> | --crash-before <n>]";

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
    let source = std::fs::read_to_string(path).map_err(|err| {
        eprintln!("{path}: {err}");
        usage_error()
    })?;
    dormant::parse_program(&source).map_err(|err| {
        eprintln!("{path}:{err}");
        ExitCode::from(PROGRAM_ERROR)
    })
}

/// Como [`load_program`], e também verifica o programa.
pub fn load_checked_program(path: &str) -> Result<TypedProgram, ExitCode> {
    dormant::check_program(&load_program(path)?).map_err(|errors| {
        for error in &errors {
            eprintln!("{path}: {error}");
        }
        ExitCode::from(PROGRAM_ERROR)
    })
}
