//! Os programas de `tests/fixtures/semantic/`, que o verificador e as fases
//! seguintes do compilador compartilham:
//!
//! - `valid/`: aceitos pelo verificador e pelo `tsc`;
//! - `invalid/`: aceitos pelo parser e recusados pelo verificador;
//! - `evolution/<caso>/{before,after}.ts`: duas versões de um mesmo Workflow.

mod semantic_support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use dormant::typed::{TypedProgram, WorkflowStmt};
use semantic_support::{accepts, rejects};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &str) -> String {
    let path = root().join("tests/fixtures").join(path);
    fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

/// Os `.ts` de um diretório de `tests/fixtures/semantic/`.
fn sources(dir: &str) -> Vec<PathBuf> {
    let dir = root().join("tests/fixtures/semantic").join(dir);
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "ts"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "{} está vazio", dir.display());
    files
}

const EVOLUTION: [&str; 3] = [
    "recompute-total",
    "total-after-sleep",
    "constant-across-sleep",
];

#[test]
fn programas_validos_sao_aceitos() {
    for path in sources("valid") {
        accepts(&fs::read_to_string(path).unwrap());
    }
}

#[test]
fn programas_invalidos_sao_recusados_na_funcao_e_no_simbolo_certos() {
    let expected = [
        ("async-helper", "buscar", "buscar"),
        ("await-in-if", "principal", "await"),
        ("impure-helper-in-workflow", "principal", "avisar"),
        ("list-invariance", "usar", "primeira"),
        ("lone-surrogate", "emoji", "\\uD83D"),
        ("missing-return", "sinal", "return"),
        ("parameter-redeclared", "cobrar", "valor"),
        ("promise-value", "principal", "Promise"),
        ("reserved-name", "rotular", "class"),
        ("step-calls-step", "buscarDuasVezes", "buscar"),
        ("step-without-await", "principal", "buscar"),
        ("type-mismatch", "semNome", "-"),
        ("untyped-empty-list", "vazia", "itens"),
        ("use-before-declaration", "cobrar", "total"),
        ("workflow-calls-workflow", "pai", "filho"),
    ];
    let files = sources("invalid");
    let names: Vec<_> = files
        .iter()
        .map(|path| path.file_stem().unwrap().to_str().unwrap())
        .collect();
    assert_eq!(names, expected.map(|(name, _, _)| name));
    for (path, (_, function, symbol)) in files.iter().zip(expected) {
        rejects(&fs::read_to_string(path).unwrap(), function, symbol);
    }
}

/// Cada Ponto de suspensão de `cobrar`: o identificador e o Step que ele
/// espera, ou `None` num `sleep`.
fn suspensions(program: &TypedProgram) -> Vec<(u32, Option<String>)> {
    let body = &program.workflow("cobrar").unwrap().body;
    body.iter()
        .filter_map(|stmt| match stmt {
            WorkflowStmt::StepCall {
                suspension_id,
                step,
                ..
            } => Some((suspension_id.0, Some(step.clone()))),
            WorkflowStmt::Sleep { suspension_id, .. } => Some((suspension_id.0, None)),
            WorkflowStmt::Stmt(_) => None,
        })
        .collect()
}

#[test]
fn as_versoes_de_cada_par_tem_os_mesmos_pontos_de_suspensao_e_steps() {
    for case in EVOLUTION {
        let version = |name| accepts(&read(&format!("semantic/evolution/{case}/{name}.ts")));
        let (before, after) = (version("before"), version("after"));
        assert_eq!(suspensions(&before), suspensions(&after), "{case}");
        assert_eq!(before.steps, after.steps, "{case}");
        assert_ne!(before.workflows, after.workflows, "{case}");
    }
}

#[test]
fn recompute_total_e_a_fatura_com_outra_taxa() {
    let before = read("semantic/evolution/recompute-total/before.ts");
    let after = read("semantic/evolution/recompute-total/after.ts");
    assert_eq!(before, read("valid/invoice.ts"));
    assert_eq!(after, before.replace("valor + 500", "valor + 700"));
}

#[test]
#[ignore = "depende de Node e de rede; rode com --ignored"]
fn programas_aceitos_pelo_verificador_passam_no_tsc() {
    let mut files = sources("valid");
    for case in EVOLUTION {
        files.extend(sources(&format!("evolution/{case}")));
    }
    // As mesmas opções de `tests/tsc.rs`.
    let output = Command::new("npx")
        .args(["-y", "-p", "typescript", "tsc", "--noEmit", "--strict"])
        .args(["--target", "es2017", "--lib", "es2017"])
        .args(["--moduleDetection", "force"])
        .arg(root().join("tests/fixtures/prelude.d.ts"))
        .args(&files)
        .current_dir(root())
        .output()
        .expect("não consegui rodar o npx; o Node está instalado?");
    assert!(
        output.status.success(),
        "o tsc recusou:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
