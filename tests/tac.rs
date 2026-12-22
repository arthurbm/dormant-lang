//! O abaixamento da `TypedProgram` para TAC, conferido pelo texto que
//! `--emit-tac` grava (issue #12).

mod semantic_support;

use dormant::tac;
use dormant::typed::Purity;
use semantic_support::accepts;

/// O TAC do programa, comparado linha a linha com o esperado. A indentação
/// comum do esperado é ignorada.
#[track_caller]
fn assert_tac(source: &str, expected: &str) {
    let actual = tac::lower(&accepts(source)).to_string();
    let lines: Vec<&str> = expected.trim_end().lines().skip(1).collect();
    let margin = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    let expected: Vec<&str> = lines
        .iter()
        .map(|line| line.get(margin..).unwrap_or(""))
        .collect();
    assert_eq!(actual.trim_end(), expected.join("\n"), "\n{actual}");
}

#[test]
fn cada_instrucao_faz_uma_operacao_e_guarda_o_parcial_num_temporario() {
    assert_tac(
        "function f(a: int, b: int): int { const r = (a + b) * (a - 2); return -r; }",
        "
        helper f(a: int, b: int): int
          var r: int
          var $t0: int
          var $t1: int
          var $t2: int
        L0:
          $t0 = a + b
          $t1 = a - 2
          r = $t0 * $t1
          $t2 = -r
          return $t2
        ",
    );
}

#[test]
fn e_logico_so_avalia_o_lado_direito_se_o_esquerdo_for_verdadeiro() {
    assert_tac(
        "function f(a: boolean, b: boolean): boolean { return a && !b; }",
        "
        helper f(a: boolean, b: boolean): boolean
          var $t0: boolean
        L0:
          ifFalse a goto L2 else L1
        L1:
          $t0 = !b
          goto L3
        L2:
          $t0 = false
          goto L3
        L3:
          return $t0
        ",
    );
}

#[test]
fn ou_logico_so_avalia_o_lado_direito_se_o_esquerdo_for_falso() {
    assert_tac(
        "function f(a: boolean, b: boolean): boolean { return a || b; }",
        "
        helper f(a: boolean, b: boolean): boolean
          var $t0: boolean
        L0:
          ifFalse a goto L2 else L1
        L1:
          $t0 = true
          goto L3
        L2:
          $t0 = b
          goto L3
        L3:
          return $t0
        ",
    );
}

#[test]
fn curto_circuito_que_le_o_proprio_destino_so_o_escreve_depois_da_leitura() {
    assert_tac(
        "function f(a: boolean, x: boolean): boolean { x = a && x; return x; }",
        "
        helper f(a: boolean, x: boolean): boolean
        L0:
          ifFalse a goto L2 else L1
        L1:
          x = x
          goto L3
        L2:
          x = false
          goto L3
        L3:
          return x
        ",
    );
}

#[test]
fn if_e_while_viram_saltos_entre_blocos() {
    assert_tac(
        "function f(n: int): int {
           let soma = 0;
           while (n > 0) {
             if (n === 3) { soma = soma + 1; } else { soma = soma + n; }
             n = n - 1;
           }
           return soma;
         }",
        "
        helper f(n: int): int
          var soma: int
          var $t0: boolean
          var $t1: boolean
        L0:
          soma = 0
          goto L1
        L1:
          $t0 = n > 0
          ifFalse $t0 goto L6 else L2
        L2:
          $t1 = n === 3
          ifFalse $t1 goto L4 else L3
        L3:
          soma = soma + 1
          goto L5
        L4:
          soma = soma + n
          goto L5
        L5:
          n = n - 1
          goto L1
        L6:
          return soma
        ",
    );
}

#[test]
fn if_sem_else_salta_direto_para_o_que_vem_depois() {
    assert_tac(
        "function f(a: boolean): int { if (a) { return 1; } return 2; }",
        "
        helper f(a: boolean): int
        L0:
          ifFalse a goto L2 else L1
        L1:
          return 1
        L2:
          return 2
        ",
    );
}

#[test]
fn while_true_nao_testa_a_condicao_e_o_que_vem_depois_nao_vira_bloco() {
    assert_tac(
        "function f(n: int): int { while (true) { n = n + 1; if (n > 9) { return n; } } }",
        "
        helper f(n: int): int
          var $t0: boolean
        L0:
          goto L1
        L1:
          n = n + 1
          $t0 = n > 9
          ifFalse $t0 goto L3 else L2
        L2:
          return n
        L3:
          goto L1
        ",
    );
}

#[test]
fn codigo_depois_do_return_nao_vira_bloco() {
    assert_tac(
        "function f(a: boolean): int {
           if (a) { return 1; } else { return 2; }
           const n = 3;
           return n;
         }",
        "
        helper f(a: boolean): int
          var n: int
        L0:
          ifFalse a goto L2 else L1
        L1:
          return 1
        L2:
          return 2
        ",
    );
}

