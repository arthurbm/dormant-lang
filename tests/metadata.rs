//! O Stack map de cada Ponto de suspensão, o `stackMapHash` e o Effect set, na
//! forma gravada em `<arquivo>.metadata.json` (issue #12).

mod semantic_support;

use std::fs;
use std::path::Path;

use dormant::codegen::{Metadata, WorkflowMetadata, metadata};
use dormant::opt::optimize;
use dormant::tac::{self, Local, Operand, TempId, Terminator};
use semantic_support::accepts;

fn metadata_of(source: &str) -> Metadata {
    let program = accepts(source);
    metadata(&program, &tac::lower(&program))
}

fn fixture(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(path);
    fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

/// Um Workflow `w` entre dois Steps: `ler(): int` e `usar(n: int): void`.
fn workflow(params: &str, body: &str) -> WorkflowMetadata {
    let source = format!(
        r#"async function ler(): Promise<int> {{ "use step"; return 1; }}
           async function usar(n: int): Promise<void> {{ "use step"; }}
           async function w({params}): Promise<int> {{ "use workflow"; {body} }}"#
    );
    metadata_of(&source).workflows.remove("w").unwrap()
}

/// `suspensionId`, o que se espera (o Step ou `sleep`) e o Stack map, como
/// `nome: tipo` separados por vírgula.
fn stack_maps(workflow: &WorkflowMetadata) -> Vec<(u32, String, String)> {
    let describe = |point: &dormant::codegen::StackMap| {
        let step = point.step.as_ref().map_or("sleep", |step| &step.name);
        let vars: Vec<_> = point
            .vars
            .iter()
            .map(|(name, ty)| format!("{name}: {ty}"))
            .collect();
        (point.suspension_id, step.to_string(), vars.join(", "))
    };
    workflow.stack_maps.iter().map(describe).collect()
}

#[track_caller]
fn assert_stack_maps(workflow: &WorkflowMetadata, expected: &[(u32, &str, &str)]) {
    let actual = stack_maps(workflow);
    let actual: Vec<_> = actual
        .iter()
        .map(|(id, step, vars)| (*id, step.as_str(), vars.as_str()))
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn stack_map_dos_sete_pontos_de_suspensao_da_fatura() {
    let metadata = metadata_of(&fixture("valid/invoice.ts"));
    assert_stack_maps(
        &metadata.workflows["cobrar"],
        &[
            (0, "buscarValor", "pedido: int"),
            (1, "emitirFatura", ""),
            (2, "sleep", "fatura: string"),
            (3, "consultarPagamento", "fatura: string"),
            (4, "enviarLembrete", "fatura: string"),
            (5, "sleep", "fatura: string"),
            (6, "consultarPagamento", ""),
        ],
    );
}

#[test]
fn homonimos_em_escopos_diferentes_nao_se_confundem_no_stack_map() {
    // Só o `x` de fora é lido depois da suspensão.
    let outer = workflow(
        "c: boolean",
        r#"const x = 1;
           if (c) { const x = "dentro"; const y = x + "!"; }
           await sleep(1);
           return x;"#,
    );
    assert_stack_maps(&outer, &[(0, "sleep", "x: int")]);

    // O `x` de dentro é lido depois da suspensão, mas é outra variável: o de
    // fora não sobrevive por causa dela.
    let inner = workflow(
        "c: boolean",
        r#"const x = 1;
           await usar(x);
           if (c) { const x = "dentro"; const y = x + "!"; }
           return 0;"#,
    );
    assert_stack_maps(&inner, &[(0, "usar", "c: boolean")]);

    // O homônimo de uma função também é só uma variável.
    let function = workflow("", "const ler = 2; await sleep(1); return ler;");
    assert_stack_maps(&function, &[(0, "sleep", "ler: int")]);
}

#[test]
fn o_stack_map_so_lista_variaveis_do_fonte_mesmo_com_temporarios_em_volta() {
    let w = workflow(
        "a: int, b: int, ok: boolean",
        "await usar((a + b) * 2);
         const r = await ler();
         await sleep((a - b) * 3);
         if (ok && r + a > b * 2 || !ok) { return -(a + r); }
         return r;",
    );
    assert_stack_maps(
        &w,
        &[
            (0, "usar", "a: int, b: int, ok: boolean"),
            (1, "ler", "a: int, b: int, ok: boolean"),
            (2, "sleep", "a: int, b: int, ok: boolean, r: int"),
        ],
    );
}

/// O cálculo do Stack map para com um pânico se encontrar um temporário vivo,
/// então basta percorrer os programas.
#[test]
fn nenhum_temporario_atravessa_um_ponto_de_suspensao_nos_programas_de_exemplo() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/semantic/valid");
    let mut points = 0;
    for entry in fs::read_dir(dir).unwrap() {
        let source = fs::read_to_string(entry.unwrap().path()).unwrap();
        let workflows = metadata_of(&source).workflows;
        points += workflows
            .values()
            .map(|w| w.stack_maps.len())
            .sum::<usize>();
    }
    assert!(points > 0);
}

#[test]
#[should_panic(expected = "atravessa um Ponto de suspensão")]
fn um_temporario_vivo_num_ponto_de_suspensao_e_defeito_do_compilador() {
    let program = accepts(
        r#"async function w(n: int): Promise<int> {
             "use workflow";
             await sleep(n * 2);
             return n;
           }"#,
    );
    let mut tac = tac::lower(&program);
    // Um passe de otimização errado: lê depois do `sleep` o temporário que
    // guardou a duração.
    let temp = Operand::Local(Local::Temp(TempId(0)));
    tac.workflows[0].cfg.blocks[1].terminator = Terminator::Return(Some(temp));
    metadata(&program, &tac);
}

