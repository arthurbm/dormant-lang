//! O Checkpoint do JavaScript compilado: o que ele guarda em cada Ponto de
//! suspensão, como a execução continua a partir dele e quando a retomada é
//! recusada (issue #13).

mod common;

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use common::durable::{CRASHED, Finished, Run, TempPath};
use common::node::{assert_success, node};
use common::snapshot::{Snapshot, TempDir};
use serde_json::{Value as Json, json};

const INVOICE: &str = "tests/fixtures/valid/invoice.ts";
const REMINDER: &str = "Lembrete: a fatura fatura-42-4700 ainda não foi paga.\n";

fn checkpoint_text(run: &Run) -> String {
    fs::read_to_string(&run.state.0).unwrap()
}

fn checkpoint(run: &Run) -> Json {
    serde_json::from_str(&checkpoint_text(run)).unwrap()
}

/// Agora, em milissegundos desde 1970.
fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as f64
}

/// A fatura derrubada logo depois de gravar o `n`-ésimo Ponto de suspensão.
fn bill_stopped_at(program: &Snapshot, n: usize) -> Run<'_> {
    let run = Run::new(program, "cobrar", "[42]");
    run.process(&["--crash-after", &n.to_string()])
        .expect_code(CRASHED);
    run
}

#[test]
fn cada_ponto_da_fatura_grava_as_variaveis_vivas_e_a_acao_pendente() {
    let program = Snapshot::build(INVOICE);
    let metadata = fs::read_to_string(program.dir().join("invoice.metadata.json")).unwrap();
    let metadata: Json = serde_json::from_str(&metadata).unwrap();
    let stack_maps = &metadata["workflows"]["cobrar"]["stackMaps"];

    let bill = "fatura-42-4700";
    let step = |name: &str, args: Json| json!({ "kind": "step", "name": name, "args": args });
    let sleep = json!({ "kind": "sleep", "wakeAt": null });
    let expected = [
        (json!({ "pedido": 42 }), step("buscarValor", json!([42]))),
        (json!({}), step("emitirFatura", json!([42, 4700]))),
        (json!({ "fatura": bill }), sleep.clone()),
        (
            json!({ "fatura": bill }),
            step("consultarPagamento", json!([bill])),
        ),
        (
            json!({ "fatura": bill }),
            step("enviarLembrete", json!([bill])),
        ),
        (json!({ "fatura": bill }), sleep),
        (json!({}), step("consultarPagamento", json!([bill]))),
    ];
    for (id, (vars, pending)) in expected.into_iter().enumerate() {
        let before = now_ms();
        let run = bill_stopped_at(&program, id + 1);
        let mut found = checkpoint(&run);
        if let Some(wake_at) = found["pending"].get_mut("wakeAt") {
            let wake_at = wake_at.take().as_f64().unwrap();
            assert!((before..=now_ms() + 1.0).contains(&wake_at), "{wake_at}");
        }
        let expected = json!({
            "workflow": "cobrar",
            "suspensionId": id,
            "stackMapHash": stack_maps[id]["stackMapHash"],
            "vars": vars,
            "pending": pending,
        });
        assert_eq!(found, expected, "ponto {id}");
    }
}

#[test]
fn a_execucao_concluida_grava_so_o_retorno() {
    let program = Snapshot::build(INVOICE);
    let run = Run::new(&program, "cobrar", "[42]");
    run.process(&[]).expect_code(0);
    assert_eq!(
        checkpoint_text(&run),
        r#"{
  "workflow": "cobrar",
  "suspensionId": null,
  "stackMapHash": null,
  "vars": {},
  "pending": {
    "kind": "done",
    "result": "em atraso"
  }
}
"#
    );
}

#[test]
fn reabrir_uma_execucao_concluida_so_devolve_o_retorno() {
    let program = Snapshot::build(INVOICE);
    let run = Run::new(&program, "cobrar", "[42]");
    run.process(&[]).expect_code(0);
    let text = checkpoint_text(&run);

    let again = run.process(&[]).expect_code(0);
    assert_eq!(again.stdout, "\"em atraso\"\n", "nenhum Step roda de novo");
    assert_eq!(checkpoint_text(&run), text);
}

