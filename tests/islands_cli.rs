//! O modo `--islands` pela CLI: `check`, `build` e o módulo irmão gerado
//! (issue #16).
//!
//! Aqui o módulo do usuário já está em JavaScript, como o `tsc` o deixaria. O
//! caminho com o `tsc` de verdade está em `tests/islands_tsc.rs`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::durable::Finished;
use common::snapshot::TempDir;

const MIXED: &str = "tests/fixtures/islands/loja.ts";

#[track_caller]
fn dormant(args: &[&str]) -> Finished {
    Finished::of(
        Command::new(env!("CARGO_BIN_EXE_dormant"))
            .args(args)
            .current_dir(env!("CARGO_MANIFEST_DIR")),
    )
}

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
    assert!(out.stderr.contains("loja.ts:"), "{}", out.stderr);
    let out = dormant(&["parse", MIXED]).expect_code(1);
    assert!(out.stderr.contains("loja.ts:"), "{}", out.stderr);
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
