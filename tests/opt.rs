//! Os passes de otimização sobre o TAC, conferidos pelo texto do `.tac`
//! (issue #14).

mod semantic_support;

use dormant::opt::{
    eliminate_common_subexpressions, eliminate_dead_code, optimize, propagate_constants,
};
use dormant::tac::{self, Function};
use semantic_support::accepts;

/// O TAC do primeiro Workflow do programa, ou da última auxiliar se não houver
/// nenhum.
fn lowered(source: &str) -> Function {
    let mut program = tac::lower(&accepts(source));
    if program.workflows.is_empty() {
        program.helpers.pop().unwrap()
    } else {
        program.workflows.remove(0)
    }
}

/// Os blocos da função depois de `pass`, sem o cabeçalho, comparados linha a
/// linha com o esperado. A indentação comum do esperado é ignorada.
#[track_caller]
fn assert_blocks(pass: fn(&mut Function), source: &str, expected: &str) {
    let mut function = lowered(source);
    let before = function.to_string();
    pass(&mut function);
    let actual = function.to_string();
    let is_header = |line: &&str| !line.starts_with('L');
    let blocks: Vec<&str> = actual.lines().skip_while(is_header).collect();
    let expected: Vec<&str> = expected.trim_end().lines().skip(1).collect();
    let indent = |line: &str| line.len() - line.trim_start().len();
    let margin = expected.first().map_or(0, |line| indent(line));
    let expected: Vec<&str> = expected.iter().map(|line| &line[margin..]).collect();
    assert_eq!(blocks, expected, "\nantes:\n{before}\ndepois:\n{actual}");
}

mod constants {
    use super::*;

