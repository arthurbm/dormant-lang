//! `dormant run` pela CLI: validação dos argumentos, canais e códigos de saída
//! (issue #11). Os erros de execução estão em `tests/runtime_errors.rs`.

mod common;

use std::fs;
use std::process::Command;

use common::durable::{Finished, TempPath};

fn dormant(args: &[&str]) -> Finished {
    Finished::of(
        Command::new(env!("CARGO_BIN_EXE_dormant"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args(args),
    )
}

const INVOICE: &str = "tests/fixtures/valid/invoice.ts";

/// O comando precisa ser recusado com 2, a mensagem e a linha literal de uso,
/// sem executar nada nem criar o log.
#[track_caller]
fn assert_usage_error(args: &[&str], message: &str) {
    let log = TempPath::new("log");
    let log_path = log.0.to_str().unwrap();
    let args: Vec<&str> = args
        .iter()
        .map(|arg| if *arg == "LOG" { log_path } else { arg })
        .collect();
    let out = dormant(&args).expect_code(2);
    assert_eq!(out.stdout, "", "{args:?}");
    assert!(out.stderr.contains(message), "{args:?}: {}", out.stderr);
    assert!(
        out.stderr
            .lines()
            .any(|line| line == "uso: dormant parse <arquivo>"),
        "{args:?}: {}",
        out.stderr
    );
    assert!(!log.0.exists(), "{args:?}");
}

#[test]
fn erros_de_uso_saem_com_2_e_dizem_o_motivo() {
    let ok = [
        "run", INVOICE, "--fn", "cobrar", "--args", "[42]", "--log", "LOG",
    ];
    let with = |extra: &[&'static str]| [&ok[..], extra].concat();
    let n_error = "precisa ser um inteiro maior ou igual a 1";
    let scale_error = "`--time-scale` precisa ser um número maior que 0";
    let cases: &[(Vec<&str>, &str)] = &[
        (vec!["run"], "falta o arquivo"),
        (
            vec!["run", "--fn", "cobrar", "--log", "LOG"],
            "falta o arquivo",
        ),
        (vec!["run", INVOICE, "--log", "LOG"], "falta `--fn`"),
        (vec!["run", INVOICE, "--fn", "cobrar"], "falta `--log`"),
        (
            vec!["run", INVOICE, "--log", "LOG", "--fn"],
            "falta o valor de `--fn`",
        ),
        (
            vec!["run", INVOICE, "--fn", "--log", "LOG"],
            "falta o valor de `--fn`",
        ),
        (with(&["outro.ts"]), "argumento inesperado: `outro.ts`"),
        (with(&["--verbose"]), "opção desconhecida: `--verbose`"),
        (with(&["--fn", "cobrar"]), "`--fn` repetida"),
        (with(&["--time-scale", "0"]), scale_error),
        (with(&["--time-scale", "-1"]), scale_error),
        (with(&["--time-scale", "NaN"]), scale_error),
        (with(&["--time-scale", "inf"]), scale_error),
        (with(&["--time-scale", "rápido"]), scale_error),
        (with(&["--crash-after", "0"]), n_error),
        (with(&["--crash-after", "1.5"]), n_error),
        (with(&["--crash-before", "-1"]), n_error),
        (with(&["--crash-before", "+1"]), n_error),
        (
            with(&["--crash-after", "1", "--crash-before", "1"]),
            "`--crash-after` e `--crash-before` não podem ser usadas juntas",
        ),
        (
            vec![
                "run",
                "tests/fixtures/nao-existe.ts",
                "--fn",
                "f",
                "--log",
                "LOG",
            ],
            "nao-existe.ts",
        ),
        (
            vec!["run", INVOICE, "--fn", "cobra", "--log", "LOG"],
            "não há um Workflow `cobra`",
        ),
        (
            vec!["run", INVOICE, "--fn", "buscarValor", "--log", "LOG"],
            "não há um Workflow `buscarValor`",
        ),
    ];
    for (args, message) in cases {
        assert_usage_error(args, message);
    }
}

#[test]
fn args_invalido_sai_com_2() {
    let cases = [
        (Some("{"), "`--args` não é um array JSON"),
        (Some("42"), "`--args` não é um array JSON"),
        (Some(r#"{"0": 42}"#), "`--args` não é um array JSON"),
        // Sem `--args`, a lista é vazia.
        (None, "`cobrar` espera 1 argumento(s), e `--args` tem 0"),
        (
            Some("[1, 2]"),
            "`cobrar` espera 1 argumento(s), e `--args` tem 2",
        ),
        (
            Some(r#"["42"]"#),
            "argumento 1 (`pedido`): esperava int, veio uma string",
        ),
        (
            Some("[1.5]"),
            "argumento 1 (`pedido`): esperava int, veio um número fracionário",
        ),
    ];
    for (json, message) in cases {
        let mut args = vec!["run", INVOICE, "--fn", "cobrar", "--log", "LOG"];
        args.extend(json.iter().flat_map(|json| ["--args", json]));
        assert_usage_error(&args, message);
    }
}

#[test]
fn islands_e_reconhecido_so_para_ser_recusado() {
    let message = "`dormant run` não aceita `--islands`";
    assert_usage_error(&["run", "--islands", INVOICE], message);
    assert_usage_error(
        &[
            "run",
            INVOICE,
            "--fn",
            "cobrar",
            "--log",
            "LOG",
            "--islands",
        ],
        message,
    );
}

#[test]
fn programa_recusado_pelo_verificador_sai_com_1_sem_executar() {
    let log = TempPath::new("log");
    let out = dormant(&[
        "run",
        "tests/fixtures/valid/all-constructs.ts",
        "--fn",
        "principal",
        "--log",
        log.0.to_str().unwrap(),
    ])
    .expect_code(1);
    assert_eq!(out.stdout, "");
    assert!(out.stderr.contains("`console.log`"), "{}", out.stderr);
    assert!(!log.0.exists());
}

#[test]
fn log_que_nao_abre_sai_com_2() {
    let out = dormant(&[
        "run", INVOICE, "--fn", "cobrar", "--args", "[42]", "--log", "tests",
    ])
    .expect_code(2);
    assert_eq!(out.stdout, "");
    assert!(
        out.stderr.contains("não consegui abrir o log"),
        "{}",
        out.stderr
    );
}

#[test]
fn opcoes_em_qualquer_ordem_e_args_padrao() {
    let source = TempPath::with(
        "program",
        r#"export async function nada(): Promise<int> { "use workflow"; return 7; }"#,
    );
    let log = TempPath::new("log");
    let (source, log_path) = (source.0.to_str().unwrap(), log.0.to_str().unwrap());
    let out = dormant(&["run", "--log", log_path, "--fn", "nada", source]).expect_code(0);
    assert_eq!(out.stdout, "7\n");
    assert_eq!(
        fs::read_to_string(&log.0).unwrap(),
        "{\"kind\":\"header\",\"workflow\":\"nada\",\"args\":[]}\n"
    );
}
