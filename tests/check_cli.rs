//! `dormant check` pela CLI: canais, códigos de saída e o Effect set
//! conservador (issue #9).

mod common;

use common::cli::dormant;

#[test]
fn check_de_programa_sem_workflow_sai_com_0_e_nao_imprime_nada() {
    let out = dormant(&["check", "tests/fixtures/valid/minimal.ts"]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr, "");
}

#[test]
fn check_com_erro_de_sintaxe_sai_com_1_e_aponta_a_posicao() {
    let path = "tests/fixtures/invalid/missing-semicolon.ts";
    let out = dormant(&["check", path]);
    assert_eq!(out.code, Some(1));
    let text = out.stderr;
    assert!(
        text.starts_with(&format!("{path}:2:12: ")),
        "stderr: {text}"
    );
    assert_eq!(out.stdout, "");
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
        assert_eq!(out.code, Some(2), "args: {args:?}");
        assert!(
            out.stderr
                .lines()
                .any(|line| line == "uso: dormant parse <arquivo>"),
            "args: {args:?}, stderr: {}",
            out.stderr
        );
        assert_eq!(out.stdout, "", "args: {args:?}");
    }
}

#[test]
fn check_da_fatura_imprime_o_effect_set() {
    let out = dormant(&["check", "tests/fixtures/valid/invoice.ts"]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    assert_eq!(
        out.stdout,
        "cobrar: buscarValor, emitirFatura, consultarPagamento, enviarLembrete\n"
    );
    assert_eq!(out.stderr, "");
}

#[test]
fn check_imprime_uma_linha_por_workflow_e_nenhum_quando_nao_ha_steps() {
    let out = dormant(&["check", "tests/fixtures/semantic/valid/purity.ts"]);
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    assert_eq!(out.stdout, "calcular: publicar\nesperar: (nenhum)\n");
}

#[test]
fn all_constructs_e_recusado_porque_o_workflow_imprime() {
    let path = "tests/fixtures/valid/all-constructs.ts";
    let out = dormant(&["check", path]);
    assert_eq!(out.code, Some(1));
    assert_eq!(out.stdout, "");
    let text = out.stderr;
    assert_eq!(text.lines().count(), 1, "stderr: {text}");
    assert!(text.starts_with(&format!("{path}: ")), "stderr: {text}");
    assert!(text.contains("`principal`"), "stderr: {text}");
    assert!(text.contains("`console.log`"), "stderr: {text}");
}
