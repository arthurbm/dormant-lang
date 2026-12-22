//! O log de Replay de `dormant run`: o que ele grava, como uma execução é
//! retomada a partir dele e o que conta como divergência (issue #11).

mod common;

use std::fs;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use common::durable::{Replay, Run, TempPath};
use serde_json::{Value as Json, json};

const INVOICE: &str = "tests/fixtures/valid/invoice.ts";

fn log_text(run: &Run) -> String {
    fs::read_to_string(&run.state.0).unwrap()
}

/// As linhas do log, cada uma lida como JSON.
fn events(run: &Run) -> Vec<Json> {
    let text = log_text(run);
    assert!(text.ends_with('\n'), "a última linha está inteira: {text}");
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Agora, em milissegundos desde 1970.
fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as f64
}

#[test]
fn o_log_da_fatura_tem_o_cabecalho_e_um_evento_por_ponto_de_suspensao() {
    let executor = Replay::new(INVOICE);
    let run = Run::new(&executor, "cobrar", "[42]");
    let before = now_ms();
    run.process(&[]).expect_code(0);
    let after = now_ms();

    let mut events = events(&run);
    for index in [3, 6] {
        let wake_at = events[index]["wakeAt"].take().as_f64().unwrap();
        assert!((before..=after + 1.0).contains(&wake_at), "{wake_at}");
    }
    let void = json!({ "$dormant": "void" });
    let step = |index: u32, name: &str, args: Json, result: Json| {
        json!({ "kind": "step", "index": index, "suspensionId": index,
                "name": name, "args": args, "result": result })
    };
    let sleep = |index: u32, duration: u64| {
        json!({ "kind": "sleep", "index": index, "suspensionId": index,
                "durationMs": duration, "wakeAt": null })
    };
    let bill = "fatura-42-4700";
    assert_eq!(
        events,
        [
            json!({ "kind": "header", "workflow": "cobrar", "args": [42] }),
            step(0, "buscarValor", json!([42]), json!(4200)),
            step(1, "emitirFatura", json!([42, 4700]), json!(bill)),
            sleep(2, 259_200_000),
            step(3, "consultarPagamento", json!([bill]), json!(false)),
            step(4, "enviarLembrete", json!([bill]), void),
            sleep(5, 172_800_000),
            step(6, "consultarPagamento", json!([bill]), json!(false)),
        ]
    );
}

#[test]
fn as_chaves_de_cada_linha_seguem_a_ordem_documentada() {
    let executor = Replay::new(INVOICE);
    let run = Run::new(&executor, "cobrar", "[42]");
    run.process(&[]).expect_code(0);
    let text = log_text(&run);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[..2],
        [
            r#"{"kind":"header","workflow":"cobrar","args":[42]}"#,
            r#"{"kind":"step","index":0,"suspensionId":0,"name":"buscarValor","args":[42],"result":4200}"#,
        ]
    );
    assert!(
        lines[3].starts_with(
            r#"{"kind":"sleep","index":2,"suspensionId":2,"durationMs":259200000,"wakeAt":"#
        ),
        "{}",
        lines[3]
    );
}

#[test]
fn time_scale_divide_a_espera_gravada_no_log() {
    let source = TempPath::with(
        "program",
        r#"export async function esperar(ms: int): Promise<void> { "use workflow"; await sleep(ms); }"#,
    );
    let executor = Replay::new(&source.0);
    let run = Run::new(&executor, "esperar", "[60000]");
    let (before, start) = (now_ms(), Instant::now());
    let out = common::durable::Finished::of(&mut run.command(&["--time-scale", "200"]));
    let elapsed = start.elapsed();
    let after = now_ms();
    assert_eq!(out.expect_code(0).stdout, "{\"$dormant\":\"void\"}\n");

    let event = &events(&run)[1];
    assert_eq!(event["durationMs"], 60000);
    let wake_at = event["wakeAt"].as_f64().unwrap();
    assert!((before + 300.0..=after).contains(&wake_at), "{wake_at}");
    assert!(elapsed >= Duration::from_millis(299), "{elapsed:?}");
}
