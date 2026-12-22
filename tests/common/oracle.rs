//! O oráculo dos testes diferenciais: roda um programa Dormant como
//! TypeScript comum, sem o compilador nem durabilidade.
//!
//! O Node (>= 22.18) apaga as anotações de tipo do fonte (*type stripping*) e
//! o executa com `runtime/prelude.js`. O interpretador e o JavaScript
//! compilado têm que produzir o mesmo `stdout`, byte a byte.
//!
//! Fora do oráculo ficam `%` por zero e índice fora dos limites: o Dormant os
//! define como erro, e o JavaScript devolve `NaN` e `undefined`.

use std::io::Write;
use std::path::Path;
use std::process::Stdio;

use dormant::ast::Type;

use super::node::{assert_success, node};

/// A escala de tempo do oráculo: um ano de `sleep` leva cerca de 30 ms.
pub const TIME_SCALE: &str = "1000000000";

/// O que uma execução do oráculo imprimiu.
#[derive(Debug, PartialEq, Eq)]
pub struct OracleRun {
    /// Tudo: as linhas de `console.log` e, na última, o retorno no codec JSON.
    pub stdout: String,
}

impl OracleRun {
    /// Só o que o programa imprimiu com `console.log`.
    pub fn console(&self) -> &str {
        self.split().0
    }

    /// O valor de retorno, no codec JSON.
    pub fn result(&self) -> &str {
        self.split().1
    }

    fn split(&self) -> (&str, &str) {
        let text = self.stdout.strip_suffix('\n').expect("saída sem retorno");
        text.split_at(text.rfind('\n').map_or(0, |end| end + 1))
    }
}

/// Roda a função `function` do arquivo `path` (relativo à raiz do
/// repositório, ou absoluto). `args` é um array JSON posicional, no mesmo
/// formato de `--args`. A função pode ser Workflow, Step ou auxiliar, com ou
/// sem `export`.
#[track_caller]
pub fn run_oracle(path: impl AsRef<Path>, function: &str, args: &str) -> OracleRun {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("não consegui ler {}: {err}", path.display()));
    run_oracle_source(&source, function, args)
}

/// Como [`run_oracle`], com o texto do programa.
#[track_caller]
pub fn run_oracle_source(source: &str, function: &str, args: &str) -> OracleRun {
    // Só os tipos dos parâmetros vêm do parser do Dormant, para o codec
    // validar `args`. Quem executa o programa é o Node, a partir do texto.
    let program =
        dormant::parse_program(source).unwrap_or_else(|err| panic!("programa inválido: {err}"));
    let declaration = program
        .functions
        .iter()
        .find(|declared| declared.name == function)
        .unwrap_or_else(|| panic!("a função `{function}` não existe no programa"));
    let types: Vec<String> = declaration
        .params
        .iter()
        .map(|param| type_text(&param.ty))
        .collect();

    // A chamada vai no fim do próprio módulo, para alcançar funções sem
    // `export`. O `$` não existe em nomes do Dormant, então não há colisão.
    let module = format!(
        "{source}\n\
         import {{ runOracle as $runOracle }} from \"./tests/common/oracle.mjs\";\n\
         await $runOracle({function}, {}, {});\n",
        serde_json::to_string(&types).unwrap(),
        serde_json::to_string(args).unwrap(),
    );

    let mut child = node()
        .args(["--import", "./runtime/prelude.js"])
        .args(["--input-type=module-typescript", "-"])
        .env("DORMANT_TIME_SCALE", TIME_SCALE)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("não consegui rodar o node; o Node >= 22.18 está instalado?");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(module.as_bytes())
        .expect("o node fechou a entrada antes de ler o programa");
    let output = child.wait_with_output().unwrap();
    assert_success(&output);
    OracleRun {
        stdout: String::from_utf8(output.stdout).expect("stdout em UTF-8"),
    }
}

/// O tipo escrito como no fonte, a forma que `runtime/value.js` recebe.
fn type_text(ty: &Type) -> String {
    match ty {
        Type::Named { name, dims } => format!("{name}{}", "[]".repeat(*dims)),
        Type::Promise(inner) => format!("Promise<{}>", type_text(inner)),
    }
}
