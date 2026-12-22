//! O módulo gerado por `dormant build` visto de fora: a CLI dele e o seu uso
//! como módulo importado (issue #13).

mod common;

use std::fs;
use std::process::Command;

use common::durable::{Finished, TempPath};
use common::node::node;
use common::snapshot::{Snapshot, TempDir};

const INVOICE: &str = "tests/fixtures/valid/invoice.ts";

/// Roda o módulo com estes argumentos. `STATE` vira um caminho que não existe.
#[track_caller]
fn run(program: &Snapshot, args: &[&str]) -> (Finished, TempPath) {
    let state = TempPath::new("state");
    let path = state.0.to_str().unwrap().to_string();
    let args = args.iter().map(|arg| match *arg {
        "STATE" => path.as_str(),
        arg => arg,
    });
    let out = Finished::of(Command::new("node").arg(program.module()).args(args));
    (out, state)
}

/// O comando precisa ser recusado com 2, a mensagem e o uso, sem executar nada
/// nem criar o Checkpoint.
#[track_caller]
fn assert_usage_error(program: &Snapshot, args: &[&str], message: &str) {
    let (out, state) = run(program, args);
    let out = out.expect_code(2);
    assert_eq!(out.stdout, "", "{args:?}");
    assert!(out.stderr.contains(message), "{args:?}: {}", out.stderr);
    assert!(
        out.stderr
            .contains("uso: node invoice.js --fn <nome> --checkpoint <c.json>"),
        "{args:?}: {}",
        out.stderr
    );
    assert!(!state.0.exists(), "{args:?}");
}

