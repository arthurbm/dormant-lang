//! `dormant compat` pela CLI: o veredito, o motivo de cada incompatibilidade,
//! os avisos e os códigos de saída (issue #15).
//!
//! Os metadados saem do `dormant build`, e os testes comparam versões entre
//! si. Nenhum hash aparece escrito aqui.

mod common;

use std::ffi::OsStr;
use std::fs;
use std::process::Command;

use common::durable::{Finished, TempPath};
use common::snapshot::{Snapshot, TempDir};
use serde_json::{Value as Json, json};

const INVOICE: &str = "tests/fixtures/valid/invoice.ts";

fn compat<S: AsRef<OsStr>>(args: impl IntoIterator<Item = S>) -> Finished {
    Finished::of(
        Command::new(env!("CARGO_BIN_EXE_dormant"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .arg("compat")
            .args(args),
    )
}

#[test]
fn a_mesma_versao_e_compativel_e_o_resumo_sai_em_stdout() {
    let program = Snapshot::build(INVOICE);
    let out = compat([program.metadata(), program.metadata()]).expect_code(0);
    assert_eq!(
        out.stdout,
        "compatível: os Checkpoints da versão antiga retomam na nova \
         (Workflows conferidos: 1; Pontos de suspensão: 7)\n"
    );
    assert_eq!(out.stderr, "");
}

#[track_caller]
fn assert_usage_error(out: Finished) -> String {
    let out = out.expect_code(2);
    assert_eq!(out.stdout, "");
    for usage in [
        "uso: dormant parse <arquivo>",
        "     dormant compat <antigo.metadata.json> <novo.metadata.json>",
    ] {
        assert!(
            out.stderr.lines().any(|line| line == usage),
            "{}",
            out.stderr
        );
    }
    out.stderr
}

#[test]
fn numero_errado_de_arquivos_e_erro_de_uso() {
    let program = Snapshot::build(INVOICE);
    for count in [0, 1, 3] {
        assert_usage_error(compat(vec![program.metadata(); count]));
    }
}

#[test]
fn arquivo_ilegivel_e_citado_em_qualquer_das_posicoes() {
    let program = Snapshot::build(INVOICE);
    let good = program.metadata();
    let dir = TempDir::new("dir");
    let missing = dir.0.join("nao-existe.json");
    let binary = TempPath::with("binary", [0xff, 0xfe]);
    for bad in [&missing, &dir.0, &binary.0] {
        for args in [[bad, &good], [&good, bad]] {
            let stderr = assert_usage_error(compat(args));
            assert!(
                stderr.starts_with(&format!("{}: ", bad.display())),
                "{stderr}"
            );
        }
    }
}

/// Os metadados da fatura com o valor em `pointer` trocado; `None` apaga a
/// chave.
fn edited(pointer: &str, value: Option<Json>) -> TempPath {
    let text = fs::read_to_string(Snapshot::build(INVOICE).metadata()).unwrap();
    let mut json: Json = serde_json::from_str(&text).unwrap();
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    let parent = json.pointer_mut(parent).unwrap().as_object_mut().unwrap();
    match value {
        Some(value) => parent.insert(key.to_string(), value),
        None => parent.remove(key),
    };
    TempPath::with("metadata", json.to_string())
}

const COBRAR: &str = "/workflows/cobrar";

#[test]
fn json_que_nao_e_um_metadata_canonico_e_erro_de_leitura() {
    let good = edited("/workflows/cobrar/stackMaps/0/suspensionId", Some(json!(0)));
    let mut cases: Vec<TempPath> = [
        "",
        "{",
        "null",
        "[]",
        "{}",
        r#"{"workflows":[]}"#,
        r#"{"name":"loja","version":"1.0.0"}"#,
        r#"{"workflows":{},"versao":2}"#,
    ]
    .iter()
    .map(|text| TempPath::with("metadata", text))
    .collect();
    let point = |id: u32, key: &str| format!("{COBRAR}/stackMaps/{id}/{key}");
    cases.extend([
        edited(&format!("{COBRAR}/effectSet"), None),
        edited(&format!("{COBRAR}/stackMaps"), None),
        edited(&format!("{COBRAR}/autor"), Some(json!("eu"))),
        edited(&point(0, "suspensionId"), Some(json!("0"))),
        edited(&point(0, "stackMapHash"), None),
        // Vazio nas duas versões, seria "igual".
        edited(&point(0, "stackMapHash"), Some(json!(""))),
        edited(&point(0, "stackMapHash"), Some(json!("sha256:83e4"))),
        edited(&point(0, "kind"), Some(json!("fetch"))),
        edited(&point(0, "vars"), Some(json!(["pedido"]))),
        edited(&point(0, "vars"), Some(json!({ "pedido": "number" }))),
        // Fora de ordem, repetido, e com `kind` e `step` em desacordo.
        edited(&point(0, "suspensionId"), Some(json!(1))),
        edited(&point(0, "suspensionId"), Some(json!(5))),
        edited(&point(0, "step"), Some(json!(null))),
        edited(&point(0, "kind"), Some(json!("sleep"))),
        edited(&point(2, "step"), None),
        edited(&point(0, "step/returnType"), None),
        edited(&point(0, "step/returnType"), Some(json!("Promise<int>"))),
        edited(&point(0, "step/params"), Some(json!(["inteiro"]))),
    ]);
    for bad in &cases {
        for args in [[&bad.0, &good.0], [&good.0, &bad.0]] {
            let stderr = assert_usage_error(compat(args));
            let expected = format!("{}: não é um metadata.json do Dormant: ", bad.0.display());
            assert!(
                stderr.starts_with(&expected),
                "{}\n{stderr}",
                fs::read_to_string(&bad.0).unwrap()
            );
        }
    }
}

#[test]
fn espacos_e_ordem_das_chaves_nao_importam() {
    // `to_string` grava numa linha só, com as chaves em ordem alfabética.
    let same = edited("/workflows/cobrar/stackMaps/0/suspensionId", Some(json!(0)));
    let program = Snapshot::build(INVOICE);
    assert_eq!(
        compat([&program.metadata(), &same.0]).expect_code(0).stderr,
        ""
    );
}

/// Compila as duas versões e as compara.
#[track_caller]
fn compare(old: &str, new: &str) -> Finished {
    let (old, new) = (Snapshot::build_source(old), Snapshot::build_source(new));
    compat([old.metadata(), new.metadata()])
}

const NOT_RESUMABLE: &str = "os Checkpoints parados nos lugares acima não retomam na versão nova; \
                             os dos outros pontos, sim";

/// Confere o `stderr` inteiro, linha a linha, menos a conclusão.
#[track_caller]
fn assert_incompatible(out: Finished, expected: &[&str]) {
    let out = out.expect_code(1);
    assert_eq!(out.stdout, "");
    let mut lines: Vec<_> = out.stderr.lines().collect();
    assert_eq!(lines.pop(), Some(NOT_RESUMABLE));
    assert_eq!(lines, expected);
}

/// Um Workflow que espera, chama o Step `consultar` e espera de novo. A
/// assinatura, a chamada e o que é lido no fim variam.
fn workflow(step: &str, call: &str, read_later: &str) -> String {
    format!(
        r#"
        async function {step}
        export async function pedir(a: int, b: float, c: string): Promise<string> {{
          "use workflow";
          await sleep(1);
          const x = await {call};
          await sleep(2);
          return "fim" + {read_later};
        }}
        "#
    )
}

#[test]
fn cada_mudanca_num_step_e_dita_com_o_antes_e_o_depois() {
    let old = workflow(
        r#"consultar(n: int): Promise<int> { "use step"; return n; }"#,
        "consultar(a)",
        "c + a",
    );
    let header = "incompatível: Workflow `pedir`, ponto #1 (Step `consultar`)";
    let cases: [(&str, &str, &[&str]); 4] = [
        (
            r#"buscar(n: int): Promise<int> { "use step"; return n; }"#,
            "buscar(a)",
            &["  - o Step mudou de nome: era `consultar`, agora é `buscar`"],
        ),
        (
            r#"consultar(n: int, m: float): Promise<int> { "use step"; return n; }"#,
            "consultar(a, 1.5)",
            &[
                "  - os tipos dos parâmetros do Step mudaram: eram `(int)`, agora são `(int, float)`",
            ],
        ),
        (
            r#"consultar(n: int): Promise<string[]> { "use step"; return [""]; }"#,
            "consultar(a)",
            &["  - o tipo de retorno do Step mudou: era `int`, agora é `string[]`"],
        ),
        // Tudo ao mesmo tempo: nenhum motivo esconde outro.
        (
            r#"buscar(): Promise<void> { "use step"; }"#,
            "buscar()",
            &[
                "  - o Step mudou de nome: era `consultar`, agora é `buscar`",
                "  - os tipos dos parâmetros do Step mudaram: eram `(int)`, agora são `()`",
                "  - o tipo de retorno do Step mudou: era `int`, agora é `void`",
            ],
        ),
    ];
    for (step, call, reasons) in cases {
        let out = compare(&old, &workflow(step, call, "c + a"));
        assert_incompatible(out, &[&[header], reasons].concat());
    }
}

#[test]
fn cada_variavel_viva_que_entra_sai_ou_muda_de_tipo_e_citada() {
    let version = |params: &str, read_later: &str| {
        format!(
            r#"export async function pedir({params}): Promise<string> {{
              "use workflow";
              await sleep(1);
              return "fim" + {read_later};
            }}"#
        )
    };
    let old = version("a: int, b: int, c: int", "a + b");
    let new = version("a: int, b: float, c: int", "b + c");
    assert_incompatible(
        compare(&old, &new),
        &[
            "incompatível: Workflow `pedir`, ponto #0 (`sleep`)",
            "  - `a: int` deixou de ser Variável viva, e o Checkpoint antigo ainda a guarda",
            "  - a Variável viva `b` mudou de tipo: era `int`, agora é `float`",
            "  - `c: int` passou a ser Variável viva, e o Checkpoint antigo não a guarda",
        ],
    );
}

