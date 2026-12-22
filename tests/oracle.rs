//! O harness de oráculo: programas Dormant rodados como TypeScript comum no
//! Node. Os esperados foram calculados à mão, a partir do fonte.

mod common;

use common::oracle::{run_oracle, run_oracle_source};

const INVOICE: &str = "tests/fixtures/valid/invoice.ts";
const ALL_CONSTRUCTS: &str = "tests/fixtures/valid/all-constructs.ts";

#[test]
fn invoice_roda_como_typescript_comum() {
    let run = run_oracle(INVOICE, "cobrar", "[42]");
    assert_eq!(
        run.stdout,
        "Lembrete: a fatura fatura-42-4700 ainda não foi paga.\n\"em atraso\"\n"
    );
    assert_eq!(
        run.console(),
        "Lembrete: a fatura fatura-42-4700 ainda não foi paga.\n"
    );
    assert_eq!(run.result(), "\"em atraso\"");
}

#[test]
fn todas_as_construcoes_da_v1_rodam() {
    let run = run_oracle(ALL_CONSTRUCTS, "principal", "[]");
    assert_eq!(run.console(), "listando 3\nlistando 6\ninativo\n");
    assert_eq!(run.result(), r#"{"$dormant":"void"}"#);
}

#[test]
fn aceita_auxiliar_sem_export_e_argumentos_de_lista() {
    let run = run_oracle(ALL_CONSTRUCTS, "soma", "[[10, 20, 30], 2]");
    assert_eq!(run.stdout, "30\n");
}

#[test]
fn argumentos_e_retorno_passam_pelo_codec() {
    let run = run_oracle(ALL_CONSTRUCTS, "media", r#"[{ "$dormant": "NaN" }, 1]"#);
    assert_eq!(run.result(), r#"{"$dormant":"NaN"}"#);
}

#[test]
fn console_vazio_quando_so_ha_retorno() {
    let run = run_oracle_source(
        r#"function metade(n: int): string { return "é " + idiv(n, 2); } // sem quebra no fim"#,
        "metade",
        "[7]",
    );
    assert_eq!(run.console(), "");
    assert_eq!(run.result(), "\"é 3\"");
}

#[test]
#[should_panic(expected = "argumento 1: esperava int, veio uma string")]
fn argumento_de_outro_tipo_falha_com_o_motivo() {
    run_oracle(INVOICE, "cobrar", r#"["42"]"#);
}

#[test]
#[should_panic(expected = "a função `nada` não existe")]
fn funcao_inexistente_falha_com_o_motivo() {
    run_oracle(INVOICE, "nada", "[]");
}