#[test]
fn a_retomada_usa_o_checkpoint_e_ignora_args() {
    let program = Snapshot::build(INVOICE);
    let run = bill_stopped_at(&program, 2);
    // Se o Checkpoint não fosse a fonte, o texto do lembrete não mudaria.
    let edited = checkpoint_text(&run).replace("4700", "1");
    fs::write(&run.state.0, edited).unwrap();

    let mut command = std::process::Command::new("node");
    command
        .arg(program.module())
        .args(["--fn", "cobrar", "--args", "isto não é JSON"])
        .args(["--time-scale", "1000000000", "--checkpoint"])
        .arg(&run.state.0);
    let out = Finished::of(&mut command).expect_code(0);
    assert_eq!(
        out.stdout,
        format!("{}\"em atraso\"\n", REMINDER.replace("4700", "1"))
    );
}

#[test]
fn valores_sem_representacao_em_json_atravessam_o_checkpoint() {
    let program = Snapshot::build_source(
        r#"
        async function eco(xs: float[]): Promise<float[]> { "use step"; return xs; }
        async function nada(): Promise<void> { "use step"; }
        function usar(v: void): void { return; }
        export async function valores(zero: float): Promise<float[][]> {
          "use workflow";
          const xs = [zero / zero, 1 / zero, -1 / zero, -zero, 0.1];
          const vazio = await nada();
          const ys = await eco(xs);
          usar(vazio);
          return [xs, ys];
        }
        "#,
    );
    let run = Run::new(&program, "valores", "[0]");
    run.process(&["--crash-after", "2"]).expect_code(CRASHED);
    let marked = |text: &str| json!({ "$dormant": text });
    let xs = json!([
        marked("NaN"),
        marked("Infinity"),
        marked("-Infinity"),
        marked("-0"),
        0.1
    ]);
    let found = checkpoint(&run);
    assert_eq!(found["vars"], json!({ "vazio": marked("void"), "xs": xs }));
    assert_eq!(found["pending"]["args"], json!([xs]));

    let out = run.process(&[]).expect_code(0);
    let row = r#"[{"$dormant":"NaN"},{"$dormant":"Infinity"},{"$dormant":"-Infinity"},{"$dormant":"-0"},0.1]"#;
    assert_eq!(out.stdout, format!("[{row},{row}]\n"));
}

#[test]
fn a_escala_de_tempo_divide_a_espera_gravada() {
    let program = Snapshot::build(INVOICE);
    let run = Run::new(&program, "cobrar", "[42]");
    let before = now_ms();
    let flags = ["--crash-after", "3", "--time-scale", "2.592e3"];
    Finished::of(&mut run.command(&flags)).expect_code(CRASHED);
    // 3 dias divididos por 2592 dão 100 segundos.
    let wake_at = checkpoint(&run)["pending"]["wakeAt"].as_f64().unwrap();
    assert!((before + 100_000.0..=now_ms() + 100_000.0).contains(&wake_at));
}

#[test]
fn um_sleep_ja_iniciado_espera_so_o_que_falta() {
    let program = Snapshot::build(INVOICE);
    let run = bill_stopped_at(&program, 3);
    let mut edited = checkpoint(&run);
    let wake_at = now_ms() + 700.0;
    edited["pending"]["wakeAt"] = json!(wake_at);
    fs::write(&run.state.0, edited.to_string()).unwrap();

    // Na escala do teste, uma espera refeita do começo duraria menos de 1 ms.
    let out = run.process(&[]).expect_code(0);
    assert!(now_ms() >= wake_at, "acordou antes da hora");
    assert_eq!(out.stdout, format!("{REMINDER}\"em atraso\"\n"));
}

