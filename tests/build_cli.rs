//! `dormant build` pela CLI: os arquivos gravados, os canais e os códigos de
//! saída (issue #12).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const INVOICE: &str = "tests/fixtures/valid/invoice.ts";

fn dormant(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dormant"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("o binário dormant deveria rodar")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// Um diretório que ainda não existe, só deste teste.
fn out_dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("build_cli")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[track_caller]
fn assert_success(out: &Output) {
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(out));
    assert_eq!(stderr(out), "");
    assert!(out.stdout.is_empty());
}

#[test]
fn build_cria_o_diretorio_e_grava_os_metadados() {
    let dir = out_dir("metadados").join("aninhado");
    assert_success(&dormant(&["build", INVOICE, "-o", dir.to_str().unwrap()]));

    let json = fs::read_to_string(dir.join("invoice.metadata.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    let workflow = &json["workflows"]["cobrar"];
    let steps = serde_json::json!([
        "buscarValor",
        "emitirFatura",
        "consultarPagamento",
        "enviarLembrete"
    ]);
    assert_eq!(workflow["effectSet"]["conservative"], steps);
    assert_eq!(workflow["effectSet"]["refined"], steps);
    let vars: Vec<String> = workflow["stackMaps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| point["vars"].to_string())
        .collect();
    assert_eq!(
        vars,
        [
            r#"{"pedido":"int"}"#,
            "{}",
            r#"{"fatura":"string"}"#,
            r#"{"fatura":"string"}"#,
            r#"{"fatura":"string"}"#,
            r#"{"fatura":"string"}"#,
            "{}",
        ]
    );
    assert!(!dir.join("invoice.tac").exists(), "sem --emit-tac");
}

#[test]
fn emit_tac_grava_o_tac_e_vale_em_qualquer_posicao() {
    let dir = out_dir("tac");
    let dir_arg = dir.to_str().unwrap();
    for args in [
        ["build", INVOICE, "-o", dir_arg, "--emit-tac"],
        ["build", "--emit-tac", "-o", dir_arg, INVOICE],
    ] {
        let _ = fs::remove_dir_all(&dir);
        assert_success(&dormant(&args));
        let tac = fs::read_to_string(dir.join("invoice.tac")).unwrap();
        assert!(
            tac.starts_with("workflow cobrar(pedido: int): string\n"),
            "{tac}"
        );
        assert!(
            tac.contains("  suspend #3 pago = step consultarPagamento(fatura) goto L4\n"),
            "{tac}"
        );
        assert!(dir.join("invoice.metadata.json").exists());
    }
}

#[test]
fn erro_no_programa_sai_com_1_e_nao_grava_nada() {
    let dir = out_dir("erro");
    for (path, message) in [
        ("tests/fixtures/invalid/missing-semicolon.ts", ":2:12: "),
        (
            "tests/fixtures/semantic/invalid/await-in-if.ts",
            "`principal`",
        ),
    ] {
        let out = dormant(&["build", path, "-o", dir.to_str().unwrap()]);
        assert_eq!(out.status.code(), Some(1), "{path}");
        assert!(stderr(&out).contains(message), "stderr: {}", stderr(&out));
        assert!(!dir.exists(), "{path}");
    }
}

#[test]
fn erros_de_uso_do_build_saem_com_2_e_imprimem_o_uso() {
    let dir = out_dir("uso");
    let dir_arg = dir.to_str().unwrap();
    let cases: &[&[&str]] = &[
        &["build"],
        &["build", INVOICE],
        &["build", INVOICE, "-o"],
        &["build", "-o", dir_arg],
        &["build", INVOICE, INVOICE, "-o", dir_arg],
        &["build", INVOICE, "-o", dir_arg, "-o", dir_arg],
        &["build", INVOICE, "-o", dir_arg, "--desconhecida"],
        &["build", INVOICE, "-o", "--emit-tac"],
        &["build", "tests/fixtures/nao-existe.ts", "-o", dir_arg],
        // Um arquivo no lugar do diretório de saída.
        &["build", INVOICE, "-o", INVOICE],
    ];
    for args in cases {
        let out = dormant(args);
        assert_eq!(out.status.code(), Some(2), "args: {args:?}");
        let text = stderr(&out);
        for usage in [
            "uso: dormant parse <arquivo>",
            "     dormant build <arquivo.ts> -o <dir> [--emit-tac]",
        ] {
            assert!(
                text.lines().any(|line| line == usage),
                "args: {args:?}, stderr: {text}"
            );
        }
        assert!(!dir.exists(), "args: {args:?}");
    }
}
