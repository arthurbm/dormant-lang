//! O prelúdio executável (`runtime/prelude.js`), que instala os nomes do
//! prelúdio no escopo global de um programa rodado como TypeScript comum.

mod common;

use std::process::Output;

use common::node::{assert_success, node};

/// Roda `script` com o prelúdio carregado antes.
fn with_prelude(script: &str, time_scale: Option<&str>) -> Output {
    let mut command = node();
    command
        .args(["--import", "./runtime/prelude.js"])
        .args(["--input-type=module", "--eval", script])
        .env_remove("DORMANT_TIME_SCALE");
    if let Some(scale) = time_scale {
        command.env("DORMANT_TIME_SCALE", scale);
    }
    command.output().expect("não consegui rodar o node")
}

fn stdout(script: &str, time_scale: Option<&str>) -> String {
    let output = with_prelude(script, time_scale);
    assert_success(&output);
    String::from_utf8(output.stdout).unwrap()
}

/// Quantos milissegundos `sleep(ms)` leva, medidos dentro do Node.
fn slept(ms: &str, time_scale: Option<&str>) -> u64 {
    let script = format!("const t = Date.now(); await sleep({ms}); console.log(Date.now() - t);");
    stdout(&script, time_scale).trim().parse().unwrap()
}

#[test]
fn instala_as_unidades_de_tempo_em_milissegundos() {
    assert_eq!(
        stdout("console.log(SEGUNDO, MINUTO, HORA, DIA);", None),
        "1000 60000 3600000 86400000\n"
    );
}

#[test]
fn instala_idiv_e_o_console_log_do_dormant() {
    assert_eq!(
        stdout(
            r#"console.log("100%s", idiv(-7, 2), [1, -0, ["a"]], undefined); console.log();"#,
            None
        ),
        "100%s -3 [1, 0, [\"a\"]] undefined\n\n"
    );
}

#[test]
fn idiv_por_zero_derruba_o_programa() {
    let output = with_prelude("idiv(1, 0);", None);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("divisão por zero"));
}

#[test]
fn sleep_espera_a_duracao_pedida_sem_escala() {
    let elapsed = slept("60", None);
    assert!((60..5_000).contains(&elapsed), "esperou {elapsed} ms");
}

#[test]
fn sleep_divide_a_duracao_pela_escala_de_tempo() {
    // Três dias em 60 ms.
    let elapsed = slept("3 * DIA", Some("4320000"));
    assert!((60..5_000).contains(&elapsed), "esperou {elapsed} ms");
}

/// Acima de `2^31 - 1` ms o `setTimeout` dispara na hora em vez de esperar.
#[test]
fn sleep_longo_nao_termina_na_hora() {
    let script = r#"
        const winner = await Promise.race([
            sleep(30 * DIA).then(() => "sleep"),
            new Promise((resolve) => setTimeout(resolve, 100, "relógio")),
        ]);
        console.log(winner);
        process.exit(0);
    "#;
    assert_eq!(stdout(script, None), "relógio\n");
}

#[test]
fn escala_de_tempo_invalida_e_recusada() {
    for scale in ["0", "-1", "abc", "Infinity"] {
        let output = with_prelude("", Some(scale));
        assert_eq!(output.status.code(), Some(1), "escala {scale}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("DORMANT_TIME_SCALE"));
    }
}
