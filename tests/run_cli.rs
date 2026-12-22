//! `dormant run` pela CLI: validação dos argumentos, erros de execução,
//! canais e códigos de saída (issue #11).

mod common;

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
fn erro_dentro_de_um_step_mantem_o_que_ele_ja_imprimiu() {
    let out = run_body("const r = await imprimir(zero); return r;").expect_code(1);
    assert_eq!(out.stdout, "antes\n");
    assert!(
        out.stderr.contains("função `dividir`: divisão por zero"),
        "{}",
        out.stderr
    );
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
