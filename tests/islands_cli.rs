//! O modo `--islands` pela CLI: `check`, `build` e o módulo irmão gerado
//! (issue #16).
//!
//! Aqui o módulo do usuário já está em JavaScript, como o `tsc` o deixaria. O
//! caminho com o `tsc` de verdade está em `tests/islands_tsc.rs`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::cli::dormant;
use common::durable::{Executor, Finished, Run, TempPath, crash_at_every_point};
use common::snapshot::{Snapshot, TempDir};
use serde_json::{Value as Json, json};

const MIXED: &str = "tests/fixtures/islands/store.ts";

/// Um diretório com o arquivo `name` dentro, e o caminho dele.
fn source_file(name: &str, source: &str) -> (TempDir, PathBuf) {
    let dir = TempDir::new("islands");
    let path = dir.0.join(name);
    fs::write(&path, source).unwrap();
    (dir, path)
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn check_imprime_o_effect_set_em_qualquer_posicao_da_flag() {
    for args in [["check", "--islands", MIXED], ["check", MIXED, "--islands"]] {
        let out = dormant(&args).expect_code(0);
        assert_eq!(
            out.stdout,
            "comprar: cotar, reservar, avisar\nnada: (nenhum)\n"
        );
        assert_eq!(out.stderr, "");
    }
}

#[test]
fn sem_a_flag_o_arquivo_misto_continua_recusado() {
    let out = dormant(&["check", MIXED]).expect_code(1);
    assert!(out.stderr.contains("store.ts:"), "{}", out.stderr);
    let out = dormant(&["parse", MIXED]).expect_code(1);
    assert!(out.stderr.contains("store.ts:"), "{}", out.stderr);
}

#[test]
fn erros_do_check_dizem_o_lugar_e_saem_com_1() {
    let step = "export async function ler(x: int): Promise<int> { \"use step\"; return x; }\n";
    let workflow = |body: &str| {
        format!(
            "function livre(): number {{ return 1; }}\nconst LIMITE = 3;\n{step}async function w(): Promise<int> {{ \"use workflow\"; {body} }}\n"
        )
    };
    let cases = [
        (workflow("return livre();"), "função `w`: `livre`: "),
        (workflow("return LIMITE;"), "função `w`: `LIMITE`: "),
        (
            workflow("const x = await ler(\"a\"); return x;"),
            "função `w`: `ler`: ",
        ),
        (
            workflow("const x: string = await ler(1); return 1;"),
            "função `w`: `x`: ",
        ),
        (workflow("return 1"), "misto.ts:4:"),
        (
            step.replace("x: int", "x: number"),
            "função `ler`: `number`: tipo desconhecido",
        ),
        (
            step.replace("async ", ""),
            "função `ler`: `ler`: Step precisa ser `async`",
        ),
        (
            step.replace("export ", ""),
            "misto.ts:1:1: `ler`: um Step precisa ser exportado",
        ),
        (
            "const f = () => { \"use step\"; };".to_string(),
            "misto.ts:1:19: ",
        ),
        (step.repeat(2), "função declarada mais de uma vez"),
    ];
    for (source, message) in cases {
        let (_dir, path) = source_file("misto.ts", &source);
        let out = dormant(&["check", "--islands", text(&path)]).expect_code(1);
        assert_eq!(out.stdout, "");
        assert!(out.stderr.contains(message), "{message}\n{}", out.stderr);
    }

    // O nome existe no arquivo, e só o modo explica por que o Workflow não o vê.
    let (_dir, path) = source_file("misto.ts", &workflow("return livre();"));
    let out = dormant(&["check", "--islands", text(&path)]).expect_code(1);
    assert!(
        out.stderr
            .contains("um Workflow só enxerga os Steps, `sleep` e o resto do prelúdio"),
        "{}",
        out.stderr
    );
}

#[test]
fn erros_de_uso_saem_com_2() {
    for args in [
        &["check", "--islands"][..],
        &["check", "--islands", "--islands", MIXED],
        &["check", "--islands", MIXED, MIXED],
        &["check", "--outra", MIXED],
        &["check", "--islands", "tests/fixtures/nao-existe.ts"],
        &["build", "--islands", MIXED],
        &["parse", "--islands", MIXED],
    ] {
        let out = dormant(args).expect_code(2);
        for usage in [
            "uso: dormant parse <arquivo>",
            "     dormant check [--islands] <arquivo.ts>",
        ] {
            assert!(
                out.stderr.lines().any(|line| line == usage),
                "{args:?}: {}",
                out.stderr
            );
        }
    }
}

/// Os Steps que os testes da fronteira usam. O corpo que vale é o do módulo
/// JavaScript de cada teste.
const STEPS: &str = r#"
export async function inteiros(xs: int[]): Promise<int[]> { "use step"; return xs; }
export async function tabela(): Promise<string[][]> { "use step"; return []; }
export async function inteiro(): Promise<int> { "use step"; return 1; }
export async function real(): Promise<float> { "use step"; return 1; }
export async function logico(): Promise<boolean> { "use step"; return true; }
export async function nada(): Promise<void> { "use step"; }

export async function usarInteiros(xs: int[]): Promise<int[]> {
  "use workflow";
  const ys = await inteiros(xs);
  await sleep(1);
  const soma = xs[0] + ys[0];
  return [soma, xs[0], ys[0]];
}
export async function usarTabela(): Promise<string[][]> { "use workflow"; const x = await tabela(); return x; }
export async function usarInteiro(): Promise<int> { "use workflow"; const x = await inteiro(); return x; }
export async function usarReal(): Promise<float> { "use workflow"; const x = await real(); return x; }
export async function usarLogico(): Promise<boolean> { "use workflow"; const x = await logico(); return x; }
export async function usarNada(): Promise<void> { "use workflow"; const x = await nada(); return x; }
"#;

/// Compila `source` com `--islands` e põe `module` no lugar do módulo que o
/// `tsc` geraria.
#[track_caller]
fn sibling(source: &str, module: &str) -> Snapshot {
    let (_dir, path) = source_file("app.ts", source);
    let program = Snapshot::build_islands(&path);
    fs::write(program.dir().join("app.js"), module).unwrap();
    program
}

/// Um módulo com todos os Steps de [`STEPS`]; `name` devolve `value`.
fn steps_module(name: &str, value: &str) -> String {
    let names = ["inteiros", "tabela", "inteiro", "real", "logico", "nada"];
    let functions = names.map(|step| {
        let value = if step == name { value } else { "undefined" };
        format!("export async function {step}() {{ return {value}; }}\n")
    });
    functions.concat()
}

#[test]
fn build_grava_o_modulo_irmao_e_nao_o_do_tsc() {
    let program = Snapshot::build_islands(MIXED);
    let mut names: Vec<_> = fs::read_dir(program.dir())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "dormant-runtime.js",
            "package.json",
            "store.dormant.js",
            "store.metadata.json"
        ]
    );
    let module = fs::read_to_string(program.module()).unwrap();
    assert!(
        module.contains("import * as $user from \"./store.js\";\n"),
        "{module}"
    );
    assert!(
        module.contains(
            "    cotar: { run: $user.cotar, params: [\"string[]\"], returnType: \"int[]\", external: true },\n"
        ),
        "{module}"
    );
    let metadata: Json =
        serde_json::from_str(&fs::read_to_string(program.metadata()).unwrap()).unwrap();
    let buy = &metadata["workflows"]["comprar"];
    assert_eq!(
        buy["effectSet"]["refined"],
        json!(["cotar", "reservar", "avisar"])
    );
    assert_eq!(
        buy["stackMaps"][0]["step"],
        json!({ "name": "cotar", "params": ["string[]"], "returnType": "int[]" })
    );
    assert_eq!(
        buy["stackMaps"][1]["vars"],
        json!({ "nomes": "string[]", "total": "int" })
    );
}