#[test]
fn um_sleep_vencido_com_o_processo_parado_nao_espera_nada() {
    let program = Snapshot::build(INVOICE);
    let run = bill_stopped_at(&program, 6);
    // Sem `--time-scale`, refazer o `sleep` levaria dois dias.
    let out = Finished::of(&mut run.command(&[])).expect_code(0);
    assert_eq!(out.stdout, "\"em atraso\"\n");
}

/// Acima de `2^31 - 1` ms, o `setTimeout` dispara na hora em vez de esperar. O
/// relógio falso anda exatamente o que cada `setTimeout` pede.
#[test]
fn sleep_longo_dorme_em_fatias_ate_a_hora_certa() {
    let program = Snapshot::build_source(
        r#"export async function esperar(): Promise<void> { "use workflow"; await sleep(60 * DIA); }"#,
    );
    let script = format!(
        r#"
        import {{ $program }} from "file://{module}";
        import {{ execute }} from "file://{dir}/dormant-runtime.js";
        let now = 1000;
        const slices = [];
        Date.now = () => now;
        globalThis.setTimeout = (wake, ms) => {{ slices.push(ms); now += ms; queueMicrotask(wake); }};
        const store = {{ load: () => null, save() {{}} }};
        await execute($program, {{ workflow: "esperar", store }});
        console.log(slices.join(" "), now);
        "#,
        module = program.module().display(),
        dir = program.dir().display(),
    );
    let output = node()
        .args(["--input-type=module", "--eval", &script])
        .output()
        .unwrap();
    assert_success(&output);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "2147483647 2147483647 889032706 5184001000\n"
    );
}

#[test]
fn queda_antes_de_um_sleep_nao_grava_a_hora_de_acordar() {
    let program = Snapshot::build(INVOICE);
    let run = Run::new(&program, "cobrar", "[42]");
    let out = run.process(&["--crash-before", "3"]).expect_code(CRASHED);
    assert!(
        out.stderr
            .contains("queda simulada antes de gravar o ponto de suspensão 3"),
        "{}",
        out.stderr
    );
    // O Step anterior já rodou, mas o que ficou gravado é que ele falta.
    assert_eq!(checkpoint(&run)["suspensionId"], 1);
}

#[test]
fn a_conta_das_quedas_ignora_o_ponto_retomado() {
    let program = Snapshot::build(INVOICE);
    // Retomado o Step #1, os pontos novos são o `sleep` #2 e a consulta #3.
    for flag in ["--crash-after", "--crash-before"] {
        let run = bill_stopped_at(&program, 2);
        run.process(&[flag, "2"]).expect_code(CRASHED);
        assert_eq!(checkpoint(&run)["suspensionId"], 3, "{flag}");
    }
}

/// Põe `text` no estado e roda o processo, que precisa recusar a retomada
/// citando `mentions`, sem executar nada nem mudar o arquivo.
#[track_caller]
fn assert_refused(run: &Run, text: &str, mentions: &[&str]) {
    fs::write(&run.state.0, text).unwrap();
    let out = run.process(&[]).expect_code(1);
    assert_eq!(out.stdout, "");
    for mention in mentions {
        assert!(out.stderr.contains(mention), "{mention}\n{}", out.stderr);
    }
    assert!(!out.stderr.contains("    at "), "{}", out.stderr);
    assert_eq!(checkpoint_text(run), text);
}

#[test]
fn checkpoint_de_outro_workflow_e_recusado() {
    let program = Snapshot::build_source(
        r#"
        export async function um(): Promise<void> { "use workflow"; await sleep(1); }
        export async function dois(): Promise<void> { "use workflow"; await sleep(1); }
        "#,
    );
    let run = Run::new(&program, "um", "[]");
    let other = Run::new(&program, "dois", "[]");
    for flags in [&["--crash-after", "1"][..], &[]] {
        run.process(flags);
        // O ponto e o Stack map são iguais; só o Workflow é outro. Vale também
        // depois de concluído.
        assert_refused(&other, &checkpoint_text(&run), &["`um`", "`dois`"]);
    }
}