    #[test]
    fn contas_entre_constantes_viram_o_resultado() {
        assert_blocks(
            propagate_constants,
            r#"function f(n: int): string {
                 const dias = 3 * DIA;
                 const texto = "em " + dias + " ms, " + !(dias > 5);
                 return texto + n;
               }"#,
            r#"
            L0:
              dias = 259200000
              $t0 = "em 259200000"
              $t1 = "em 259200000 ms, "
              $t2 = true
              $t3 = false
              texto = "em 259200000 ms, false"
              $t4 = "em 259200000 ms, false" ++ n
              return $t4
            "#,
        );
    }

    #[test]
    fn um_parametro_e_o_resultado_de_um_step_nunca_sao_constantes() {
        assert_blocks(
            propagate_constants,
            r#"async function ler(n: int): Promise<int> { "use step"; return n; }
               async function w(n: int): Promise<int> {
                 "use workflow";
                 let x = 1;
                 const y = 2;
                 x = await ler(x);
                 return n + x * y;
               }"#,
            "
            L0:
              x = 1
              y = 2
              suspend #0 x = step ler(1) goto L1
            L1:
              $t0 = x * 2
              $t1 = n + $t0
              return $t1
            ",
        );
    }

    #[test]
    fn um_valor_diferente_em_cada_caminho_deixa_de_ser_constante() {
        assert_blocks(
            propagate_constants,
            "function f(c: boolean): int {
               let igual = 1;
               let outro = 1;
               if (c) { igual = 2 - 1; outro = 2; }
               return igual + outro;
             }",
            "
            L0:
              igual = 1
              outro = 1
              ifFalse c goto L2 else L1
            L1:
              igual = 1
              outro = 2
              goto L2
            L2:
              $t0 = 1 + outro
              return $t0
            ",
        );
    }

    #[test]
    fn um_desvio_constante_vira_salto_e_o_que_ele_descobre_e_propagado() {
        // Só depois de remover o ramo que nunca roda `x` é sempre 1, e só
        // então o segundo desvio fica constante.
        assert_blocks(
            propagate_constants,
            "function f(n: int): int {
               const simular = true;
               let x = 1;
               if (!simular) { x = n; }
               if (x === 1) { return 10; }
               return n;
             }",
            "
            L0:
              simular = true
              x = 1
              $t0 = false
              goto L1
            L1:
              $t1 = true
              goto L2
            L2:
              return 10
            ",
        );
    }

    #[test]
    fn lacos_que_nunca_entram_somem_e_os_que_nunca_saem_ficam() {
        assert_blocks(
            propagate_constants,
            "function f(n: int): int {
               const nunca = false;
               const sempre = true;
               while (nunca) { n = n + 1; }
               while (sempre) { n = n + 1; }
               return n;
             }",
            "
            L0:
              nunca = false
              sempre = true
              goto L1
            L1:
              goto L2
            L2:
              goto L3
            L3:
              goto L4
            L4:
              n = n + 1
              goto L3
            ",
        );
    }

    #[test]
    fn a_concatenacao_depende_do_tipo_do_lugar_e_nao_do_valor() {
        // `x` guarda o mesmo número que `n`, mas é `float`.
        assert_blocks(
            propagate_constants,
            r#"function f(): string {
                 const n: int = 2;
                 const x: float = n;
                 const a = "" + n;
                 const b = "" + x;
                 return a + b;
               }"#,
            r#"
            L0:
              n = 2
              x = 2
              a = "2"
              b = "" ++ 2
              $t0 = "2" ++ b
              return $t0
            "#,
        );
    }

    #[test]
    fn o_que_pode_falhar_so_e_dobrado_quando_tem_resultado() {
        assert_blocks(
            propagate_constants,
            "function f(): int {
               const zero = 0;
               const a = idiv(7, -2);
               const b = -7 % 3;
               const c = idiv(1, zero);
               const d = 1 % -zero;
               const xs = [1, 2];
               return xs[zero];
             }",
            "
            L0:
              zero = 0
              $t0 = -2
              a = -3
              $t1 = -7
              b = -1
              c = 1 idiv 0
              $t2 = -0
              d = 1 % -0
              xs = [1, 2]
              $t3 = xs[0]
              return $t3
            ",
        );
    }

    #[test]
    fn nan_e_diferente_de_si_mesmo_e_o_ponto_fixo_termina() {
        // A cada volta, `x` recebe o mesmo `NaN`. Comparado com `===`, ele
        // pareceria sempre um valor novo, e a análise não pararia.
        assert_blocks(
            propagate_constants,
            "function f(n: int): boolean {
               const zero: float = 0;
               let x = zero / zero;
               while (n > 0) { x = x + 1; n = n - 1; }
               return x === x;
             }",
            "
            L0:
              zero = 0
              x = NaN
              goto L1
            L1:
              $t0 = n > 0
              ifFalse $t0 goto L3 else L2
            L2:
              x = NaN
              n = n - 1
              goto L1
            L3:
              $t1 = false
              return false
            ",
        );
    }

    #[test]
    fn zero_e_menos_zero_sao_iguais_na_linguagem_e_diferentes_na_analise() {
        let source = "function f(c: boolean): float {
               let x = 0.0;
               const iguais = x === -x;
               if (c) { x = -x; }
               return 1 / x;
             }";
        assert_blocks(
            propagate_constants,
            source,
            "
            L0:
              x = 0
              $t0 = -0
              iguais = true
              ifFalse c goto L2 else L1
            L1:
              x = -0
              goto L2
            L2:
              $t1 = 1 / x
              return $t1
            ",
        );
    }

    #[test]
    fn menos_zero_nao_vira_zero_ao_ser_dobrado() {
        assert_blocks(
            propagate_constants,
            "function f(): float { const x = -0.0; const y = 0 * -1; return 1 / x + 1 / y; }",
            "
            L0:
              x = -0
              $t0 = -1
              y = -0
              $t1 = -Infinity
              $t2 = -Infinity
              $t3 = -Infinity
              return -Infinity
            ",
        );
    }

    #[test]
    fn textos_que_dobram_de_tamanho_nao_incham_o_programa() {
        // Trinta declarações dariam um texto de 2 GB.
        let mut body = String::from("const s0 = \"ab\";\n");
        for index in 1..=30 {
            let previous = index - 1;
            body += &format!("const s{index} = s{previous} + s{previous};\n");
        }
        let mut function = lowered(&format!("function f(): string {{ {body} return s30; }}"));
        propagate_constants(&mut function);
        assert!(function.to_string().len() < 10_000);
    }
}

mod common_subexpressions {
    use super::*;

    #[track_caller]
    fn assert_cse(source: &str, expected: &str) {
        assert_blocks(eliminate_common_subexpressions, source, expected);
    }