#[test]
fn build_islands_otimiza_e_grava_o_tac() {
    let source = format!(
        "{STEPS}\nasync function w(): Promise<int> {{ \"use workflow\"; const S = true; \
         if (S) {{ return 2 * 3; }} const x = await inteiro(); return x; }}"
    );
    let (dir, path) = source_file("app.ts", &source);
    let out = dir.0.join("out");
    dormant(&[
        "build",
        text(&path),
        "--emit-tac",
        "-o",
        text(&out),
        "--islands",
    ])
    .expect_code(0);
    let tac = fs::read_to_string(out.join("app.tac")).unwrap();
    assert!(
        tac.contains("workflow w(): int\nL0:\n  goto L1\nL1:\n  return 6\n"),
        "{tac}"
    );
    let metadata: Json =
        serde_json::from_str(&fs::read_to_string(out.join("app.metadata.json")).unwrap()).unwrap();
    assert_eq!(
        metadata["workflows"]["w"]["effectSet"],
        json!({ "conservative": ["inteiro"], "refined": [] })
    );
}

/// O `tsc` com `outDir` igual a `<dir>` e o fonte ao lado: nada do usuário é
/// trocado, em qualquer ordem de compilação.
#[test]
fn build_islands_convive_com_o_projeto_do_usuario() {
    let (dir, path) = source_file("app.ts", STEPS);
    let user = [
        ("app.js", "export {};\n"),
        (
            "package.json",
            "{ \"name\": \"loja\", \"type\": \"module\" }",
        ),
        ("app.ts", STEPS),
    ];
    for (name, contents) in user {
        fs::write(dir.0.join(name), contents).unwrap();
    }
    for _ in 0..2 {
        dormant(&["build", "--islands", text(&path), "-o", text(&dir.0)]).expect_code(0);
        for (name, contents) in user {
            assert_eq!(fs::read_to_string(dir.0.join(name)).unwrap(), contents);
        }
    }
    assert!(dir.0.join("app.dormant.js").exists());

    fs::write(dir.0.join("package.json"), "{}").unwrap();
    fs::remove_file(dir.0.join("app.dormant.js")).unwrap();
    let out = dormant(&["build", "--islands", text(&path), "-o", text(&dir.0)]).expect_code(2);
    assert!(
        out.stderr.contains("não tem \"type\": \"module\""),
        "{}",
        out.stderr
    );
    assert!(!dir.0.join("app.dormant.js").exists());
}

