//! O log de Replay de `dormant run`: o que ele grava, como uma execução é
//! retomada a partir dele e o que conta como divergência (issue #11).

mod common;

use std::fs;
use std::time::{Duration, Instant};

use common::durable::{CRASHED, Finished, Replay, Run, TempPath, crash_at_every_point, now_ms};
use common::snapshot::executors;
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
    let out = Finished::of(&mut run.command(&["--time-scale", "200"]));
    let elapsed = start.elapsed();
    let after = now_ms();
    assert_eq!(out.expect_code(0).stdout, "{\"$dormant\":\"void\"}\n");

    let event = &events(&run)[1];
    assert_eq!(event["durationMs"], 60000);
    let wake_at = event["wakeAt"].as_f64().unwrap();
    assert!((before + 300.0..=after).contains(&wake_at), "{wake_at}");
    assert!(elapsed >= Duration::from_millis(299), "{elapsed:?}");
}

const REMINDER: &str = "Lembrete: a fatura fatura-42-4700 ainda não foi paga.\n";

/// Roda a fatura até o fim e deixa no log só as `lines` primeiras linhas.
fn bill_stopped_after(executor: &Replay, lines: usize) -> Run<'_> {
    let run = Run::new(executor, "cobrar", "[42]");
    run.process(&[]).expect_code(0);
    let kept: String = log_text(&run).split_inclusive('\n').take(lines).collect();
    fs::write(&run.state.0, kept).unwrap();
    run
}

#[test]
fn reabrir_uma_execucao_concluida_so_devolve_o_retorno() {
    let executor = Replay::new(INVOICE);
    let run = Run::new(&executor, "cobrar", "[42]");
    let first = run.process(&[]).expect_code(0);
    assert_eq!(first.stdout, format!("{REMINDER}\"em atraso\"\n"));
    let log = log_text(&run);

    let second = run.process(&[]).expect_code(0);
    assert_eq!(second.stdout, "\"em atraso\"\n", "o Step não roda de novo");
    assert_eq!(log_text(&run), log, "nada foi acrescentado");
}