    #[test]
    fn no_mesmo_bloco_a_segunda_conta_vira_uma_copia() {
        assert_cse(
            "function f(a: int, b: int): int {
               const x = a * b;
               const y = a * b + 1;
               return x + y + -a + -a;
             }",
            "
            L0:
              x = a * b
              $t0 = x
              y = $t0 + 1
              $t1 = x + y
              $t2 = -a
              $t3 = $t1 + $t2
              $t4 = $t2
              $t5 = $t3 + $t4
              return $t5
            ",
        );
    }

    #[test]
    fn a_conta_feita_antes_de_um_desvio_vale_nos_dois_ramos_e_depois_deles() {
        assert_cse(
            "function f(a: int, b: int): int {
               const x = a + b;
               let y = 0;
               if (a > b) { y = a + b; } else { y = a - b; }
               const z = a + b;
               return y + z;
             }",
            "
            L0:
              x = a + b
              y = 0
              $t0 = a > b
              ifFalse $t0 goto L2 else L1
            L1:
              y = x
              goto L3
            L2:
              y = a - b
              goto L3
            L3:
              z = x
              $t1 = y + z
              return $t1
            ",
        );
    }

    #[test]
    fn ramos_que_guardam_o_valor_em_lugares_diferentes_nao_tem_o_que_copiar() {
        // `a + b` já foi calculada nos dois caminhos, mas nenhum lugar a tem
        // em ambos: ela está em `x` num ramo e em `y` no outro.
        assert_cse(
            "function f(a: int, b: int): int {
               let x = 0;
               let y = 0;
               if (a > b) { x = a + b; } else { y = a + b; }
               const z = a + b;
               return x + y + z;
             }",
            "
            L0:
              x = 0
              y = 0
              $t0 = a > b
              ifFalse $t0 goto L2 else L1
            L1:
              x = a + b
              goto L3
            L2:
              y = a + b
              goto L3
            L3:
              z = a + b
              $t1 = x + y
              $t2 = $t1 + z
              return $t2
            ",
        );
    }

    #[test]
    fn ramos_que_guardam_o_valor_no_mesmo_lugar_permitem_a_copia() {
        assert_cse(
            "function f(a: int, b: int): int {
               let x = 0;
               if (a > b) { x = a + b; } else { x = a + b; }
               return a + b;
             }",
            "
            L0:
              x = 0
              $t0 = a > b
              ifFalse $t0 goto L2 else L1
            L1:
              x = a + b
              goto L3
            L2:
              x = a + b
              goto L3
            L3:
              $t1 = x
              return $t1
            ",
        );
    }

    #[test]
    fn mudar_um_operando_ou_o_lugar_que_guarda_o_valor_obriga_a_refazer_a_conta() {
        assert_cse(
            "function f(a: int, b: int): int {
               let x = a + b;
               x = 0;
               const y = a + b;
               a = 1;
               const z = a + b;
               b = a + b;
               return x + y + z + (a + b);
             }",
            "
            L0:
              x = a + b
              x = 0
              y = a + b
              a = 1
              z = a + b
              b = z
              $t0 = x + y
              $t1 = $t0 + z
              $t2 = a + b
              $t3 = $t1 + $t2
              return $t3
            ",
        );
    }

    #[test]
    fn repetir_a_conta_no_mesmo_lugar_nao_deixa_nada() {
        assert_cse(
            "function f(a: int): int { let x = a * a; x = a * a; return x; }",
            "
            L0:
              x = a * a
              return x
            ",
        );
    }

    #[test]
    fn num_laco_so_vale_o_que_nenhuma_volta_desfaz() {
        assert_cse(
            "function f(a: int, n: int): int {
               const quadrado = a * a;
               let dobro = n + n;
               while (n > 0) {
                 dobro = n + n;
                 n = n - a * a;
               }
               return dobro + quadrado;
             }",
            "
            L0:
              quadrado = a * a
              dobro = n + n
              goto L1
            L1:
              $t0 = n > 0
              ifFalse $t0 goto L3 else L2
            L2:
              dobro = n + n
              $t1 = quadrado
              n = n - $t1
              goto L1
            L3:
              $t2 = dobro + quadrado
              return $t2
            ",
        );
    }

    const STEP: &str = r#"async function s(n: int): Promise<int> { "use step"; return n; }"#;

    #[test]
    fn nada_atravessa_um_ponto_de_suspensao() {
        // O argumento e a duração estão em temporários. Reaproveitá-los do
        // outro lado os poria no Checkpoint. `x` poderia atravessar, mas
        // aumentaria o Checkpoint para poupar uma soma.
        assert_cse(
            &format!(
                r#"{STEP}
                   async function w(a: int): Promise<int> {{
                     "use workflow";
                     const x = a + 1;
                     await s(a + 1);
                     await sleep(a + 1);
                     return a + 1;
                   }}"#
            ),
            "
            L0:
              x = a + 1
              $t0 = x
              suspend #0 step s($t0) goto L1
            L1:
              $t1 = a + 1
              suspend #1 sleep($t1) goto L2
            L2:
              $t2 = a + 1
              return $t2
            ",
        );
    }

    #[test]
    fn o_que_pode_falhar_e_as_chamadas_ficam_como_estao() {
        assert_cse(
            "function dobro(n: int): int { return n * 2; }
             function f(xs: int[], a: int, b: int): int[] {
               return [idiv(a, b), idiv(a, b), a % b, a % b, xs[a], xs[a], dobro(a), dobro(a)];
             }",
            "
            L0:
              $t0 = a idiv b
              $t1 = a idiv b
              $t2 = a % b
              $t3 = a % b
              $t4 = xs[a]
              $t5 = xs[a]
              $t6 = call dobro(a)
              $t7 = call dobro(a)
              $t8 = [$t0, $t1, $t2, $t3, $t4, $t5, $t6, $t7]
              return $t8
            ",
        );
    }

    #[test]
    fn contas_com_constantes_de_tipos_ou_sinais_diferentes_sao_contas_diferentes() {
        // `x * 0` e `x * -0` têm sinais opostos, e o `===` da linguagem não
        // distinguiria as duas constantes. `"1"` não é `1`.
        assert_blocks(
            |function| {
                propagate_constants(function);
                eliminate_common_subexpressions(function);
            },
            r#"function f(x: float, s: string): boolean {
                 const zero = 0.0;
                 const a = x * zero;
                 const b = x * -zero;
                 const c = x * 0.0;
                 const d = s + 1;
                 const e = s + "1";
                 const g = s + 1;
                 return 1 / a === 1 / b;
               }"#,
            r#"
            L0:
              zero = 0
              a = x * 0
              $t0 = -0
              b = x * -0
              c = a
              d = s ++ 1
              e = s ++ "1"
              g = d
              $t1 = 1 / a
              $t2 = 1 / b
              $t3 = $t1 === $t2
              return $t3
            "#,
        );
        // O mesmo `===`, entre constantes de tipos diferentes.
        assert_cse(
            r#"function f(): boolean[] {
                 return [1 === 1, 1.0 === 1.0, true === true, "1" === "1", 1 === 1];
               }"#,
            r#"
            L0:
              $t0 = 1 === 1
              $t1 = 1 === 1
              $t2 = true === true
              $t3 = "1" === "1"
              $t4 = $t0
              $t5 = [$t0, $t1, $t2, $t3, $t4]
              return $t5
            "#,
        );
    }
}