#[test]
fn build_islands_recusa_nomes_que_colidem() {
    // O `tsc` geraria um `dormant-runtime.js` em cima do Runtime.
    let (dir, path) = source_file("dormant-runtime.ts", STEPS);
    let out_dir = dir.0.join("out");
    let out = dormant(&["build", "--islands", text(&path), "-o", text(&out_dir)]).expect_code(2);
    assert!(
        out.stderr.contains("é o nome do arquivo do Runtime"),
        "{}",
        out.stderr
    );
    assert!(!out_dir.exists());

    // O fonte é o próprio arquivo que seria gravado.
    let (dir, path) = source_file("app.dormant.js", STEPS);
    let link = dir.0.join("app.ts");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    let out = dormant(&["build", "--islands", text(&link), "-o", text(&dir.0)]).expect_code(2);
    assert!(
        out.stderr.contains("gravar `app.dormant.js`") && out.stderr.contains("o próprio fonte"),
        "{}",
        out.stderr
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), STEPS);
}

#[test]
fn o_nome_do_arquivo_pode_ter_caracteres_de_url() {
    let name = "é #1? 50%25 \"a\"\tb";
    let (_dir, path) = source_file(&format!("{name}.ts"), STEPS);
    let program = Snapshot::build_islands(&path);
    let user = program.dir().join(format!("{name}.js"));
    fs::write(user, steps_module("inteiro", "7")).unwrap();
    let run = Run::new(&program, "usarInteiro", "[]");
    assert_eq!(run.process(&[]).expect_code(0).stdout, "7\n");
}