#[test]
fn um_step_que_vira_sleep_muda_de_especie_e_as_variaveis_tambem_sao_conferidas() {
    let version = |first: &str, read_later: &str| {
        format!(
            r#"
            async function avisar(n: int): Promise<void> {{ "use step"; }}
            export async function pedir(a: int): Promise<string> {{
              "use workflow";
              await {first};
              return "fim" + {read_later};
            }}"#
        )
    };
    let (step, sleep) = (version("avisar(1)", "1"), version("sleep(1)", "a"));
    assert_incompatible(
        compare(&step, &sleep),
        &[
            "incompatível: Workflow `pedir`, ponto #0 (Step `avisar`)",
            "  - a espécie mudou: era o Step `avisar`, agora é um `sleep`",
            "  - `a: int` passou a ser Variável viva, e o Checkpoint antigo não a guarda",
        ],
    );
    assert_incompatible(
        compare(&sleep, &step),
        &[
            "incompatível: Workflow `pedir`, ponto #0 (`sleep`)",
            "  - a espécie mudou: era um `sleep`, agora é o Step `avisar`",
            "  - `a: int` deixou de ser Variável viva, e o Checkpoint antigo ainda a guarda",
        ],
    );
}

#[test]
fn workflow_e_ponto_removidos_sao_incompativeis_junto_com_o_resto() {
    let workflow = |name: &str, body: &str| {
        format!(
            r#"export async function {name}(a: int): Promise<int> {{ "use workflow"; {body} }}"#
        )
    };
    let step = r#"async function avisar(n: int): Promise<void> { "use step"; }"#;
    let old = [
        step,
        &workflow("cancelar", "await avisar(a); return 0;"),
        &workflow(
            "cobrar",
            "await sleep(1); await avisar(1); await sleep(2); return 0;",
        ),
        &workflow("mudar", "await sleep(1); return 0;"),
    ]
    .concat();
    // O último ponto de `cobrar` ainda está no fonte, mas nada chega a ele.
    let new = [
        step,
        &workflow("cobrar", "await sleep(1); return 0; await avisar(1);"),
        &workflow("mudar", "await sleep(1); return a;"),
    ]
    .concat();
    assert_incompatible(
        compare(&old, &new),
        &[
            "incompatível: Workflow `cancelar`",
            "  - não existe na versão nova",
            "incompatível: Workflow `cobrar`, ponto #1 (Step `avisar`)",
            "  - não existe na versão nova",
            "incompatível: Workflow `cobrar`, ponto #2 (`sleep`)",
            "  - não existe na versão nova",
            "incompatível: Workflow `mudar`, ponto #0 (`sleep`)",
            "  - `a: int` passou a ser Variável viva, e o Checkpoint antigo não a guarda",
        ],
    );
}