#[test]
fn checkpoint_de_outra_versao_retoma_se_o_stack_map_e_o_mesmo() {
    let before = Snapshot::build("tests/fixtures/semantic/evolution/recompute-total/before.ts");
    let after = Snapshot::build("tests/fixtures/semantic/evolution/recompute-total/after.ts");
    let old = bill_stopped_at(&before, 3);
    let new = Run::new(&after, "cobrar", "[42]");
    fs::copy(&old.state.0, &new.state.0).unwrap();
    let out = new.process(&[]).expect_code(0);
    assert_eq!(out.stdout, format!("{REMINDER}\"em atraso\"\n"));
}

#[test]
fn checkpoint_de_outra_versao_e_recusado_se_o_stack_map_mudou() {
    let before = Snapshot::build("tests/fixtures/semantic/evolution/total-after-sleep/before.ts");
    let after = Snapshot::build("tests/fixtures/semantic/evolution/total-after-sleep/after.ts");
    let old = bill_stopped_at(&before, 2);
    let new = Run::new(&after, "cobrar", "[42]");
    assert_refused(&new, &checkpoint_text(&old), &["Stack map", "ponto #1"]);

    // Depois de concluída, a versão não importa mais.
    let done = Run::new(&before, "cobrar", "[42]");
    done.process(&[]).expect_code(0);
    fs::copy(&done.state.0, &new.state.0).unwrap();
    assert_eq!(new.process(&[]).expect_code(0).stdout, "\"cobrado\"\n");
}

#[test]
fn checkpoint_alterado_ou_corrompido_e_recusado_com_o_campo() {
    let program = Snapshot::build(INVOICE);
    let run = bill_stopped_at(&program, 4);
    let step = checkpoint(&run);
    let sleep = checkpoint(&bill_stopped_at(&program, 3));
    let finished = Run::new(&program, "cobrar", "[42]");
    finished.process(&[]).expect_code(0);
    let done = checkpoint(&finished);

    /// Troca o valor em `pointer`; `None` apaga a chave.
    fn edit(base: &Json, pointer: &str, value: Option<Json>) -> String {
        let mut edited = base.clone();
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        let parent = edited.pointer_mut(parent).unwrap().as_object_mut().unwrap();
        match value {
            Some(value) => parent.insert(key.to_string(), value),
            None => parent.remove(key),
        };
        edited.to_string()
    }
    let cases: &[(&Json, &str, Option<Json>, &[&str])] = &[
        (&step, "/workflow", None, &["workflow"]),
        (&step, "/suspensionId", Some(json!(9)), &["ponto #9"]),
        (&step, "/suspensionId", Some(json!("3")), &["suspensionId"]),
        (&step, "/suspensionId", Some(json!(null)), &["suspensionId"]),
        (
            &step,
            "/stackMapHash",
            Some(json!("sha256:0")),
            &["Stack map"],
        ),
        (&step, "/stackMapHash", None, &["Stack map"]),
        (&step, "/vars", None, &["vars"]),
        (&step, "/vars", Some(json!([])), &["vars"]),
        (&step, "/vars/fatura", None, &["vars", "fatura"]),
        (
            &step,
            "/vars/fatura",
            Some(json!(7)),
            &["vars.fatura", "esperava string, veio um número"],
        ),
        (&step, "/vars/valor", Some(json!(1)), &["vars", "valor"]),
        (&step, "/pending", None, &["pending"]),
        (&step, "/pending", Some(json!("step")), &["pending"]),
        (
            &step,
            "/pending/kind",
            Some(json!("outro")),
            &["pending.kind"],
        ),
        (
            &step,
            "/pending/kind",
            Some(json!("sleep")),
            &["pending.kind"],
        ),
        (
            &step,
            "/pending/name",
            Some(json!("enviarLembrete")),
            &["pending.name", "enviarLembrete", "consultarPagamento"],
        ),
        (&step, "/pending/args", None, &["pending.args"]),
        (&step, "/pending/args", Some(json!([])), &["pending.args"]),
        (
            &step,
            "/pending/args",
            Some(json!([true])),
            &["pending.args[0]", "esperava string, veio um booleano"],
        ),
        (&sleep, "/pending/wakeAt", None, &["pending.wakeAt"]),
        (
            &sleep,
            "/pending/wakeAt",
            Some(json!("ontem")),
            &["pending.wakeAt", "veio uma string"],
        ),
        (&done, "/pending/result", None, &["pending.result"]),
        (
            &done,
            "/pending/result",
            Some(json!(1)),
            &["pending.result", "esperava string, veio um número"],
        ),
    ];
    for (base, pointer, value, mentions) in cases {
        assert_refused(&run, &edit(base, pointer, value.clone()), mentions);
    }
}

