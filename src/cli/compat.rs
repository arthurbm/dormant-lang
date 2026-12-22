//! `dormant compat <antigo.metadata.json> <novo.metadata.json>`: diz se a
//! versão nova retoma os Checkpoints da antiga.

use std::process::ExitCode;

use dormant::codegen::Metadata;
use dormant::compat::{compare, read_metadata};

pub fn run(args: &[String]) -> ExitCode {
    let [old, new] = args else {
        return super::usage_error();
    };
    let (old, new) = match (load(old), load(new)) {
        (Ok(old), Ok(new)) => (old, new),
        _ => return super::usage_error(),
    };
    let report = compare(&old, &new);
    for finding in &report.warnings {
        eprintln!("aviso: {finding}");
    }
    for finding in &report.incompatibilities {
        eprintln!("incompatível: {finding}");
    }
    if !report.incompatibilities.is_empty() {
        eprintln!(
            "os Checkpoints parados nos lugares acima não retomam na versão nova; \
             os dos outros pontos, sim"
        );
        return ExitCode::from(super::PROGRAM_ERROR);
    }
    let points: usize = old.workflows.values().map(|w| w.stack_maps.len()).sum();
    println!(
        "compatível: os Checkpoints da versão antiga retomam na nova \
         (Workflows conferidos: {}; Pontos de suspensão: {points})",
        old.workflows.len()
    );
    ExitCode::SUCCESS
}

/// Lê um arquivo de metadados. Se não der, já imprime o motivo em `stderr`.
fn load(path: &str) -> Result<Metadata, ()> {
    let text = std::fs::read_to_string(path).map_err(|err| eprintln!("{path}: {err}"))?;
    read_metadata(&text)
        .map_err(|err| eprintln!("{path}: não é um metadata.json do Dormant: {err}"))
}