#[test]
fn o_que_so_existe_na_versao_nova_e_um_aviso_e_nao_impede_nada() {
    let old = r#"export async function cobrar(): Promise<int> {
        "use workflow"; await sleep(1); return 0;
    }"#;
    let new = r#"
        async function avisar(n: int): Promise<void> { "use step"; }
        export async function cobrar(): Promise<int> {
          "use workflow"; await sleep(1); await avisar(1); await sleep(2); return 0;
        }
        export async function estornar(): Promise<int> { "use workflow"; await sleep(1); return 0; }
    "#;
    let out = compare(old, new).expect_code(0);
    assert_eq!(
        out.stderr.lines().collect::<Vec<_>>(),
        [
            "aviso: Workflow `cobrar`, ponto #1 (Step `avisar`)",
            "  - só existe na versão nova",
            "aviso: Workflow `cobrar`, ponto #2 (`sleep`)",
            "  - só existe na versão nova",
            "aviso: Workflow `estornar`",
            "  - só existe na versão nova",
        ]
    );
    assert_eq!(
        out.stdout,
        "compatível: os Checkpoints da versão antiga retomam na nova \
         (Workflows conferidos: 1; Pontos de suspensão: 1)\n"
    );
}

#[test]
fn os_avisos_saem_tambem_quando_ha_incompatibilidade() {
    let version = |read_later: &str, extra: &str| {
        format!(
            r#"export async function pedir(a: int): Promise<int> {{
              "use workflow"; await sleep(1); {extra} return {read_later};
            }}"#
        )
    };
    let out = compare(&version("0", ""), &version("a", "await sleep(2);"));
    assert_incompatible(
        out,
        &[
            "aviso: Workflow `pedir`, ponto #1 (`sleep`)",
            "  - só existe na versão nova",
            "incompatível: Workflow `pedir`, ponto #0 (`sleep`)",
            "  - `a: int` passou a ser Variável viva, e o Checkpoint antigo não a guarda",
        ],
    );
}

