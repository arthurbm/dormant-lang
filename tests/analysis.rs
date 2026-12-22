//! O algoritmo genérico `solve_mfp` e as três análises que o usam: Variáveis
//! vivas (issue #12), Available Expressions e Propagação de constantes
//! (issue #14).

mod semantic_support;

use std::collections::BTreeSet;
use std::ops::Range;

use dormant::analysis::{
    AvailableExpressions, ConstantPropagation, Direction, Expression, Knowledge, LiveVariables,
    MonotoneFramework, solve_mfp,
};
use dormant::cfg::{Block, BlockId};
use dormant::tac::{self, Function, Local};
use dormant::typed::VarId;
use dormant::value::Value;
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

/// As contas disponíveis na entrada de cada bloco, com os seus representantes,
/// como `a + b em x`.
fn available(source: &str) -> Vec<String> {
    let function = lowered(source);
    let analysis = AvailableExpressions::new(&function.cfg);
    let solution = solve_mfp(&function.cfg, &analysis);
    // O texto de cada conta, na ordem do universo, é o da instrução que a fez.
    let text = |id: usize| {
        let computation = &analysis.universe()[id];
        let instrs = function.cfg.blocks.iter().flat_map(|block| &block.instrs);
        let instr = instrs
            .filter(|instr| instr.dst() == Some(computation.holder))
            .find(|instr| Expression::of(instr).as_ref() == Some(&computation.expression))
            .unwrap();
        let mut single = function.clone();
        single.cfg.blocks = vec![Block {
            instrs: vec![instr.clone()],
            terminator: tac::Terminator::Return(None),
        }];
        let text = single.to_string();
        let line = text.lines().rev().nth(1).unwrap().trim();
        let (holder, expression) = line.split_once(" = ").unwrap();
        format!("{expression} em {holder}")
    };
    let blocks = function.cfg.ids();
    blocks
        .map(|id| {
            let ids = solution.entry(id).iter();
            ids.map(|id| text(id.0)).collect::<Vec<_>>().join(", ")
        })
        .collect()
}

#[test]
fn uma_expressao_so_esta_disponivel_se_todos_os_caminhos_a_calcularam_no_mesmo_lugar() {
    assert_eq!(
        available(
            "function f(c: boolean, a: int, b: int): int {
               const x = a + b;
               let y = 0;
               let z = 0;
               if (c) { y = a * b; z = a - b; } else { z = a * b; z = a - b; }
               return x;
             }"
        ),
        [
            "",
            "a + b em x",
            "a + b em x",
            // `a * b` está em `y` só por um dos ramos.
            "a + b em x, a - b em z"
        ]
    );
}

#[test]
fn a_volta_de_um_laco_desfaz_o_que_o_corpo_muda() {
    // Partindo do universo, o teste do laço começa achando que tudo está
    // disponível, e a volta tira o que o corpo mata.
    assert_eq!(
        available(
            "function f(a: int, n: int): void {
               const x = a * 2;
               let y = n * 2;
               while (a > 0) { n = n - 1; }
             }"
        ),
        [
            "",
            "a * 2 em x",
            "a * 2 em x, a > 0 em $t0",
            "a * 2 em x, a > 0 em $t0"
        ]
    );
}

#[test]
fn step_e_sleep_matam_todas_as_expressoes() {
    assert_eq!(
        available(
            r#"async function s(n: int): Promise<int> { "use step"; return n; }
               async function w(a: int): Promise<int> {
                 "use workflow";
                 const x = a + 1;
                 if (x > 0) { const y = 0; }
                 await s(1);
                 const z = a + 1;
                 await sleep(1);
                 return a;
               }"#
        ),
        [
            "",
            "a + 1 em x, x > 0 em $t0",
            "a + 1 em x, x > 0 em $t0",
            "",
            ""
        ]
    );
}

#[test]
fn as_contas_que_podem_falhar_e_as_chamadas_nem_entram_no_universo() {
    let function = lowered(
        "function g(n: int): int { return n; }
         function f(xs: int[], a: int, b: int): void {
           const x = [idiv(a, b), a % b, xs[a], g(a)];
           a = a + 1;
         }",
    );
    let analysis = AvailableExpressions::new(&function.cfg);
    assert_eq!(analysis.universe(), []);
}

/// O que se sabe da variável `name` na saída de cada bloco.
fn knowledge(source: &str, name: &str) -> Vec<Knowledge> {
    let function = lowered(source);
    let solution = solve_mfp(&function.cfg, &ConstantPropagation::new(&function));
    let var = function.vars.iter().position(|var| var.name == name);
    let local = Local::Var(VarId(var.unwrap()));
    let blocks = function.cfg.ids();
    blocks
        .map(|id| solution.exit(id).get(local).clone())
        .collect()
}

fn number(n: f64) -> Knowledge {
    Knowledge::Const(Value::Num(n))
}

#[test]
fn uma_constante_que_o_laco_nao_muda_continua_constante_dentro_dele() {
    let source = "function f(n: int): int {
           let fixo = 2;
           let conta = 0;
           while (n > 0) { fixo = fixo * 1; conta = conta + fixo; n = n - 1; }
           return conta;
         }";
    // L0; L1: o teste; L2: o corpo; L3: o retorno.
    assert_eq!(knowledge(source, "fixo"), vec![number(2.0); 4]);
    let unknown = Knowledge::Overdefined;
    assert_eq!(
        knowledge(source, "conta"),
        [number(0.0), unknown.clone(), unknown.clone(), unknown]
    );
    assert_eq!(knowledge(source, "n"), vec![Knowledge::Overdefined; 4]);
}

#[test]
fn nan_e_estavel_num_laco_e_zeros_de_sinais_diferentes_nao_se_juntam() {
    let nan = "function f(n: int): float {
           const zero = 0.0;
           let x = zero / zero;
           while (n > 0) { x = x * 2; n = n - 1; }
           return x;
         }";
    assert_eq!(knowledge(nan, "x"), vec![number(f64::NAN); 4]);

    // O sinal troca a cada volta: `0`, `-0`, `0`…
    let zeros = "function f(n: int): float {
           let x = 0.0;
           while (n > 0) { x = -x; n = n - 1; }
           return x;
         }";
    let unknown = Knowledge::Overdefined;
    assert_eq!(
        knowledge(zeros, "x"),
        [number(0.0), unknown.clone(), unknown.clone(), unknown]
    );
}

#[test]
fn onde_ninguem_escreveu_o_lugar_esta_undef() {
    let source = "function f(c: boolean): void { if (c) { const x = 1; } return; }";
    assert_eq!(
        knowledge(source, "x"),
        [Knowledge::Undef, number(1.0), number(1.0)]
    );
}