#[test]
fn arquivo_que_nao_e_um_checkpoint_e_recusado_e_fica_intacto() {
    let program = Snapshot::build(INVOICE);
    let run = Run::new(&program, "cobrar", "[42]");
    let cut = &checkpoint_text(&bill_stopped_at(&program, 3))[..80];
    for text in [
        "",
        cut,
        "um texto qualquer\n",
        "null",
        "[]",
        "42",
        "{}",
        r#"{"name":"meu-projeto","version":"1.0.0"}"#,
        "{\"kind\":\"header\",\"workflow\":\"cobrar\",\"args\":[42]}\n",
        "{\"kind\":\"header\",\"workflow\":\"cobrar\",\"args\":[42]}\n{\"kind\":\"step\"}\n",
    ] {
        assert_refused(&run, text, &["não é um Checkpoint"]);
    }
}

#[test]
fn checkpoint_que_nao_abre_e_erro_de_uso() {
    let program = Snapshot::build(INVOICE);
    let dir = TempDir::new("dir");
    let state = TempPath::new("state").0.join("sem/pasta.json");
    for path in [&dir.0, &state] {
        let mut command = std::process::Command::new("node");
        command
            .arg(program.module())
            .args(["--fn", "cobrar", "--args", "[42]", "--checkpoint"])
            .arg(path);
        let out = Finished::of(&mut command).expect_code(2);
        assert_eq!(out.stdout, "");
        assert!(
            out.stderr.contains("não consegui abrir o Checkpoint"),
            "{}",
            out.stderr
        );
    }
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
}

#[test]
fn se_o_checkpoint_nao_grava_o_step_nao_roda() {
    let program = Snapshot::build_source(
        r#"
        async function avisar(): Promise<void> { "use step"; console.log("rodou"); }
        export async function um(): Promise<void> { "use workflow"; await avisar(); }
        "#,
    );
    let dir = TempDir::new("dir");
    let state = dir.0.join("c.json");
    // Um diretório no lugar do arquivo temporário impede a gravação.
    fs::create_dir(dir.0.join("c.json.tmp")).unwrap();
    let mut command = std::process::Command::new("node");
    command
        .arg(program.module())
        .args(["--fn", "um", "--checkpoint"])
        .arg(&state);
    let out = Finished::of(&mut command).expect_code(1);
    assert_eq!(out.stdout, "");
    assert!(
        out.stderr.contains("não consegui gravar o Checkpoint"),
        "{}",
        out.stderr
    );
}

#[test]
fn a_gravacao_nao_deixa_arquivo_temporario() {
    let program = Snapshot::build(INVOICE);
    let dir = TempDir::new("dir");
    let state = dir.0.join("c.json");
    let mut command = std::process::Command::new("node");
    command
        .arg(program.module())
        .args(["--fn", "cobrar", "--args", "[42]", "--crash-after", "2"])
        .arg("--checkpoint")
        .arg(&state);
    Finished::of(&mut command).expect_code(CRASHED);
    let names: Vec<_> = fs::read_dir(&dir.0)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["c.json"]);
}