#[test]
fn o_destino_do_step_fica_fora_do_checkpoint_mesmo_se_ja_tinha_um_valor() {
    let w = workflow("n: int", "n = await ler(); return n;");
    assert_stack_maps(&w, &[(0, "ler", "")]);
}

#[test]
fn as_variaveis_saem_em_ordem_alfabetica_com_os_tipos_do_fonte() {
    let w = workflow(
        "zeta: string[][], beta: float, alfa: boolean",
        "await sleep(1);
         if (alfa && beta > 1.5) { return 1; }
         const linha = zeta[0];
         const texto = linha[0] + \"!\";
         return 0;",
    );
    assert_stack_maps(
        &w,
        &[(0, "sleep", "alfa: boolean, beta: float, zeta: string[][]")],
    );
}

#[test]
fn um_ponto_inalcancavel_sai_do_stack_map_e_do_effect_set_refinado() {
    let w = workflow(
        "c: boolean",
        "await usar(1);
         if (c) { return 1; } else { return 2; }
         await sleep(1);
         const n = await ler();
         return n;",
    );
    assert_stack_maps(&w, &[(0, "usar", "c: boolean")]);
    assert_eq!(w.effect_set.conservative, ["usar", "ler"]);
    assert_eq!(w.effect_set.refined, ["usar"]);
}

#[test]
fn effect_set_segue_a_primeira_ocorrencia_sem_repetir() {
    let w = workflow(
        "",
        "await usar(1); const n = await ler(); await usar(n); return n;",
    );
    assert_eq!(w.effect_set.conservative, ["usar", "ler"]);
    assert_eq!(w.effect_set.refined, ["usar", "ler"]);
}

/// Os hashes foram calculados fora do compilador, com
/// `printf '%s' '<json canônico>' | sha256sum`. Se este teste falhar, os
/// Checkpoints gravados por versões anteriores deixam de ser retomáveis.
#[test]
fn stack_map_hash_e_o_sha256_do_json_canonico() {
    let metadata = metadata_of(&fixture("valid/invoice.ts"));
    let points = &metadata.workflows["cobrar"].stack_maps;
    // {"kind":"sleep","step":null,"vars":{"fatura":"string"}}
    assert_eq!(
        points[2].stack_map_hash,
        "sha256:315e063ccad3cb6f34d5b5dd14cd11a04bedc8af38c049d860985af027f92c2e"
    );
    // {"kind":"step","step":{"name":"consultarPagamento","params":["string"],
    //  "returnType":"boolean"},"vars":{"fatura":"string"}}, numa linha só.
    assert_eq!(
        points[3].stack_map_hash,
        "sha256:83e4ba8995a47f9e4b73ea91a2fc18c1b0e41ab54ca728a3bc81f578ceee2e1a"
    );
}

#[test]
fn o_hash_so_depende_do_proprio_ponto() {
    let version = |name| {
        let source = fixture(&format!("semantic/evolution/{name}.ts"));
        metadata_of(&source).workflows.remove("cobrar").unwrap()
    };
    let hashes = |workflow: &WorkflowMetadata| -> Vec<String> {
        let points = workflow.stack_maps.iter();
        points.map(|point| point.stack_map_hash.clone()).collect()
    };
    // Mudar uma conta entre dois pontos não muda o Stack map de nenhum.
    assert_eq!(
        hashes(&version("recompute-total/before")),
        hashes(&version("recompute-total/after"))
    );
    // `valor` passou a atravessar o `sleep`: só esse ponto muda.
    let (before, after) = (
        version("total-after-sleep/before"),
        version("total-after-sleep/after"),
    );
    assert_stack_maps(
        &before,
        &[
            (0, "buscarValor", "pedido: int"),
            (1, "sleep", "pedido: int, total: int"),
            (2, "enviarCobranca", ""),
        ],
    );
    assert_stack_maps(
        &after,
        &[
            (0, "buscarValor", "pedido: int"),
            (1, "sleep", "pedido: int, valor: int"),
            (2, "enviarCobranca", ""),
        ],
    );
    let (before, after) = (hashes(&before), hashes(&after));
    assert_eq!(before[0], after[0]);
    assert_ne!(before[1], after[1]);
    assert_eq!(before[2], after[2]);
}