/// O hash do ponto `id` da fatura trocado por um que não corresponde a nada.
fn with_other_hash(id: u32) -> TempPath {
    let hash = format!("sha256:{}", "0".repeat(64));
    edited(
        &format!("{COBRAR}/stackMaps/{id}/stackMapHash"),
        Some(json!(hash)),
    )
}

#[test]
fn hash_diferente_com_os_mesmos_campos_e_incompativel_e_diz_por_que() {
    let program = Snapshot::build(INVOICE);
    let other = with_other_hash(2);
    for args in [
        [&program.metadata(), &other.0],
        [&other.0, &program.metadata()],
    ] {
        assert_incompatible(
            compat(args),
            &[
                "incompatível: Workflow `cobrar`, ponto #2 (`sleep`)",
                "  - o `stackMapHash` mudou, mas os campos são os mesmos: um dos arquivos foi \
                 editado ou veio de outra versão do compilador; grave os dois de novo com `dormant build`",
            ],
        );
    }
}

#[test]
fn campos_diferentes_com_o_mesmo_hash_geram_aviso() {
    // O Runtime só compara o hash, e aceitaria o Checkpoint.
    let program = Snapshot::build(INVOICE);
    let other = edited(
        "/workflows/cobrar/stackMaps/2/vars/total",
        Some(json!("int")),
    );
    let out = compat([&program.metadata(), &other.0]).expect_code(0);
    assert_eq!(
        out.stderr.lines().collect::<Vec<_>>(),
        [
            "aviso: Workflow `cobrar`, ponto #2 (`sleep`)",
            "  - `total: int` passou a ser Variável viva, e o Checkpoint antigo não a guarda",
            "  - o `stackMapHash` é o mesmo, apesar das diferenças acima: um dos arquivos foi \
             editado; grave os dois de novo com `dormant build`",
        ]
    );
    assert!(out.stdout.starts_with("compatível"), "{}", out.stdout);
}
