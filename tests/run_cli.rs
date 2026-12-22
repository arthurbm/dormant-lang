//! `dormant run` pela CLI: validação dos argumentos, erros de execução,
//! canais e códigos de saída (issue #11).

mod common;

use std::fs;
use std::process::Command;

use common::durable::{Finished, Replay, Run, TempPath};

/// Um Workflow cujo corpo é `body`, com um parâmetro de cada tipo que os
/// testes de erro usam.
fn workflow(body: &str) -> TempPath {
    let source = format!(
        r#"
        function fundo(n: int): int {{ return 1 + fundo(n + 1); }}
        function soma(n: int): int {{ if (n === 0) {{ return 0; }} return n + soma(n - 1); }}
        function dividir(a: int, b: int): int {{ return idiv(a, b); }}
        async function imprimir(n: int): Promise<int> {{
          "use step";
          console.log("antes");
          return dividir(1, n);
        }}
        export async function testar(zero: int, xs: int[]): Promise<float> {{
          "use workflow";
          {body}
        }}
        "#
    );
    TempPath::with("program", source)
}

fn run_body(body: &str) -> Finished {
    let source = workflow(body);
    Run::new(&Replay::new(&source.0), "testar", "[0, [10, 20, 30]]").process(&[])
}

#[test]
fn operacoes_sem_resultado_definido_saem_com_1_e_dizem_a_funcao() {
    let cases = [
        ("return idiv(1, zero);", "testar", "divisão por zero"),
        ("return idiv(zero, -zero);", "testar", "divisão por zero"),
        ("return dividir(1, zero);", "dividir", "divisão por zero"),
        ("return 1 % zero;", "testar", "resto por zero"),
        ("return 1.5 % zero;", "testar", "resto por zero"),
        (
            "return xs[3];",
            "testar",
            "índice 3 fora dos limites de uma lista de tamanho 3",
        ),
        (
            "return xs[-1];",
            "testar",
            "índice -1 fora dos limites de uma lista de tamanho 3",
        ),
        (
            "return [[1], [2]][1][1];",
            "testar",
            "índice 1 fora dos limites de uma lista de tamanho 1",
        ),
    ];
    for (body, function, message) in cases {
        let out = run_body(body).expect_code(1);
        assert_eq!(out.stdout, "", "{body}");
        assert!(
            out.stderr.ends_with(&format!(
                "erro de execução: função `{function}`: {message}\n"
            )),
            "{body}: {}",
            out.stderr
        );
    }
}

#[test]
fn o_indice_menos_zero_e_o_primeiro() {
    let out = run_body("return xs[-zero];").expect_code(0);
    assert_eq!(out.stdout, "10\n");
}

#[test]
fn erro_dentro_de_um_step_mantem_a_saida_e_nao_registra_o_step() {
    let source = workflow("const r = await imprimir(zero); return r;");
    let executor = Replay::new(&source.0);
    let run = Run::new(&executor, "testar", "[0, []]");
    // Na segunda vez o Step roda de novo, porque ele não chegou a concluir.
    for _ in 0..2 {
        let out = run.process(&[]).expect_code(1);
        assert_eq!(out.stdout, "antes\n");
        assert!(
            out.stderr.contains("função `dividir`: divisão por zero"),
            "{}",
            out.stderr
        );
        assert_eq!(
            fs::read_to_string(&run.state.0).unwrap(),
            "{\"kind\":\"header\",\"workflow\":\"testar\",\"args\":[0,[]]}\n"
        );
    }
}

#[test]
fn recursao_sem_fim_e_erro_de_execucao() {
    let out = run_body("return fundo(0);").expect_code(1);
    assert!(
        out.stderr
            .contains("função `fundo`: chamadas aninhadas demais"),
        "{}",
        out.stderr
    );
}

#[test]
fn recursao_de_dez_mil_niveis_termina() {
    let out = run_body("return soma(10000);").expect_code(0);
    assert_eq!(out.stdout, "50005000\n");
}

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