#[test]
fn listas_indices_chamadas_e_log_avaliam_da_esquerda_para_a_direita() {
    assert_tac(
        r#"
        function dobro(n: int): int { return n * 2; }
        function f(xs: int[]): void {
          const ys = [dobro(1), xs[0]];
          console.log("ys", ys, xs[dobro(2)]);
          dobro(3);
          xs[4];
          ys;
        }"#,
        r#"
        helper dobro(n: int): int
          var $t0: int
        L0:
          $t0 = n * 2
          return $t0

        helper f(xs: int[]): void
          var ys: int[]
          var $t0: int
          var $t1: int
          var $t2: int
          var $t3: int
          var $t4: int
        L0:
          $t0 = call dobro(1)
          $t1 = xs[0]
          ys = [$t0, $t1]
          $t2 = call dobro(2)
          $t3 = xs[$t2]
          log("ys", ys, $t3)
          call dobro(3)
          $t4 = xs[4]
          return
        "#,
    );
}

#[test]
fn o_valor_de_um_log_e_void() {
    assert_tac(
        "function f(): void { const nada = console.log(1); return console.log(nada); }",
        "
        helper f(): void
          var nada: void
        L0:
          log(1)
          nada = void
          log(nada)
          return void
        ",
    );
}

#[test]
fn promocao_de_int_para_float_nao_gera_instrucao() {
    let source = "function f(n: int): float { const x: float = 1; return n + x * 2; }";
    assert_tac(
        source,
        "
        helper f(n: int): float
          var x: float
          var $t0: float
          var $t1: float
        L0:
          x = 1
          $t0 = x * 2
          $t1 = n + $t0
          return $t1
        ",
    );
    // A constante promovida é `float`.
    let program = tac::lower(&accepts(source));
    let f = &program.helpers[0];
    for instr in &f.cfg.blocks[0].instrs[..2] {
        let constant = instr.operands().pop().unwrap();
        assert_eq!(f.operand_ty(constant), &dormant::Ty::Float);
    }
}

#[test]
fn step_e_sleep_encerram_blocos_e_guardam_o_ponto_de_suspensao() {
    assert_tac(
        r#"
        async function somar(a: int, b: int): Promise<int> { "use step"; return a + b; }
        async function avisar(): Promise<void> { "use step"; }
        async function w(n: int): Promise<float> {
          "use workflow";
          const total: float = await somar(n, n * 2);
          await sleep(3 * DIA);
          await avisar();
          return total;
        }"#,
        "
        workflow w(n: int): float
          var total: float
          var $t0: int
          var $t1: int
        L0:
          $t0 = n * 2
          suspend #0 total = step somar(n, $t0) goto L1
        L1:
          $t1 = 3 * 86400000
          suspend #1 sleep($t1) goto L2
        L2:
          suspend #2 step avisar() goto L3
        L3:
          return total

        step somar(a: int, b: int): int
          var $t0: int
        L0:
          $t0 = a + b
          return $t0

        step avisar(): void
        L0:
          return
        ",
    );
}

#[test]
fn homonimos_de_escopos_diferentes_aparecem_com_o_identificador() {
    assert_tac(
        r#"function f(a: boolean, s: string): void {
          const x = 1;
          if (a) { const x = s + "!"; console.log(x); }
          console.log(x);
        }"#,
        r#"
        helper f(a: boolean, s: string): void
          var x#2: int
          var x#3: string
        L0:
          x#2 = 1
          ifFalse a goto L2 else L1
        L1:
          x#3 = s ++ "!"
          log(x#3)
          goto L2
        L2:
          log(x#2)
          return
        "#,
    );
}

/// A classe de efeito de cada chamada, na ordem do texto.
#[test]
fn cada_chamada_leva_a_classe_de_pureza_da_auxiliar() {
    let program = tac::lower(&accepts(
        "function dobro(n: int): int { return n * 2; }
         function metade(n: int): int { return idiv(n, 2); }
         function avisar(n: int): void { console.log(n); }
         function f(n: int): void { avisar(metade(dobro(n))); }",
    ));
    let f = program.helpers.last().unwrap();
    let classes: Vec<_> = f.cfg.blocks[0]
        .instrs
        .iter()
        .map(|instr| match instr {
            tac::Instr::Call {
                helper,
                effect_class,
                ..
            } => (helper.as_str(), *effect_class),
            other => panic!("esperava só chamadas, veio {other:?}"),
        })
        .collect();
    assert_eq!(
        classes,
        [
            ("dobro", Purity::Pure),
            ("metade", Purity::MayTrap),
            ("avisar", Purity::Impure)
        ]
    );
}