#[test]
fn um_step_registrado_devolve_o_resultado_do_log_sem_rodar() {
    let executor = Replay::new(INVOICE);
    // O cabeçalho, os dois primeiros Steps, o `sleep` e a consulta.
    let run = bill_stopped_after(&executor, 5);
    let log = log_text(&run).replace(r#""result":false"#, r#""result":true"#);
    fs::write(&run.state.0, &log).unwrap();

    let out = run.process(&[]).expect_code(0);
    assert_eq!(out.stdout, "\"pago\"\n", "vale o que está no log");
    assert_eq!(log_text(&run), log);
}

#[test]
fn um_sleep_ja_iniciado_espera_so_o_que_falta() {
    let executor = Replay::new(INVOICE);
    let run = bill_stopped_after(&executor, 3);
    let mut log = log_text(&run);
    let wake_at = now_ms() + 700.0;
    log += &format!(
        "{}\n",
        json!({ "kind": "sleep", "index": 2, "suspensionId": 2,
                "durationMs": 259_200_000, "wakeAt": wake_at })
    );
    fs::write(&run.state.0, log).unwrap();

    // Na escala do teste, uma espera refeita do começo duraria menos de 1 ms.
    let out = run.process(&[]).expect_code(0);
    assert!(now_ms() >= wake_at, "acordou antes da hora");
    assert_eq!(out.stdout, format!("{REMINDER}\"em atraso\"\n"));
    assert_eq!(events(&run)[3]["wakeAt"], wake_at);
}

#[test]
fn um_sleep_vencido_com_o_processo_parado_nao_espera_nada() {
    let executor = Replay::new(INVOICE);
    // Tudo menos a última consulta; os dois `sleep`s já venceram.
    let run = bill_stopped_after(&executor, 7);
    // Sem `--time-scale`, refazer qualquer um dos dois levaria dias.
    let out = Finished::of(&mut run.command(&[])).expect_code(0);
    assert_eq!(out.stdout, "\"em atraso\"\n");
}

#[test]
fn a_ultima_linha_cortada_pela_queda_e_descartada() {
    let executor = Replay::new(INVOICE);
    // A linha do Step 1, com o valor "é…", cortada em cada byte.
    let source = TempPath::with(
        "program",
        r#"
        async function ler(n: int): Promise<string> { "use step"; console.log("li", n); return "é"; }
        export async function duas(): Promise<string> {
          "use workflow";
          const a = await ler(1);
          const b = await ler(2);
          return a + b;
        }
        "#,
    );
    let short = Replay::new(&source.0);
    let run = Run::new(&short, "duas", "[]");
    run.process(&[]).expect_code(0);
    let whole = fs::read(&run.state.0).unwrap();
    let last = whole[..whole.len() - 1]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .unwrap()
        + 1;
    for cut in [
        last + 1,
        last + 20,
        whole.len() - 5,
        whole.len() - 4,
        whole.len() - 2,
    ] {
        fs::write(&run.state.0, &whole[..cut]).unwrap();
        let out = run.process(&[]).expect_code(0);
        assert_eq!(out.stdout, "li 2\n\"éé\"\n", "corte em {cut}");
        assert_eq!(fs::read(&run.state.0).unwrap(), whole, "corte em {cut}");
    }

    // Só faltou a quebra de linha: o evento está inteiro, e o Step não repete.
    fs::write(&run.state.0, &whole[..whole.len() - 1]).unwrap();
    assert_eq!(run.process(&[]).expect_code(0).stdout, "\"éé\"\n");
    assert_eq!(fs::read(&run.state.0).unwrap(), whole);

    // O cabeçalho cortado, ou um arquivo vazio: a execução nem começou.
    for start in ["", "{\"kind\":\"hea"] {
        let run = Run::new(&executor, "cobrar", "[42]");
        fs::write(&run.state.0, start).unwrap();
        run.process(&[]).expect_code(0);
        assert_eq!(events(&run).len(), 8);
    }
}

#[test]
fn json_inteiro_que_nao_e_um_evento_nao_e_uma_linha_cortada() {
    let executor = Replay::new(INVOICE);
    // Outro arquivo passado por engano em `--log` fica como estava.
    let run = Run::new(&executor, "cobrar", "[42]");
    for other in [
        r#"{"x":1}"#,
        r#"{"workflow":"cobrar","vars":{}}"#,
        r#"{"x":"#,
    ] {
        assert_diverges(&run, other, 1, &["não é um evento válido"]);
    }

    // O último evento, ilegível e sem a quebra de linha, continua divergindo.
    let run = bill_stopped_after(&executor, 2);
    let log = log_text(&run).trim_end().replace("\"step\"", "\"stepp\"");
    assert_diverges(&run, &log, 2, &["não é um evento válido"]);
}

/// Põe `log` no estado e roda o processo, que precisa acusar a divergência na
/// linha dada, citando o que divergiu, sem mudar o log.
#[track_caller]
fn assert_diverges(run: &Run, log: &str, line: usize, mentions: &[&str]) {
    fs::write(&run.state.0, log).unwrap();
    let out = run.process(&[]).expect_code(1);
    assert_eq!(out.stdout, "", "o retorno não é impresso");
    let expected = format!("ReplayDivergenceError: linha {line} do log: ");
    assert!(out.stderr.contains(&expected), "{expected}\n{}", out.stderr);
    for mention in mentions {
        assert!(out.stderr.contains(mention), "{mention}\n{}", out.stderr);
    }
    assert_eq!(log_text(run), log);
}

#[test]
fn qualquer_campo_diferente_e_divergencia() {
    let executor = Replay::new(INVOICE);
    let run = Run::new(&executor, "cobrar", "[42]");
    run.process(&[]).expect_code(0);
    let log = log_text(&run);
    let void = r#"{"$dormant":"void"}"#;

    let cases: &[(usize, &str, &str, &[&str])] = &[
        (
            1,
            r#""workflow":"cobrar""#,
            r#""workflow":"outro""#,
            &["workflow", "outro", "cobrar"],
        ),
        (
            1,
            r#""args":[42]"#,
            r#""args":[43]"#,
            &["args", "[43]", "[42]"],
        ),
        (1, r#""args":[42]"#, r#""args":[42,1]"#, &["args", "[42,1]"]),
        (
            1,
            r#""args":[42]"#,
            r#""args":["42"]"#,
            &["args", r#"["42"]"#],
        ),
        (
            1,
            r#""kind":"header""#,
            r#""kind":"cabecalho""#,
            &["cabecalho"],
        ),
        (2, r#""index":0"#, r#""index":1"#, &["index"]),
        (
            2,
            r#""suspensionId":0"#,
            r#""suspensionId":4"#,
            &["suspensionId"],
        ),
        (
            2,
            r#""name":"buscarValor""#,
            r#""name":"buscarPreco""#,
            &["name", "buscarPreco", "buscarValor"],
        ),
        (
            3,
            r#""args":[42,4700]"#,
            r#""args":[42,4900]"#,
            &["args", "[42,4900]", "[42,4700]"],
        ),
        (3, r#""args":[42,4700]"#, r#""args":[42]"#, &["args"]),
        (
            3,
            r#""result":"fatura-42-4700""#,
            r#""result":7"#,
            &["result", "esperava string, veio um número"],
        ),
        (
            4,
            r#""durationMs":259200000"#,
            r#""durationMs":259200001"#,
            &["durationMs", "259200001", "259200000"],
        ),
        (4, r#""wakeAt":"#, r#""wakeAt":"ontem","era":"#, &["wakeAt"]),
        (4, r#""wakeAt":"#, r#""acordaEm":"#, &["wakeAt"]),
        (6, void, "null", &["result", "esperava void, veio null"]),
    ];
    for (line, from, to, mentions) in cases {
        let mut lines: Vec<String> = log.split_inclusive('\n').map(String::from).collect();
        assert!(lines[line - 1].contains(from), "{from}");
        lines[line - 1] = lines[line - 1].replacen(from, to, 1);
        assert_diverges(&run, &lines.concat(), *line, mentions);
    }
}

#[test]
fn eventos_de_outra_especie_sobrando_ou_ilegiveis_sao_divergencia() {
    let executor = Replay::new(INVOICE);
    let run = Run::new(&executor, "cobrar", "[42]");
    run.process(&[]).expect_code(0);
    let log = log_text(&run);
    let lines: Vec<&str> = log.split_inclusive('\n').collect();

    // Um evento a mais, depois do `return`.
    let extra = lines[7].replace(":6", ":7");
    assert_diverges(
        &run,
        &(log.clone() + &extra),
        9,
        &["sobra", "consultarPagamento"],
    );
    // Um `sleep` onde o código chama um Step, e o contrário.
    let swapped = |a: usize, b: usize| {
        let mut lines = lines.clone();
        lines.swap(a, b);
        lines.concat()
    };
    assert_diverges(&run, &swapped(1, 3), 2, &["kind", "sleep", "step"]);
    assert_diverges(&run, &swapped(3, 4), 4, &["kind"]);
    // Sem o cabeçalho, ou com dois.
    assert_diverges(&run, &lines[1..].concat(), 1, &["header"]);
    assert_diverges(&run, &(lines[0].to_string() + &log), 2, &["header"]);
    // Uma linha inteira que não é um evento não é uma queda no meio da escrita.
    assert_diverges(&run, &(lines[..3].concat() + "{\"kind\":\n"), 4, &[]);
    // Um arquivo que nunca foi um log não é apagado.
    assert_diverges(&run, "minhas anotações", 1, &[]);
}

#[test]
fn argumentos_se_comparam_por_bits() {
    let source = TempPath::with(
        "program",
        r#"
        async function ver(x: float): Promise<float> { "use step"; return x; }
        export async function eco(x: float): Promise<float> {
          "use workflow";
          const y = await ver(x);
          return y;
        }
        "#,
    );
    let executor = Replay::new(&source.0);
    // `NaN` é o mesmo valor que `NaN`, embora `NaN !== NaN`.
    let nan = Run::new(&executor, "eco", r#"[{"$dormant":"NaN"}]"#);
    nan.process(&[]).expect_code(0);
    let again = nan.process(&[]).expect_code(0);
    assert_eq!(again.stdout, "{\"$dormant\":\"NaN\"}\n");
    // `-0` é outro valor que `0`, embora `0 === -0`.
    let zero = Run::new(&executor, "eco", "[0]");
    zero.process(&[]).expect_code(0);
    let log = log_text(&zero);
    let negative = log.replacen(r#""args":[0],"r"#, r#""args":[{"$dormant":"-0"}],"r"#, 1);
    assert_ne!(log, negative);
    assert_diverges(&zero, &negative, 2, &["args", "-0"]);
}

#[test]
fn a_queda_simulada_para_antes_ou_depois_de_gravar_o_ponto() {
    let executor = Replay::new(INVOICE);
    // Quantas linhas ficam no log, contando o cabeçalho. Os pontos 3 e 6 são
    // `sleep`s, gravados antes da espera.
    for n in 1..=7 {
        for (flag, lines) in [("--crash-before", n), ("--crash-after", n + 1)] {
            let run = Run::new(&executor, "cobrar", "[42]");
            let out = run.process(&[flag, &n.to_string()]).expect_code(CRASHED);
            assert_eq!(events(&run).len(), lines, "{flag} {n}");
            let reminded = n >= 5;
            assert_eq!(out.stdout, if reminded { REMINDER } else { "" });
            assert!(out.stderr.contains("queda simulada"), "{}", out.stderr);
        }
    }
}

#[test]
fn a_queda_logo_depois_de_gravar_um_sleep_nao_espera() {
    let executor = Replay::new(INVOICE);
    let run = Run::new(&executor, "cobrar", "[42]");
    // Sem `--time-scale`: a espera levaria três dias.
    Finished::of(&mut run.command(&["--crash-after", "3"])).expect_code(CRASHED);
    let wake_at = events(&run)[3]["wakeAt"].as_f64().unwrap();
    assert!(wake_at > now_ms() + 259_000_000.0, "{wake_at}");
}

#[test]
fn a_queda_conta_so_os_pontos_novos_deste_processo() {
    let executor = Replay::new(INVOICE);
    let run = bill_stopped_after(&executor, 5);
    // Quatro pontos já estão no log; o 2º novo é o segundo `sleep`.
    run.process(&["--crash-after", "2"]).expect_code(CRASHED);
    assert_eq!(events(&run).len(), 7);
    // Só falta um ponto: a segunda queda não chega a acontecer.
    let out = run.process(&["--crash-before", "2"]).expect_code(0);
    assert_eq!(out.stdout, "\"em atraso\"\n");
}

/// O mesmo contrato do Checkpoint: com um log, um Workflow que não é o dele é
/// uma divergência, e não um engano na linha de comando.
#[test]
fn log_de_outro_workflow_ou_de_um_que_nao_existe_mais_e_divergencia() {
    let source = |name: &str, params: &str| {
        TempPath::with(
            "program",
            format!(
                "export async function {name}({params}): Promise<int> {{ \"use workflow\"; return 1; }}"
            ),
        )
    };
    let old = source("antigo", "");
    // Com outra aridade, para que a recusa venha do nome, e não de `--args`.
    let new = source("novo", "x: int");
    let (old, new) = (Replay::new(&old.0), Replay::new(&new.0));
    let run = Run::new(&old, "antigo", "[]");
    run.process(&[]).expect_code(0);
    let log = log_text(&run);

    for (function, mentions) in [
        ("antigo", ["`antigo`", "não existe no código atual"]),
        ("novo", ["antigo", "novo"]),
        ("nove", ["antigo", "nove"]),
    ] {
        let other = Run::new(&new, function, "[]");
        fs::write(&other.state.0, &log).unwrap();
        let out = other.process(&[]).expect_code(1);
        assert_eq!(out.stdout, "");
        let start = "ReplayDivergenceError: linha 1 do log: workflow: ";
        assert!(out.stderr.contains(start), "{}", out.stderr);
        for mention in mentions {
            assert!(out.stderr.contains(mention), "{}", out.stderr);
        }
        assert_eq!(log_text(&other), log);
    }

    // Um log vazio ou cortado no cabeçalho ainda não é de ninguém.
    for text in ["", "{\"kind\":\"hea"] {
        let other = Run::new(&new, "antigo", "[]");
        fs::write(&other.state.0, text).unwrap();
        let out = other.process(&[]).expect_code(2);
        assert!(out.stderr.contains("não há um Workflow `antigo`"));
        assert_eq!(log_text(&other), text);
    }
}

/// O maior aninhamento que o verificador aceita, com o objeto que o codec põe
/// no lugar de um `-0`, ainda pode ser lido do log e do Checkpoint.
#[test]
fn listas_no_limite_do_aninhamento_retomam() {
    let ty = format!("float{}", "[]".repeat(64));
    let source = TempPath::with(
        "program",
        format!(
            "async function eco(x: {ty}): Promise<{ty}> {{ \"use step\"; return x; }}
             export async function w(x: {ty}): Promise<{ty}> {{ \"use workflow\"; const y = await eco(x); await sleep(1); return y; }}"
        ),
    );
    let value = format!(
        "{}{{\"$dormant\":\"-0\"}}{}",
        "[".repeat(64),
        "]".repeat(64)
    );
    for (name, executor) in executors(&source.0) {
        let args = format!("[{value}]");
        let outputs = crash_at_every_point(&*executor, "w", &args);
        assert_eq!(outputs, ["", "", &format!("{value}\n")], "{name}");
    }
}
