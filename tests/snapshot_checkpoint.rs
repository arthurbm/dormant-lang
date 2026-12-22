//! O Checkpoint do JavaScript compilado: o que ele guarda em cada Ponto de
//! suspensão, como a execução continua a partir dele e quando a retomada é
//! recusada (issue #13).

mod common;

use std::fs;
use std::os::unix::fs::symlink;
use std::process::Command;

use common::durable::{CRASHED, Executor, Finished, Run, TempPath, now_ms};
use common::node::node;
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

    let mut command = Command::new("node");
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
        async function usar(v: void): Promise<void> { "use step"; }
        export async function valores(zero: float): Promise<float[][]> {
          "use workflow";
          const xs = [zero / zero, 1 / zero, -1 / zero, -zero, 0.1];
          const vazio = await nada();
          const ys = await eco(xs);
          await usar(vazio);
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
    let mut command = node();
    command.args(["--input-type=module", "--eval", &script]);
    assert_eq!(
        Finished::of(&mut command).expect_code(0).stdout,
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
            .contains("queda simulada antes de gravar o Ponto de suspensão 3"),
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

/// Quem sai com 1 é a divergência entre o Checkpoint e o código. Sem
/// Checkpoint, um nome que não existe é só um engano na linha de comando.
#[test]
fn checkpoint_de_um_workflow_que_nao_existe_mais_e_recusado() {
    let before = Snapshot::build_source(
        r#"export async function antigo(): Promise<int> { "use workflow"; await sleep(1); return 1; }"#,
    );
    let after = Snapshot::build_source(
        r#"export async function novo(): Promise<int> { "use workflow"; await sleep(1); return 1; }"#,
    );
    let run = Run::new(&before, "antigo", "[]");
    let removed = Run::new(&after, "antigo", "[]");
    let renamed = Run::new(&after, "novo", "[]");
    let typo = Run::new(&after, "nove", "[]");
    for flags in [&["--crash-after", "1"][..], &[]] {
        run.process(flags);
        let text = checkpoint_text(&run);
        let gone = ["retomada recusada", "`antigo`", "não existe nesta versão"];
        assert_refused(&removed, &text, &gone);
        assert_refused(&renamed, &text, &["`antigo`", "`novo`"]);
        assert_refused(&typo, &text, &["`antigo`", "`nove`"]);
    }

    for function in ["antigo", "toString"] {
        let fresh = Run::new(&after, function, "[]");
        let out = fresh.process(&[]).expect_code(2);
        let message = format!("não há um Workflow `{function}`");
        assert!(out.stderr.contains(&message), "{}", out.stderr);
        assert!(!fresh.state.0.exists());
    }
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
        // O tipo pode ser o de outra versão, mas precisa ser um valor.
        (
            &done,
            "/pending/result",
            Some(json!([1, null])),
            &["pending.result", "em [1]: não é um valor do Dormant: null"],
        ),
        (
            &done,
            "/pending/result",
            Some(json!({ "pago": true })),
            &["pending.result", "não é um valor do Dormant: um objeto"],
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
        let mut command = Command::new("node");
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
    // O nome cabe no limite de 255 bytes do sistema, mas não sobra espaço para
    // o do arquivo temporário ao lado.
    let state = dir.0.join("c".repeat(250));
    let mut command = Command::new("node");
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

/// Os nomes dos arquivos em `dir`, em ordem.
fn names_in(dir: &TempDir) -> Vec<String> {
    let entries = fs::read_dir(&dir.0).unwrap();
    let mut names: Vec<_> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Roda a fatura com o Checkpoint em `state`.
#[track_caller]
fn bill_at(program: &Snapshot, state: &std::path::Path, flags: &[&str], code: i32) -> Finished {
    let mut command = program.command("cobrar", "[42]", state);
    command.args(flags).args(["--time-scale", "1000000000"]);
    Finished::of(&mut command).expect_code(code)
}

/// O caminho do Checkpoint pode ser um link, até para um arquivo que ainda não
/// existe. Quem é trocado é o alvo.
#[test]
fn o_checkpoint_pode_ser_um_link_simbolico() {
    let program = Snapshot::build(INVOICE);
    let (links, real) = (TempDir::new("links"), TempDir::new("real"));
    let target = real.0.join("c.json");
    let link = links.0.join("link.json");
    // O segundo link é relativo ao diretório dele, e não ao do processo.
    let hop = links.0.join("hop.json");
    symlink("hop.json", &link).unwrap();
    symlink(&target, &hop).unwrap();

    bill_at(&program, &link, &["--crash-after", "2"], CRASHED);
    let saved: Json = serde_json::from_str(&fs::read_to_string(&target).unwrap()).unwrap();
    assert_eq!(saved["suspensionId"], 1);
    let out = bill_at(&program, &link, &[], 0);
    assert_eq!(out.stdout, format!("{REMINDER}\"em atraso\"\n"));
    assert!(fs::read_to_string(&target).unwrap().contains("\"done\""));

    assert!(link.is_symlink() && hop.is_symlink());
    assert_eq!(names_in(&links), ["hop.json", "link.json"]);
    assert_eq!(names_in(&real), ["c.json"]);
}

/// O `..` depois de um link sobe a partir do alvo dele. Apagar os dois do
/// texto do caminho daria outro arquivo, e a retomada recomeçaria do zero.
#[test]
fn o_caminho_do_checkpoint_sobe_a_partir_do_alvo_do_link() {
    let program = Snapshot::build(INVOICE);
    let dir = TempDir::new("dir");
    fs::create_dir_all(dir.0.join("data/v1")).unwrap();
    symlink("data/v1", dir.0.join("current")).unwrap();
    symlink("current/../c.json", dir.0.join("link.json")).unwrap();
    for path in ["link.json", "current/../c.json"] {
        let state = dir.0.join(path);
        bill_at(&program, &state, &["--crash-after", "2"], CRASHED);
        assert_eq!(names_in(&dir), ["current", "data", "link.json"], "{path}");
        assert!(dir.0.join("data/c.json").exists(), "{path}");
        // Com o alvo já no lugar, a gravação seguinte cai nele também.
        bill_at(&program, &state, &["--crash-after", "1"], CRASHED);
        assert_eq!(names_in(&dir), ["current", "data", "link.json"], "{path}");
        let out = bill_at(&program, &state, &[], 0);
        assert_eq!(out.stdout, format!("{REMINDER}\"em atraso\"\n"), "{path}");
        fs::remove_file(dir.0.join("data/c.json")).unwrap();
    }
}

#[test]
fn a_gravacao_nao_toca_num_arquivo_temporario_alheio() {
    let program = Snapshot::build(INVOICE);
    let dir = TempDir::new("dir");
    fs::write(dir.0.join("c.json.tmp"), "de outra pessoa").unwrap();
    bill_at(&program, &dir.0.join("c.json"), &[], 0);
    assert_eq!(names_in(&dir), ["c.json", "c.json.tmp"]);
    let other = fs::read_to_string(dir.0.join("c.json.tmp")).unwrap();
    assert_eq!(other, "de outra pessoa");
}

/// Um diretório que aparece no lugar do Checkpoint faz falhar a troca de nome,
/// depois de o temporário já estar escrito.
#[test]
fn uma_gravacao_que_falha_nao_deixa_lixo() {
    let program = Snapshot::build(INVOICE);
    let dir = TempDir::new("dir");
    let script = format!(
        r#"
        import {{ mkdirSync }} from "node:fs";
        import {{ fileStore }} from "file://{runtime}/dormant-runtime.js";
        const path = {path};
        const store = fileStore(path);
        mkdirSync(path);
        try {{ store.save("texto"); }} catch (err) {{ console.log(err.message.split(":")[0]); }}
        "#,
        runtime = program.dir().display(),
        path = json!(dir.0.join("c.json")),
    );
    let mut command = node();
    command.args(["--input-type=module", "--eval", &script]);
    assert_eq!(
        Finished::of(&mut command).expect_code(0).stdout,
        "não consegui gravar o Checkpoint\n"
    );
    assert_eq!(names_in(&dir), ["c.json"]);
}

#[test]
fn a_gravacao_nao_deixa_arquivo_temporario() {
    let program = Snapshot::build(INVOICE);
    let dir = TempDir::new("dir");
    let state = dir.0.join("c.json");
    bill_at(&program, &state, &["--crash-after", "2"], CRASHED);
    assert_eq!(names_in(&dir), ["c.json"]);
}

/// Um byte estragado dentro de um texto deixa o JSON válido. Trocá-lo por
/// `\u{fffd}` faria o Step rodar com um valor que o programa nunca produziu.
#[test]
fn checkpoint_que_nao_esta_em_utf8_e_recusado_e_fica_intacto() {
    let program = Snapshot::build(INVOICE);
    let run = bill_stopped_at(&program, 3);
    let mut bytes = fs::read(&run.state.0).unwrap();
    // O valor de `fatura`, e não o nome da variável.
    let text = b"fatura-42";
    let at = bytes.windows(text.len()).position(|part| part == text);
    bytes[at.unwrap()] = 0xff;
    fs::write(&run.state.0, &bytes).unwrap();
    let out = run.process(&[]).expect_code(1);
    assert_eq!(out.stdout, "");
    assert!(out.stderr.contains("não está em UTF-8"), "{}", out.stderr);
    assert_eq!(fs::read(&run.state.0).unwrap(), bytes);
}
