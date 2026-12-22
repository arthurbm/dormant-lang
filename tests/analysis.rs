//! O algoritmo genérico `solve_mfp` e a análise de Variáveis vivas
//! (issue #12).

mod semantic_support;

use std::collections::BTreeSet;
use std::ops::Range;

use dormant::analysis::{Direction, LiveVariables, MonotoneFramework, solve_mfp};
use dormant::cfg::{Block, BlockId};
use dormant::tac::{self, Function, Local};
use dormant::typed::VarId;
use semantic_support::accepts;

/// O primeiro Workflow do programa, ou a última auxiliar se não houver nenhum.
fn lowered(source: &str) -> Function {
    let mut program = tac::lower(&accepts(source));
    if program.workflows.is_empty() {
        program.helpers.pop().unwrap()
    } else {
        program.workflows.remove(0)
    }
}

/// Os nomes das variáveis do fonte num conjunto; os temporários, como `$t0`.
fn names(function: &Function, locals: &BTreeSet<Local>) -> String {
    let names: BTreeSet<String> = locals
        .iter()
        .map(|local| match local {
            Local::Var(var) => function.vars[var.0].name.clone(),
            Local::Temp(temp) => format!("$t{}", temp.0),
        })
        .collect();
    names.into_iter().collect::<Vec<_>>().join(" ")
}

/// `(LV_entry, LV_exit)` de cada bloco.
fn liveness(source: &str) -> Vec<(String, String)> {
    let function = lowered(source);
    let solution = solve_mfp(&function.cfg, &LiveVariables);
    function
        .cfg
        .ids()
        .map(|id| {
            (
                names(&function, solution.entry(id)),
                names(&function, solution.exit(id)),
            )
        })
        .collect()
}

#[track_caller]
fn assert_liveness(source: &str, expected: &[(&str, &str)]) {
    let actual = liveness(source);
    let actual: Vec<_> = actual
        .iter()
        .map(|(entry, exit)| (entry.as_str(), exit.as_str()))
        .collect();
    assert_eq!(actual, expected, "\n{}", tac::lower(&accepts(source)));
}

#[test]
fn numa_sequencia_so_o_que_ainda_vai_ser_lido_esta_vivo() {
    assert_liveness(
        "function f(a: int, b: int): int { const c = a + 1; a = 0; return c; }",
        &[("a", "")],
    );
}

#[test]
fn num_laco_a_volta_mantem_vivo_o_que_a_proxima_iteracao_le() {
    // L0: soma = 0; L1: o teste; L2: o corpo; L3: o retorno.
    assert_liveness(
        "function f(n: int, passo: int, sobra: int): int {
           let soma = 0;
           while (n > 0) { soma = soma + n; n = n - passo; }
           return soma;
         }",
        &[
            ("n passo", "n passo soma"),
            ("n passo soma", "n passo soma"),
            ("n passo soma", "n passo soma"),
            ("soma", ""),
        ],
    );
}

#[test]
fn nas_duas_saidas_de_um_desvio_vale_a_uniao() {
    assert_liveness(
        "function f(c: boolean, a: int, b: int): int { if (c) { return a; } return b; }",
        &[("a b c", "a b"), ("a", ""), ("b", "")],
    );
}

#[test]
fn no_curto_circuito_o_lado_direito_so_esta_vivo_no_caminho_que_o_le() {
    // L1: avalia b; L2: `false`; L3: o retorno.
    assert_liveness(
        "function f(a: boolean, b: boolean): boolean { return a && b; }",
        &[("a b", "b"), ("b", "$t0"), ("", "$t0"), ("$t0", "")],
    );
}

#[test]
fn o_destino_de_um_step_ainda_esta_no_lv_exit_e_sai_no_lv_entry() {
    assert_liveness(
        r#"async function s(n: int): Promise<int> { "use step"; return n; }
           async function w(a: int, x: int): Promise<int> {
             "use workflow";
             x = await s(x);
             return x + a;
           }"#,
        &[("a x", "a x"), ("a x", "")],
    );
}

#[test]
fn um_laco_infinito_nao_tem_bloco_final_e_a_analise_termina() {
    assert_liveness(
        "function f(n: int): void { while (true) { n = n + 1; } }",
        &[("n", "n"), ("n", "n")],
    );
}

/// As variáveis atribuídas em **todos** os caminhos até um ponto: *forward* com
/// interseção, o quadrante oposto ao de Variáveis vivas. É o das Available
/// Expressions, com `⊥` sendo o universo e `⊑` sendo `⊇`.
struct DefinitelyAssigned {
    universe: BTreeSet<Local>,
    params: BTreeSet<Local>,
}

fn locals(range: Range<usize>) -> BTreeSet<Local> {
    range.map(|index| Local::Var(VarId(index))).collect()
}

impl MonotoneFramework for DefinitelyAssigned {
    type Value = BTreeSet<Local>;

    fn direction(&self) -> Direction {
        Direction::Forward
    }

    fn bottom(&self) -> Self::Value {
        self.universe.clone()
    }

    fn extremal_value(&self) -> Self::Value {
        self.params.clone()
    }

    fn join(&self, a: &Self::Value, b: &Self::Value) -> Self::Value {
        a & b
    }

    fn is_less_or_eq(&self, a: &Self::Value, b: &Self::Value) -> bool {
        a.is_superset(b)
    }

    fn transfer(&self, _: BlockId, block: &Block, entry: &Self::Value) -> Self::Value {
        let written = block.instrs.iter().filter_map(|instr| instr.dst());
        entry.iter().copied().chain(written).collect()
    }
}

#[test]
fn uma_analise_forward_com_intersecao_so_guarda_o_que_vale_em_todos_os_caminhos() {
    let function = lowered(
        "function f(c: boolean): void {
           if (c) { const a = 1; } else { const b = 2; }
           const d = 3;
           while (c) { const e = 4; }
         }",
    );
    let framework = DefinitelyAssigned {
        universe: locals(0..function.vars.len()),
        params: locals(0..1),
    };
    let solution = solve_mfp(&function.cfg, &framework);
    let entries: Vec<_> = function
        .cfg
        .ids()
        .map(|id| names(&function, solution.entry(id)))
        .collect();
    // L3 junta os dois ramos do `if`; L4 é o teste do laço, que a volta (com
    // `e`) não consegue enriquecer.
    assert_eq!(entries, ["c", "c", "c", "c", "c d", "c d", "c d"]);
    assert_eq!(names(&function, solution.exit(BlockId(5))), "c d e");
}

#[test]
fn um_bloco_inalcancavel_fica_no_bottom_e_nao_enfraquece_a_intersecao() {
    let mut function = lowered("function f(c: boolean): void { const a = 1; while (c) { } }");
    let cfg = &mut function.cfg;
    // Um bloco solto que salta para o último: ninguém chega nele.
    let last = BlockId(cfg.blocks.len() - 1);
    cfg.blocks.push(Block {
        instrs: Vec::new(),
        terminator: tac::Terminator::Jump { target: last },
    });
    let framework = DefinitelyAssigned {
        universe: locals(0..2),
        params: locals(0..1),
    };
    let solution = solve_mfp(&function.cfg, &framework);
    assert_eq!(names(&function, solution.entry(BlockId(last.0 + 1))), "a c");
    assert_eq!(names(&function, solution.entry(last)), "a c");
}