mod dead_code {
    use super::*;

    #[track_caller]
    fn assert_dce(source: &str, expected: &str) {
        assert_blocks(eliminate_dead_code, source, expected);
    }

    #[test]
    fn uma_cadeia_de_valores_que_ninguem_le_some_inteira() {
        // `c` está morta; sem ela, `b` também; sem `b`, `a`.
        assert_dce(
            "function f(n: int): int {
               const a = n + 1;
               const b = [a, -a];
               const c = b;
               return n;
             }",
            "
            L0:
              return n
            ",
        );
    }

    #[test]
    fn uma_cadeia_que_atravessa_blocos_some_na_repeticao() {
        assert_dce(
            "function f(n: int, c: boolean): int {
               const a = n * 2;
               let b = 0;
               if (c) { b = a; }
               const d = b;
               return n;
             }",
            "
            L0:
              ifFalse c goto L2 else L1
            L1:
              goto L2
            L2:
              return n
            ",
        );
    }

    #[test]
    fn uma_escrita_coberta_por_outra_some_e_a_que_um_laco_le_fica() {
        assert_dce(
            "function f(n: int): int {
               let x = n * 3;
               x = 0;
               while (n > 0) { x = x + n; n = n - 1; }
               return x;
             }",
            "
            L0:
              x = 0
              goto L1
            L1:
              $t0 = n > 0
              ifFalse $t0 goto L3 else L2
            L2:
              x = x + n
              n = n - 1
              goto L1
            L3:
              return x
            ",
        );
    }

    const HELPERS: &str = "
        function pura(n: int): int { return n * 2; }
        function falha(n: int): int { return idiv(1, n); }
        function para(n: int): int { while (n !== 0) { n = n - 1; } return n; }
        function imprime(n: int): int { console.log(n); return n; }";

    #[test]
    fn so_chamadas_puras_sao_removidas() {
        assert_dce(
            &format!(
                "{HELPERS}
                 function f(n: int): void {{
                   const a = pura(n);
                   pura(n);
                   const b = falha(n);
                   const c = para(n);
                   const d = imprime(pura(n));
                   console.log(\"fim\");
                 }}"
            ),
            r#"
            L0:
              b = call falha(n) [pode falhar]
              c = call para(n) [pode falhar]
              $t0 = call pura(n)
              d = call imprime($t0) [impura]
              log("fim")
              return
            "#,
        );
    }

    #[test]
    fn contas_que_podem_falhar_ficam_mesmo_sem_leitor() {
        assert_dce(
            "function f(xs: int[], n: int): int {
               const a = idiv(1, n);
               const b = 1 % n;
               const c = xs[n];
               const d = 1 / n;
               return n;
             }",
            "
            L0:
              a = 1 idiv n
              b = 1 % n
              c = xs[n]
              return n
            ",
        );
    }

    #[test]
    fn um_laco_que_nao_termina_fica() {
        assert_dce(
            "function f(n: int): int { let i = 0; while (n === n) { i = 1; } return n; }",
            "
            L0:
              goto L1
            L1:
              $t0 = n === n
              ifFalse $t0 goto L3 else L2
            L2:
              goto L1
            L3:
              return n
            ",
        );
    }

    #[test]
    fn um_laco_sem_saida_nao_tem_return_e_a_analise_ainda_funciona() {
        assert_dce(
            "function f(n: int): int {
               while (true) { const morta = n + 1; n = n - 1; console.log(n); }
             }",
            "
            L0:
              goto L1
            L1:
              n = n - 1
              log(n)
              goto L1
            ",
        );
    }

    #[test]
    fn um_step_perde_o_destino_morto_e_continua_sendo_chamado() {
        assert_dce(
            r#"async function s(n: int): Promise<int> { "use step"; return n; }
               async function w(n: int): Promise<int> {
                 "use workflow";
                 const a = await s(n * 2);
                 let b = await s(n);
                 b = await s(b);
                 await sleep(n);
                 return b;
               }"#,
            "
            L0:
              $t0 = n * 2
              suspend #0 step s($t0) goto L1
            L1:
              suspend #1 b = step s(n) goto L2
            L2:
              suspend #2 b = step s(b) goto L3
            L3:
              suspend #3 sleep(n) goto L4
            L4:
              return b
            ",
        );
    }

    #[test]
    fn o_tac_so_declara_os_lugares_em_uso() {
        let mut f = lowered("function f(a: int, b: int): int { const c = b * 2; return a; }");
        eliminate_dead_code(&mut f);
        assert_eq!(f.to_string(), "f(a: int, b: int): int\nL0:\n  return a\n");
    }
}

