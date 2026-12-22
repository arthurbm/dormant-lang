//! Os três executores: o mesmo programa, como TypeScript comum no Node (o
//! oráculo), no interpretador (`dormant run`, com Replay) e compilado
//! (`dormant build`, com Snapshot), imprime e devolve a mesma coisa, byte a
//! byte (issues #11 e #13).

mod common;

use common::durable::{CRASHED, Run, TempPath, crash_after_and_resume, crash_at_every_point};
use common::oracle::run_oracle;
use common::snapshot::executors;

const INVOICE: &str = "tests/fixtures/valid/invoice.ts";

/// Uma execução sem quedas precisa imprimir o mesmo que o oráculo, e outra que
/// cai em todos os Pontos de suspensão, também.
#[track_caller]
fn assert_same_as_oracle(path: &str, function: &str, args: &str) {
    let expected = run_oracle(path, function, args).stdout;
    for (strategy, executor) in executors(path) {
        let run = Run::new(&*executor, function, args)
            .process(&[])
            .expect_code(0);
        assert_eq!(run.stdout, expected, "{strategy}: {path} {function} {args}");
        assert_eq!(run.stderr, "", "{strategy}: {path} {function} {args}");
        let outputs = crash_at_every_point(&*executor, function, args);
        assert_eq!(outputs.concat(), expected, "{strategy}: quedas em {path}");
    }
}

#[test]
fn fatura_sem_quedas_imprime_o_mesmo_que_o_oraculo() {
    assert_same_as_oracle(INVOICE, "cobrar", "[42]");
}

/// Como [`assert_same_as_oracle`], com um programa escrito no teste.
#[track_caller]
fn assert_source_same_as_oracle(source: &str, function: &str, args: &str) {
    let file = TempPath::with("program", source);
    assert_same_as_oracle(file.0.to_str().unwrap(), function, args);
}

