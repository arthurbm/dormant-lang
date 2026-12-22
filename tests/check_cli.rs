//! `dormant check` pela CLI: canais, códigos de saída e o Effect set
//! conservador (issue #9).

use std::process::{Command, Output};

fn dormant(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dormant"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("o binário dormant deveria rodar")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn check_de_programa_sem_workflow_sai_com_0_e_nao_imprime_nada() {
    let out = dormant(&["check", "tests/fixtures/valid/minimal.ts"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "");
    assert_eq!(stderr(&out), "");
}

#[test]
fn check_com_erro_de_sintaxe_sai_com_1_e_aponta_a_posicao() {
    let path = "tests/fixtures/invalid/missing-semicolon.ts";
    let out = dormant(&["check", path]);
    assert_eq!(out.status.code(), Some(1));
    let text = stderr(&out);
    assert!(
        text.starts_with(&format!("{path}:2:12: ")),
        "stderr: {text}"
    );
    assert_eq!(stdout(&out), "");
}

#[test]
fn erros_de_uso_saem_com_2_e_imprimem_a_linha_literal_do_parse() {
    let valid = "tests/fixtures/valid/minimal.ts";
    let cases: &[&[&str]] = &[
        &[],
        &["parse"],
        &["parse", valid, "sobra"],
        &["check"],
        &["check", valid, "sobra"],
        &["check", "tests/fixtures/nao-existe.ts"],
        &["build", valid],
        &["desconhecido"],
    ];
    for args in cases {
        let out = dormant(args);
        assert_eq!(out.status.code(), Some(2), "args: {args:?}");
        assert!(
            stderr(&out)
                .lines()
                .any(|line| line == "uso: dormant parse <arquivo>"),
            "args: {args:?}, stderr: {}",
            stderr(&out)
        );
        assert_eq!(stdout(&out), "", "args: {args:?}");
    }
}

#[test]
fn check_da_fatura_imprime_o_effect_set() {
    let out = dormant(&["check", "tests/fixtures/valid/invoice.ts"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "cobrar: buscarValor, emitirFatura, consultarPagamento, enviarLembrete\n"
    );
    assert_eq!(stderr(&out), "");
}

#[test]
fn check_imprime_uma_linha_por_workflow_e_nenhum_quando_nao_ha_steps() {
    let out = dormant(&["check", "tests/fixtures/semantic/valid/purity.ts"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "calcular: publicar\nesperar: (nenhum)\n");
}

#[test]
fn all_constructs_e_recusado_porque_o_workflow_imprime() {
    let path = "tests/fixtures/valid/all-constructs.ts";
    let out = dormant(&["check", path]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stdout(&out), "");
    let text = stderr(&out);
    assert_eq!(text.lines().count(), 1, "stderr: {text}");
    assert!(text.starts_with(&format!("{path}: ")), "stderr: {text}");
    assert!(text.contains("`principal`"), "stderr: {text}");
    assert!(text.contains("`console.log`"), "stderr: {text}");
}