mod pipeline {
    use super::*;

    #[test]
    fn os_passes_se_completam_em_todas_as_funcoes() {
        let mut program = tac::lower(&accepts(
            r#"function preco(n: int): int {
                 const taxa = 2 * 5;
                 return n * taxa + n * taxa;
               }
               async function cobrar(valor: int): Promise<int> {
                 "use step";
                 const depurar = false;
                 if (depurar) { console.log("valor", valor); }
                 return valor;
               }
               async function w(n: int): Promise<int> {
                 "use workflow";
                 const SIMULAR = true;
                 const total = preco(n);
                 if (SIMULAR) { return total; }
                 const pago = await cobrar(total);
                 return pago;
               }"#,
        ));
        optimize(&mut program);
        let expected = "\
workflow w(n: int): int
  var total: int
L0:
  total = call preco(n)
  goto L1
L1:
  return total

step cobrar(valor: int): int
L0:
  goto L1
L1:
  return valor

helper preco(n: int): int
  var $t0: int
  var $t1: int
  var $t2: int
L0:
  $t0 = n * 10
  $t1 = $t0
  $t2 = $t0 + $t1
  return $t2
";
        assert_eq!(program.to_string(), expected);
    }

    #[test]
    fn otimizar_de_novo_nao_muda_nada() {
        for path in [
            "valid/invoice.ts",
            "semantic/valid/numbers.ts",
            "semantic/valid/purity.ts",
        ] {
            let path = format!("{}/tests/fixtures/{path}", env!("CARGO_MANIFEST_DIR"));
            let mut program = tac::lower(&accepts(&std::fs::read_to_string(path).unwrap()));
            optimize(&mut program);
            let once = program.clone();
            optimize(&mut program);
            assert_eq!(program, once);
        }
    }
}