/// O arquivo misto inteiro, com o que o `tsc` geraria escrito à mão.
#[test]
fn o_arquivo_misto_cai_e_retoma_em_cada_ponto() {
    let program = Snapshot::build_islands(MIXED);
    let diary = TempPath::new("diary");
    let user = format!(
        r#"import {{ appendFileSync }} from "node:fs";
        const log = (text) => appendFileSync({}, text + "\n");
        export async function cotar(nomes) {{ log("cotar"); nomes.length = 0; return [4200, 350]; }}
        export async function reservar(nomes, valor) {{ log(`reservar ${{nomes}} ${{valor}}`); return "R-" + nomes.length; }}
        export async function avisar(reserva) {{ log("avisar " + reserva); }}"#,
        serde_json::to_string(&diary.0).unwrap()
    );
    fs::write(program.dir().join("store.js"), user).unwrap();

    let outputs = crash_at_every_point(&program, "comprar", r#"[["livro", "caneta"]]"#);
    assert_eq!(outputs, ["", "", "", "", "\"R-2: 4550\"\n"]);
    assert_eq!(
        fs::read_to_string(&diary.0).unwrap(),
        "cotar\nreservar livro,caneta 45.5\navisar R-2\n",
        "cada Step roda uma vez"
    );
}

#[test]
fn a_fronteira_recusa_o_que_nao_e_do_tipo_declarado() {
    let cases = [
        ("inteiro", "1.5", "int`: esperava int, veio 1.5"),
        ("inteiro", "NaN", "int`: esperava int, veio NaN"),
        ("inteiro", "-Infinity", "int`: esperava int, veio -Infinity"),
        ("inteiro", "'1'", "int`: esperava int, veio '1'"),
        ("inteiro", "1n", "int`: esperava int, veio 1n"),
        ("inteiro", "undefined", "int`: esperava int, veio undefined"),
        ("inteiro", "null", "int`: esperava int, veio null"),
        (
            "inteiro",
            "new Number(1)",
            "int`: esperava int, veio [Number: 1]",
        ),
        ("inteiro", "[1]", "int`: esperava int, veio [ 1 ]"),
        ("real", "'x'", "float`: esperava float, veio 'x'"),
        ("logico", "0", "boolean`: esperava boolean, veio 0"),
        ("inteiros", "1", "int[]`: esperava int[], veio 1"),
        (
            "inteiros",
            "{ length: 0 }",
            "int[]`: esperava int[], veio { length: 0 }",
        ),
        (
            "inteiros",
            "new Set([1])",
            "int[]`: esperava int[], veio Set(1) { 1 }",
        ),
        (
            "inteiros",
            "[1, 2, 'a']",
            "int[]`: em [2]: esperava int, veio 'a'",
        ),
        (
            "inteiros",
            "[1, , 3]",
            "int[]`: em [1]: esperava int, veio um buraco",
        ),
        (
            "inteiros",
            "[1, [2]]",
            "int[]`: em [1]: esperava int, veio [ 2 ]",
        ),
        (
            "tabela",
            "[['a'], ['b', { nome: 'c' }]]",
            "string[][]`: em [1][1]: esperava string, veio { nome: 'c' }",
        ),
        (
            "tabela",
            "[['a\\uD800']]",
            "string[][]`: em [0][0]: esperava string, veio 'a\\ud800'",
        ),
    ];
    for (step, value, message) in cases {
        let program = sibling(STEPS, &steps_module(step, value));
        let workflow = format!("usar{}{}", step[..1].to_uppercase(), &step[1..]);
        let args = if step == "inteiros" { "[[1]]" } else { "[]" };
        let run = Run::new(&program, &workflow, args);
        let out = run.process(&[]).expect_code(1);
        assert_eq!(out.stdout, "");
        let expected = format!(
            "app.dormant.js: o Step `{step}` devolveu um valor fora do tipo declarado, `{message}\n"
        );
        assert_eq!(out.stderr, expected, "{step}: {value}");
        let checkpoint: Json =
            serde_json::from_str(&fs::read_to_string(&run.state.0).unwrap()).unwrap();
        assert_eq!(checkpoint["pending"]["name"], *step, "{value}");
        assert_eq!(checkpoint["suspensionId"], 0);

        // Corrigido o Step, a mesma execução continua.
        let good = match step {
            "inteiro" | "real" => "2",
            "logico" => "true",
            "inteiros" => "[2]",
            _ => "[['ok']]",
        };
        fs::write(program.dir().join("app.js"), steps_module(step, good)).unwrap();
        run.process(&[]).expect_code(0);
    }
}

#[test]
fn a_fronteira_aceita_os_valores_do_tipo_declarado() {
    let cases = [
        ("inteiro", "-3", "-3"),
        ("inteiro", "2 ** 60", "1152921504606847000"),
        ("real", "1", "1"),
        ("real", "NaN", r#"{"$dormant":"NaN"}"#),
        ("real", "-0", r#"{"$dormant":"-0"}"#),
        ("logico", "false", "false"),
        ("tabela", "[[], ['é 🐉']]", r#"[[],["é 🐉"]]"#),
        // Em TypeScript, `void` diz que o valor não interessa a quem chama.
        ("nada", "undefined", r#"{"$dormant":"void"}"#),
        ("nada", "{ status: 200 }", r#"{"$dormant":"void"}"#),
    ];
    for (step, value, stdout) in cases {
        let program = sibling(STEPS, &steps_module(step, value));
        let workflow = format!("usar{}{}", step[..1].to_uppercase(), &step[1..]);
        let out = Run::new(&program, &workflow, "[]")
            .process(&[])
            .expect_code(0);
        assert_eq!(out.stdout, format!("{stdout}\n"), "{step}: {value}");
    }
}

/// O Step guarda e altera a lista que recebeu e a que devolveu, antes e depois
/// de responder. O Workflow e o Checkpoint não podem ver nada disso.
#[test]
fn listas_nao_sao_compartilhadas_com_o_step() {
    let module = steps_module("", "").replace(
        "export async function inteiros() { return undefined; }",
        "export async function inteiros(xs) {
           const ys = [xs[0] * 10];
           xs[0] = 999;
           const spoil = () => { xs[0] = 'x'; ys[0] = 'y'; ys.push(1.5); };
           queueMicrotask(() => queueMicrotask(() => queueMicrotask(() => queueMicrotask(spoil))));
           setTimeout(spoil, 0);
           return ys;
         }",
    );
    let program = sibling(STEPS, &module);
    let run = Run::new(&program, "usarInteiros", "[[7]]");
    // Devagar o bastante para o `setTimeout` do Step rodar durante o `sleep`.
    let mut command = run.command(&["--crash-after", "2", "--time-scale", "0.02"]);
    Finished::of(&mut command).expect_code(3);
    let checkpoint: Json =
        serde_json::from_str(&fs::read_to_string(&run.state.0).unwrap()).unwrap();
    assert_eq!(checkpoint["vars"], json!({ "xs": [7], "ys": [70] }));
    assert_eq!(run.process(&[]).expect_code(0).stdout, "[77,7,70]\n");

    let whole = Run::new(&program, "usarInteiros", "[[7]]");
    let mut command = whole.command(&["--time-scale", "0.02"]);
    assert_eq!(
        Finished::of(&mut command).expect_code(0).stdout,
        "[77,7,70]\n"
    );
}

#[test]
fn um_step_externo_pode_lancar_qualquer_coisa() {
    for (thrown, message) in [
        ("new TypeError('sem rede')", "TypeError: sem rede"),
        ("'texto'", "texto"),
        ("undefined", "undefined"),
        ("Symbol('s')", "Symbol(s)"),
        ("Object.create(null)", "[Object: null prototype] {}"),
        ("{ codigo: 7 }", "{ codigo: 7 }"),
    ] {
        let module = steps_module("inteiro", &format!("(() => {{ throw {thrown}; }})()"));
        let program = sibling(STEPS, &module);
        let run = Run::new(&program, "usarInteiro", "[]");
        let out = run.process(&[]).expect_code(1);
        let expected = format!("app.dormant.js: o Step `inteiro` lançou um erro: {message}");
        assert_eq!(out.stderr.lines().next(), Some(expected.as_str()));
        assert!(
            fs::read_to_string(&run.state.0)
                .unwrap()
                .contains("\"pending\"")
        );
    }
}

/// O módulo do `tsc` pode ser de antes de o Step existir.
#[test]
fn modulo_do_tsc_sem_o_step_e_recusado_antes_de_comecar() {
    let module = steps_module("", "").replace("export async function real", "async function real");
    let program = sibling(STEPS, &module);
    let run = Run::new(&program, "usarInteiro", "[]");
    let out = run.process(&[]).expect_code(1);
    assert!(
        out.stderr
            .contains("o módulo do `tsc` não exporta o Step `real`"),
        "{}",
        out.stderr
    );
    assert!(!run.state.0.exists());
}

/// O módulo do `tsc` só faz falta para quem ainda vai chamar um Step.
#[test]
fn uma_execucao_concluida_reabre_sem_os_steps() {
    let program = sibling(STEPS, &steps_module("inteiro", "7"));
    let done = Run::new(&program, "usarInteiro", "[]");
    done.process(&[]).expect_code(0);
    let stopped = Run::new(&program, "usarInteiro", "[]");
    stopped.process(&["--crash-after", "1"]).expect_code(3);
    let pending = fs::read_to_string(&stopped.state.0).unwrap();

    fs::write(program.dir().join("app.js"), "export {};\n").unwrap();
    assert_eq!(done.process(&[]).expect_code(0).stdout, "7\n");
    let out = stopped.process(&[]).expect_code(1);
    assert!(
        out.stderr.contains("o módulo do `tsc` não exporta o Step"),
        "{}",
        out.stderr
    );
    assert_eq!(fs::read_to_string(&stopped.state.0).unwrap(), pending);
}

/// Sem nada em andamento, o Node desiste de uma Promise pendente e sai com 13.
#[test]
fn um_step_que_nunca_termina_sai_com_1_e_continua_pendente() {
    let program = sibling(STEPS, &steps_module("inteiro", "new Promise(() => {})"));
    let run = Run::new(&program, "usarInteiro", "[]");
    let out = run.process(&[]).expect_code(1);
    assert_eq!(out.stdout, "");
    let expected = "app.dormant.js: o Step `inteiro` não terminou: ";
    assert!(out.stderr.starts_with(expected), "{}", out.stderr);
    assert_eq!(out.stderr.lines().count(), 1, "{}", out.stderr);
    let checkpoint: Json =
        serde_json::from_str(&fs::read_to_string(&run.state.0).unwrap()).unwrap();
    assert_eq!(checkpoint["pending"]["name"], "inteiro");

    // Um Step só demorado não é confundido com um parado.
    let slow = "new Promise((resolve) => setTimeout(resolve, 50, 7))";
    fs::write(program.dir().join("app.js"), steps_module("inteiro", slow)).unwrap();
    assert_eq!(run.process(&[]).expect_code(0).stdout, "7\n");
}

/// O módulo do usuário pode trocar o diretório do processo, ao ser carregado
/// ou num Step. O Checkpoint continua no caminho pedido, e o Step não repete.
#[test]
fn trocar_de_diretorio_nao_muda_o_checkpoint_de_lugar() {
    let step = |before: &str, inside: &str| {
        format!(
            "{before} export async function mover() {{ console.log('efeito'); {inside} return 42; }}"
        )
    };
    let chdir = "process.chdir('outro');";
    for module in [step("", chdir), step(chdir, "")] {
        let program = sibling(
            "export async function mover(): Promise<int> { \"use step\"; return 1; }
             export async function w(): Promise<int> { \"use workflow\"; const x = await mover(); return x; }",
            &module,
        );
        let dir = TempDir::new("cwd");
        fs::create_dir(dir.0.join("outro")).unwrap();
        let other = dir.0.join("outro/c.json");
        fs::write(&other, "do usuário").unwrap();
        let mut outputs = Vec::new();
        for _ in 0..2 {
            let mut command = program.command("w", "[]", Path::new("c.json"));
            let out = Finished::of(command.current_dir(&dir.0)).expect_code(0);
            outputs.push(out.stdout);
        }
        assert_eq!(outputs, ["efeito\n42\n", "42\n"], "{module}");
        assert_eq!(fs::read_to_string(&other).unwrap(), "do usuário");
    }
}

#[test]
fn a_lista_de_um_step_e_lida_pela_posicao() {
    let source = "export async function ler(): Promise<int[]> { \"use step\"; return [1]; }
         export async function vazios(): Promise<void[]> { \"use step\"; return []; }
         export async function w(): Promise<int> { \"use workflow\"; const xs = await ler(); return xs[0]; }
         export async function v(): Promise<int> { \"use workflow\"; const xs = await vazios(); return 1; }";
    let program = sibling(
        source,
        "export async function ler() {
           const xs = [1, 2];
           xs[Symbol.iterator] = () => [9].values();
           return xs;
         }
         export async function vazios() { return [undefined, , undefined]; }",
    );
    assert_eq!(crash_at_every_point(&program, "w", "[]"), ["", "1\n"]);
    let out = Run::new(&program, "v", "[]").process(&[]).expect_code(1);
    assert!(
        out.stderr.contains("em [1]: esperava void, veio um buraco"),
        "{}",
        out.stderr
    );
}