#[test]
fn erros_de_uso_saem_com_2_e_dizem_o_motivo() {
    let program = Snapshot::build(INVOICE);
    let ok = ["--fn", "cobrar", "--args", "[42]", "--checkpoint", "STATE"];
    let with = |extra: &[&'static str]| [&ok[..], extra].concat();
    let n_error = "precisa ser um inteiro maior ou igual a 1";
    let scale_error = "`--time-scale` precisa ser um número maior que 0";
    let cases: &[(Vec<&str>, &str)] = &[
        (vec![], "falta `--fn`"),
        (vec!["--checkpoint", "STATE"], "falta `--fn`"),
        (vec!["--fn", "cobrar"], "falta `--checkpoint`"),
        (
            vec!["--checkpoint", "STATE", "--fn"],
            "falta o valor de `--fn`",
        ),
        (
            vec!["--fn", "--checkpoint", "STATE"],
            "falta o valor de `--fn`",
        ),
        (with(&["outro"]), "argumento inesperado: `outro`"),
        (with(&["--log", "x"]), "opção desconhecida: `--log`"),
        (with(&["--fn", "cobrar"]), "`--fn` repetida"),
        (with(&["--time-scale", "0"]), scale_error),
        (with(&["--time-scale", "-1"]), scale_error),
        (with(&["--time-scale", "NaN"]), scale_error),
        (with(&["--time-scale", "Infinity"]), scale_error),
        (with(&["--time-scale", "1e999"]), scale_error),
        (with(&["--time-scale", "0x10"]), scale_error),
        (with(&["--time-scale", ""]), scale_error),
        (with(&["--time-scale", " 2"]), scale_error),
        (with(&["--crash-after", "0"]), n_error),
        (with(&["--crash-after", "1.5"]), n_error),
        (with(&["--crash-after", "1e3"]), n_error),
        (with(&["--crash-before", "-1"]), n_error),
        (with(&["--crash-before", ""]), n_error),
        (
            with(&["--crash-after", "1", "--crash-before", "1"]),
            "`--crash-after` e `--crash-before` não podem ser usadas juntas",
        ),
        (
            vec!["--fn", "cobra", "--checkpoint", "STATE"],
            "não há um Workflow `cobra`",
        ),
        (
            vec!["--fn", "buscarValor", "--checkpoint", "STATE"],
            "não há um Workflow `buscarValor`",
        ),
        (
            vec!["--fn", "toString", "--checkpoint", "STATE"],
            "não há um Workflow `toString`",
        ),
    ];
    for (args, message) in cases {
        assert_usage_error(&program, args, message);
    }
}

#[test]
fn args_invalido_sai_com_2() {
    let program = Snapshot::build(INVOICE);
    let cases = [
        (Some("{"), "`--args` não é um array JSON"),
        (Some("42"), "`--args` não é um array JSON"),
        (Some(r#"{"0": 42}"#), "`--args` não é um array JSON"),
        // Sem `--args`, a lista é vazia.
        (None, "`cobrar` espera 1 argumento(s), e `--args` tem 0"),
        (
            Some("[1, 2]"),
            "`cobrar` espera 1 argumento(s), e `--args` tem 2",
        ),
        (
            Some(r#"["42"]"#),
            "argumento 1 (`pedido`): esperava int, veio uma string",
        ),
        (
            Some("[1.5]"),
            "argumento 1 (`pedido`): esperava int, veio um número fracionário",
        ),
    ];
    for (json, message) in cases {
        let mut args = vec!["--fn", "cobrar", "--checkpoint", "STATE"];
        args.extend(json.iter().flat_map(|json| ["--args", json]));
        assert_usage_error(&program, &args, message);
    }
}

#[test]
fn opcoes_em_qualquer_ordem_e_args_padrao() {
    let program = Snapshot::build_source(
        r#"export async function nada(): Promise<int> { "use workflow"; return 7; }"#,
    );
    let (out, _state) = run(
        &program,
        &[
            "--time-scale",
            "+1.5e0",
            "--checkpoint",
            "STATE",
            "--fn",
            "nada",
        ],
    );
    assert_eq!(out.expect_code(0).stdout, "7\n");
}

#[test]
fn o_caminho_do_modulo_pode_ter_espacos_acentos_e_link() {
    let dir = TempDir::new("com espaço é #1%");
    let source = dir.0.join("cobrança #2.ts");
    fs::copy(INVOICE, &source).unwrap();
    let program = Snapshot::build(&source);
    let link = dir.0.join("atalho.js");
    std::os::unix::fs::symlink(program.module(), &link).unwrap();
    let without_extension = program.module().with_extension("");
    for module in [program.module(), link, without_extension] {
        let state = TempPath::new("state");
        let mut command = Command::new("node");
        command
            .arg(&module)
            .args(["--fn", "cobrar", "--args", "[42]", "--crash-after", "1"])
            .arg("--checkpoint")
            .arg(&state.0);
        Finished::of(&mut command).expect_code(3);
        assert!(state.0.exists(), "{}", module.display());
    }
}

/// Um script que importa o módulo e o Runtime, com um armazenamento em
/// memória.
#[track_caller]
fn import(program: &Snapshot, script: &str) -> String {
    let script = format!(
        r#"
        import {{ $program }} from "file://{}";
        import {{ execute }} from "file://{}/dormant-runtime.js";
        const saved = [];
        const store = {{ load: () => saved.at(-1) ?? null, save: (text) => saved.push(text) }};
        {script}
        "#,
        program.module().display(),
        program.dir().display(),
    );
    let mut command = node();
    command.args(["--input-type=module", "--eval", &script]);
    Finished::of(&mut command).expect_code(0).stdout
}

#[test]
fn importar_o_modulo_nao_roda_a_cli() {
    let program = Snapshot::build(INVOICE);
    assert_eq!(import(&program, ""), "");
}

#[test]
fn quem_importa_executa_e_retoma_com_o_proprio_armazenamento() {
    let program = Snapshot::build(INVOICE);
    let stdout = import(
        &program,
        r#"
        const options = { workflow: "cobrar", args: "[42]", store, timeScale: 1e9 };
        const crash = { when: "after", n: 5 };
        await execute($program, { ...options, crash }).catch((err) => console.log(err.message));
        console.log(await execute($program, options), saved.length);
        "#,
    );
    assert_eq!(
        stdout,
        "queda simulada depois de gravar o Ponto de suspensão 5\n\
         Lembrete: a fatura fatura-42-4700 ainda não foi paga.\n\
         em atraso 8\n"
    );
}

/// O contrato entre o código gerado e o Runtime.
#[test]
fn a_maquina_de_estados_e_sincrona_e_devolve_uma_acao_por_vez() {
    let program = Snapshot::build(INVOICE);
    let stdout = import(
        &program,
        r#"
        const { run, startState, points } = $program.workflows.cobrar;
        const show = (action) => console.log(JSON.stringify(action));
        show(run(startState, { pedido: 42 }, undefined));
        show(run(points[0].state, { pedido: 42 }, 4200));
        show(run(points[1].state, {}, "fatura-paga"));
        show(run(points[2].state, { fatura: "fatura-paga" }, undefined));
        show(run(points[3].state, { fatura: "fatura-paga" }, true));
        "#,
    );
    assert_eq!(
        stdout,
        r#"{"kind":"step","suspensionId":0,"vars":{"pedido":42},"name":"buscarValor","args":[42]}
{"kind":"step","suspensionId":1,"vars":{},"name":"emitirFatura","args":[42,4700]}
{"kind":"sleep","suspensionId":2,"vars":{"fatura":"fatura-paga"},"durationMs":259200000}
{"kind":"step","suspensionId":3,"vars":{"fatura":"fatura-paga"},"name":"consultarPagamento","args":["fatura-paga"]}
{"kind":"done","result":"pago"}
"#
    );
}

/// Um Step que não vem do Dormant pode ser assíncrono e lançar qualquer coisa.
/// Aqui um Step do registro é trocado por um desses.
#[test]
fn step_que_lanca_um_erro_qualquer_mantem_o_pendente() {
    let program = Snapshot::build(INVOICE);
    let stdout = import(
        &program,
        r#"
        const options = { workflow: "cobrar", args: "[42]", store, timeScale: 1e9 };
        const original = $program.steps.emitirFatura.run;
        for (const thrown of [new Error("sem rede"), "texto", undefined]) {
          $program.steps.emitirFatura.run = async () => { throw thrown; };
          await execute($program, options).catch((err) => console.log(err.message.split("\n")[0]));
          console.log(saved.length, JSON.parse(saved.at(-1)).pending.name);
        }
        $program.steps.emitirFatura.run = async (...args) => original(...args);
        console.log(await execute($program, options));
        "#,
    );
    assert_eq!(
        stdout,
        "o Step `emitirFatura` lançou um erro: Error: sem rede\n\
         2 emitirFatura\n\
         o Step `emitirFatura` lançou um erro: texto\n\
         2 emitirFatura\n\
         o Step `emitirFatura` lançou um erro: undefined\n\
         2 emitirFatura\n\
         Lembrete: a fatura fatura-42-4700 ainda não foi paga.\n\
         em atraso\n"
    );
}

/// O Node só acrescenta o `.js` se não há um arquivo com o nome exato.
#[test]
fn um_script_com_o_nome_do_modulo_sem_extensao_nao_roda_a_cli() {
    let program = Snapshot::build(INVOICE);
    let script = program.module().with_extension("");
    fs::write(
        &script,
        "import \"./invoice.js\"; console.log(\"importado\");",
    )
    .unwrap();
    let state = TempPath::new("state");
    for args in [&[][..], &["--fn", "cobrar", "--args", "[42]"]] {
        let mut command = Command::new("node");
        command
            .arg(&script)
            .args(args)
            .arg("--checkpoint")
            .arg(&state.0);
        assert_eq!(
            Finished::of(&mut command).expect_code(0).stdout,
            "importado\n"
        );
        assert!(!state.0.exists());
    }
}

/// Em `node -e`, o `argv[1]` é um argumento de quem importa o módulo.
#[test]
fn importar_com_node_eval_nao_roda_a_cli() {
    let program = Snapshot::build(INVOICE);
    let module = program.module();
    let script = format!(
        "import \"file://{}\"; console.log(\"importado\");",
        module.display()
    );
    for arg in [module.to_str().unwrap(), &"1".repeat(300)] {
        for eval in ["-e", "--eval"] {
            let mut command = node();
            command.args(["--input-type=module", eval, &script, arg]);
            let out = Finished::of(&mut command).expect_code(0);
            assert_eq!(out.stdout, "importado\n");
        }
    }
}
