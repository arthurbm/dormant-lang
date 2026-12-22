//! As operações sem resultado definido param o programa do mesmo jeito no
//! interpretador e no JavaScript compilado. Elas ficam fora do oráculo, porque
//! o JavaScript devolveria `NaN` ou `undefined` (issues #11 e #13).

mod common;

use std::fs;

use common::durable::{Finished, Run, TempPath};
use common::snapshot::executors;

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

/// Roda o Workflow nos dois executores, e devolve o que cada um respondeu.
#[track_caller]
fn run_body(body: &str) -> [(&'static str, Finished); 2] {
    let source = workflow(body);
    executors(&source.0).map(|(strategy, executor)| {
        let run = Run::new(&*executor, "testar", "[0, [10, 20, 30]]");
        (strategy, run.process(&[]))
    })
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
        for (strategy, out) in run_body(body) {
            let out = out.expect_code(1);
            assert_eq!(out.stdout, "", "{strategy}: {body}");
            assert!(
                out.stderr.ends_with(&format!(
                    "erro de execução: função `{function}`: {message}\n"
                )),
                "{strategy}: {body}: {}",
                out.stderr
            );
        }
    }
}

#[test]
fn o_indice_menos_zero_e_o_primeiro() {
    for (strategy, out) in run_body("return xs[-zero];") {
        assert_eq!(out.expect_code(0).stdout, "10\n", "{strategy}");
    }
}

#[test]
fn erro_dentro_de_um_step_mantem_a_saida_e_nao_registra_o_step() {
    let source = workflow("const r = await imprimir(zero); return r;");
    for (strategy, executor) in executors(&source.0) {
        let run = Run::new(&*executor, "testar", "[0, []]");
        // Na segunda vez o Step roda de novo, porque ele não chegou a concluir.
        let states = [(); 2].map(|()| {
            let out = run.process(&[]).expect_code(1);
            assert_eq!(out.stdout, "antes\n", "{strategy}");
            assert!(
                out.stderr.contains("função `dividir`: divisão por zero"),
                "{strategy}: {}",
                out.stderr
            );
            fs::read_to_string(&run.state.0).unwrap()
        });
        assert_eq!(states[0], states[1], "{strategy}");
        assert!(!states[0].contains("\"result\""), "{}", states[0]);
    }
}

#[test]
fn recursao_sem_fim_e_erro_de_execucao() {
    for (strategy, out) in run_body("return fundo(0);") {
        let out = out.expect_code(1);
        assert!(
            out.stderr
                .contains("erro de execução: função `fundo`: chamadas aninhadas demais\n"),
            "{strategy}: {}",
            out.stderr
        );
    }
}

/// O interpretador tem pilha própria. O compilado usa a do Node, que não chega
/// a dez mil níveis nem com o programa rodado como TypeScript comum.
#[test]
fn recursao_funda_mas_finita_termina() {
    for (strategy, out) in run_body("return soma(5000);") {
        assert_eq!(out.expect_code(0).stdout, "12502500\n", "{strategy}");
    }
    let [(_, replay), _] = run_body("return soma(10000);");
    assert_eq!(replay.expect_code(0).stdout, "50005000\n");
}
