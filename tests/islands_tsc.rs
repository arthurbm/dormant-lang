//! O modo `--islands` com o `tsc` de verdade: ele compila o arquivo misto sem
//! nenhuma alteração, e o módulo irmão importa o resultado (issue #16).
//!
//! Ignorado por padrão, porque depende de rede (`npx` baixa os pacotes). Para
//! rodar: `cargo test --test islands_tsc -- --ignored`.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use common::durable::{Executor, Finished, Run, crash_after_and_resume, crash_at_every_point};
use common::snapshot::{Snapshot, TempDir};

const MIXED: &str = "tests/fixtures/islands/store.ts";
const DIARY: &str = "cotar \"livro\", \"caneta\"\nreservar livro+caneta 45.50\navisar R-2\n";

/// Compila `source` com o `tsc`, com `outDir` igual a `out`.
fn tsc(source: &Path, out: &Path) -> Output {
    // Os tipos do Node vêm do cache do `npx`, ao lado do `tsc`.
    let script = r#"types="$(dirname "$(dirname "$(command -v tsc)")")/@types"
        exec tsc "$1" --outDir "$2" --typeRoots "$types" --types node \
          --strict --target es2022 --module nodenext --skipLibCheck"#;
    Command::new("npx")
        .args(["-y", "-p", "typescript", "-p", "@types/node", "-c"])
        .arg(format!(
            "sh -c '{script}' sh \"{}\" \"{}\"",
            source.display(),
            out.display()
        ))
        .output()
        .expect("não consegui rodar o npx; o Node está instalado?")
}

/// Um [`Snapshot`] cujos Steps escrevem num diário.
struct WithDiary<'a> {
    program: &'a Snapshot,
    diary: &'a Path,
}

impl Executor for WithDiary<'_> {
    fn command(&self, function: &str, args: &str, state: &Path) -> Command {
        let mut command = self.program.command(function, args, state);
        command.env("LOJA_DIARIO", self.diary);
        command
    }
}

#[test]
#[ignore = "depende de Node e de rede; rode com --ignored"]
fn o_arquivo_misto_compilado_pelo_tsc_cai_e_retoma() {
    // O fonte fica num projeto próprio: é o `package.json` dele que diz ao
    // `tsc` para gerar ESM.
    let project = TempDir::new("project");
    let source = project.0.join("store.ts");
    fs::copy(MIXED, &source).unwrap();
    fs::write(project.0.join("package.json"), "{ \"type\": \"module\" }").unwrap();

    let program = Snapshot::build_islands(&source);
    let ours = fs::read(program.module()).unwrap();
    let out = tsc(&source, program.dir());
    assert!(
        out.status.success(),
        "o tsc recusou o arquivo:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    // Os dois compiladores escreveram no mesmo diretório.
    assert!(program.dir().join("store.js").exists());
    assert_eq!(fs::read(program.module()).unwrap(), ours);

    let diary = project.0.join("diario.txt");
    let executor = WithDiary {
        program: &program,
        diary: &diary,
    };
    let args = r#"[["livro", "caneta"]]"#;
    let read_diary = || {
        let text = fs::read_to_string(&diary).unwrap();
        fs::remove_file(&diary).unwrap();
        text
    };
    for n in 1..=4 {
        let stdout = crash_after_and_resume(&executor, "comprar", args, n);
        assert_eq!(stdout, "\"R-2: 4550\"\n", "queda no ponto {n}");
        assert_eq!(read_diary(), DIARY, "queda no ponto {n}");
    }
    let outputs = crash_at_every_point(&executor, "comprar", args);
    assert_eq!(outputs.concat(), "\"R-2: 4550\"\n");
    assert_eq!(read_diary(), DIARY);

    // Queda entre o efeito e a gravação: o Step repete, como promete o "pelo
    // menos uma vez".
    let run = Run::new(&executor, "comprar", args);
    run.process(&["--crash-before", "1"]).expect_code(3);
    run.process(&[]).expect_code(0);
    let first = DIARY.lines().next().unwrap();
    assert_eq!(read_diary(), format!("{first}\n{DIARY}"));

    // Um erro lançado pelo TypeScript mantém o Step pendente.
    let run = Run::new(&executor, "comprar", r#"[["lápis"]]"#);
    let out: Finished = run.process(&[]).expect_code(1);
    assert!(
        out.stderr
            .contains("o Step `cotar` lançou um erro: Error: não há \"lápis\" no catálogo {1}"),
        "{}",
        out.stderr
    );
    let checkpoint = fs::read_to_string(&run.state.0).unwrap();
    assert!(checkpoint.contains("\"name\": \"cotar\""), "{checkpoint}");
}