#[test]
fn workflows_dos_fixtures_imprimem_o_mesmo_que_o_oraculo() {
    let semantic = "tests/fixtures/semantic";
    let cases = [
        (INVOICE, "cobrar", "[0]"),
        ("valid/numbers.ts", "avaliar", r#"["Ana \"Lu\" 🐉", 3]"#),
        ("valid/numbers.ts", "avaliar", r#"["", -7]"#),
        ("valid/purity.ts", "calcular", "[8]"),
        ("valid/purity.ts", "esperar", "[]"),
        ("evolution/total-after-sleep/before.ts", "cobrar", "[42]"),
        ("evolution/total-after-sleep/after.ts", "cobrar", "[-42]"),
    ];
    for (path, function, args) in cases {
        let path = if path == INVOICE {
            path.to_string()
        } else {
            format!("{semantic}/{path}")
        };
        assert_same_as_oracle(&path, function, args);
    }
}

#[test]
fn numeros_nos_limites_do_f64() {
    assert_source_same_as_oracle(
        r#"
        async function mostrar(rotulo: string, xs: float[]): Promise<void> {
          "use step";
          console.log(rotulo, xs);
        }
        export async function numeros(grande: int, zero: float): Promise<float[]> {
          "use workflow";
          const nan = zero / zero;
          await mostrar("inteiros", [grande * grande, 9007199254740993, 0 * -1, -7 % 3, 7 % -3]);
          await mostrar("idiv", [idiv(7, 2), idiv(-7, 2), idiv(1, -2), idiv(grande * grande, 3)]);
          await mostrar("float", [1 / 3, 0.1 + 0.2, 1 / zero, -1 / zero, nan, -5.5 % 2, 1000000000000000000000.0, 0.0000001]);
          let iguais = "";
          if (nan === nan) { iguais = "NaN igual"; }
          if (zero === -zero) { iguais = iguais + "zeros iguais"; }
          if (nan !== nan) { iguais = iguais + ", NaN diferente"; }
          if (nan < 1 || nan >= 1) { iguais = iguais + ", NaN ordenado"; }
          await mostrar(iguais + " " + -zero + " " + nan + " " + 1 / zero, []);
          return [nan, -zero, 1 / zero, grande * grande];
        }
        "#,
        "numeros",
        "[4000000000, 0]",
    );
}

#[test]
fn controle_de_fluxo_escopos_e_chamadas() {
    assert_source_same_as_oracle(
        r#"
        function avisar(texto: string, valor: boolean): boolean {
          console.log("avaliou " + texto, valor);
          return valor;
        }
        function logicos(): void {
          console.log(avisar("a", false) && avisar("b", true));
          console.log(avisar("c", true) || avisar("d", true));
          console.log(avisar("e", true) && avisar("f", false) || !avisar("g", false));
        }
        function numero(n: int): int {
          console.log("operando", n);
          return n;
        }
        function procurar(tabela: int[][], alvo: int): string {
          let i = 0;
          while (true) {
            let j = 0;
            while (j < 2) {
              if (tabela[i][j] === alvo) {
                return "achei em " + i + "," + j;
              } else if (tabela[i][j] > 100) {
                return "passou";
              }
              j = j + 1;
            }
            i = i + 1;
          }
        }
        function sombra(x: int): string {
          let texto = "" + x;
          if (x > 0) {
            const x = "de dentro";
            texto = texto + " " + x;
          }
          return texto + " " + x;
        }
        function par(n: int): boolean {
          if (n === 0) { return true; }
          return impar(n - 1);
        }
        function impar(n: int): boolean {
          if (n === 0) { return false; }
          return par(n - 1);
        }
        async function tudo(tabela: int[][]): Promise<string[]> {
          "use step";
          logicos();
          console.log(numero(1) - numero(2) * numero(3), [numero(4), numero(5)][numero(1)]);
          console.log(par(101), logicos(), ["a\n\"b\"", "é 🐉"], [[""], []], "%s %d");
          console.log();
          return [procurar(tabela, 4), procurar(tabela, 7), sombra(3), "" + true + 1.5 + "x"];
        }
        export async function fluxo(tabela: int[][]): Promise<string> {
          "use workflow";
          const partes = await tudo(tabela);
          let i = 0;
          let junto = "";
          while (i < 4) {
            const parte = partes[i];
            junto = junto + parte + ";";
            i = i + 1;
          }
          return junto;
        }
        "#,
        "fluxo",
        "[[[1, 2], [3, 4], [500, 6]]]",
    );
}

/// Quantos Pontos de suspensão `cobrar(42)` atinge na fatura.
const INVOICE_POINTS: usize = 7;

#[test]
fn queda_e_retomada_em_cada_ponto_da_fatura_imprimem_o_mesmo_que_o_oraculo() {
    let expected = run_oracle(INVOICE, "cobrar", "[42]").stdout;
    for (strategy, executor) in executors(INVOICE) {
        for n in 1..=INVOICE_POINTS {
            let stdout = crash_after_and_resume(&*executor, "cobrar", "[42]", n);
            assert_eq!(stdout, expected, "{strategy}: queda depois do ponto {n}");
        }
    }
}

#[test]
fn queda_em_todos_os_pontos_da_mesma_execucao_imprime_o_mesmo_que_o_oraculo() {
    let cases = [
        (INVOICE, "[42]", INVOICE_POINTS),
        (
            "tests/fixtures/semantic/evolution/total-after-sleep/before.ts",
            "[42]",
            3,
        ),
    ];
    for (path, args, points) in cases {
        let expected = run_oracle(path, "cobrar", args).stdout;
        for (strategy, executor) in executors(path) {
            let outputs = crash_at_every_point(&*executor, "cobrar", args);
            assert_eq!(outputs.len(), points + 1, "{strategy}: {path}");
            assert_eq!(outputs.concat(), expected, "{strategy}: {path}");
        }
    }
}

#[test]
fn queda_antes_de_registrar_o_step_repete_o_efeito() {
    // O lembrete é o 5º ponto: ele roda, a queda vem antes do registro, e a
    // retomada não tem como saber que ele já rodou (*at-least-once*).
    let oracle = run_oracle(INVOICE, "cobrar", "[42]");
    for (strategy, executor) in executors(INVOICE) {
        let run = Run::new(&*executor, "cobrar", "[42]");
        let crashed = run.process(&["--crash-before", "5"]).expect_code(CRASHED);
        let resumed = run.process(&[]).expect_code(0);
        assert_eq!(crashed.stdout, oracle.console(), "{strategy}");
        assert_eq!(resumed.stdout, oracle.stdout, "{strategy}");
    }
}

#[test]
fn nomes_repetidos_ou_iguais_aos_do_javascript_nao_se_confundem() {
    let source = r#"
        function dobro(n: int): int { return n * 2; }
        function Math(state: int): int { return state + 1; }
        async function ler(n: int): Promise<int> { "use step"; return n + 1; }
        async function __proto__(vars: int): Promise<int> { "use step"; return vars * 10; }
        export async function toString(undefined: int, __proto__: int): Promise<string> {
          "use workflow";
          let x = 1;
          if (undefined > 0) {
            const x = 10;
            const dobro = x + 5;
            __proto__ = __proto__ + dobro;
          }
          if (undefined > 1) {
            const x = "irmão";
            NaN(x);
          }
          const Infinity = await ler(x);
          x = x + dobro(Infinity);
          const Object = await ler(__proto__);
          await sleep(1);
          const rt = Math(Object);
          return "" + undefined + "," + __proto__ + "," + x + "," + Infinity + "," + rt;
        }
        function NaN(process: string): void { return; }
        export async function valueOf(): Promise<int> { "use workflow"; const r = await __proto__(Math(1)); return r; }
        "#;
    assert_source_same_as_oracle(source, "toString", "[3, 4]");
    assert_source_same_as_oracle(source, "valueOf", "[]");
}