#[test]
fn o_json_segue_o_esquema_canonico_e_pode_ser_lido_de_volta() {
    let metadata = metadata_of(
        r#"async function dividir(xs: float[], n: int): Promise<float> { "use step"; return 1; }
           async function w(xs: float[]): Promise<float> {
             "use workflow";
             const r = await dividir(xs, 2);
             await sleep(DIA);
             return r;
           }"#,
    );
    let hash = |index: usize| &metadata.workflows["w"].stack_maps[index].stack_map_hash;
    let expected = format!(
        r#"{{
  "workflows": {{
    "w": {{
      "effectSet": {{
        "conservative": [
          "dividir"
        ],
        "refined": [
          "dividir"
        ]
      }},
      "stackMaps": [
        {{
          "suspensionId": 0,
          "kind": "step",
          "step": {{
            "name": "dividir",
            "params": [
              "float[]",
              "int"
            ],
            "returnType": "float"
          }},
          "vars": {{}},
          "stackMapHash": "{}"
        }},
        {{
          "suspensionId": 1,
          "kind": "sleep",
          "step": null,
          "vars": {{
            "r": "float"
          }},
          "stackMapHash": "{}"
        }}
      ]
    }}
  }}
}}
"#,
        hash(0),
        hash(1)
    );
    let json = metadata.to_json();
    assert_eq!(json, expected);
    assert_eq!(serde_json::from_str::<Metadata>(&json).unwrap(), metadata);
}

/// Os metadados antes e depois das otimizações.
fn before_and_after(source: &str) -> [WorkflowMetadata; 2] {
    let program = accepts(source);
    let mut tac = tac::lower(&program);
    let before = metadata(&program, &tac);
    optimize(&mut tac);
    let after = metadata(&program, &tac);
    [before, after].map(|mut metadata| metadata.workflows.remove("w").unwrap())
}

#[test]
fn com_simular_ligado_o_step_inalcancavel_sai_do_effect_set_refinado() {
    let [before, after] = before_and_after(
        r#"async function buscarValor(pedido: int): Promise<int> { "use step"; return pedido; }
           async function enviarCobranca(pedido: int, valor: int): Promise<boolean> {
             "use step";
             return true;
           }
           async function w(pedido: int): Promise<string> {
             "use workflow";
             const SIMULAR = true;
             const valor = await buscarValor(pedido);
             if (SIMULAR) { return "simulado"; }
             const ok = await enviarCobranca(pedido, valor);
             if (ok) { return "cobrado"; }
             return "falhou";
           }"#,
    );
    let all = ["buscarValor", "enviarCobranca"];
    assert_eq!(before.effect_set.conservative, all);
    assert_eq!(before.effect_set.refined, all);
    assert_stack_maps(
        &before,
        &[
            (0, "buscarValor", "SIMULAR: boolean, pedido: int"),
            (1, "enviarCobranca", ""),
        ],
    );
    assert_eq!(after.effect_set.conservative, all);
    assert_eq!(after.effect_set.refined, ["buscarValor"]);
    assert_stack_maps(&after, &[(0, "buscarValor", "")]);
}

#[test]
fn o_checkpoint_encolhe_com_constantes_e_codigo_morto_e_nao_cresce_com_a_cse() {
    let [before, after] = before_and_after(
        r#"async function ler(n: int): Promise<int> { "use step"; return n; }
           async function w(a: int, b: int): Promise<int> {
             "use workflow";
             const taxa = 10;
             const soma = a + b;
             const lido = await ler(a + b);
             const nunca = lido * soma;
             return (a + b) * taxa;
           }"#,
    );
    assert_stack_maps(
        &before,
        &[(0, "ler", "a: int, b: int, soma: int, taxa: int")],
    );
    // `soma` tem o valor que o `return` recalcula, e mesmo assim não vai.
    assert_stack_maps(&after, &[(0, "ler", "a: int, b: int")]);
}
