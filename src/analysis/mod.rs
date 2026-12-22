//! Análises de fluxo de dados sobre o CFG.
//!
//! Uma análise calcula um fato (como "estas variáveis ainda serão lidas") para
//! a entrada e a saída de cada bloco. Fatos se propagam pelos saltos, e um laço
//! faz o fato de um bloco depender dele mesmo. A solução é repetir a propagação
//! até nada mudar: um **ponto fixo**.
//!
//! O algoritmo é sempre o mesmo, e só as peças mudam. [`MonotoneFramework`] é a
//! lista das peças, e [`solve_mfp`] é o algoritmo. Os nomes seguem Nielson,
//! Nielson e Hankin, *Principles of Program Analysis*, seções 2.3 e 2.4.

mod available_expressions;
mod constant_propagation;
mod live_variables;

use std::collections::BTreeSet;

use crate::cfg::{Block, BlockId, Cfg};

pub use available_expressions::{AvailableExpressions, AvailableId, Computation, Expression};
pub use constant_propagation::{ConstantPropagation, Constants, Knowledge};
pub use live_variables::LiveVariables;

/// Para que lado os fatos andam.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Do começo para o fim: o fato na entrada de um bloco vem dos
    /// predecessores.
    Forward,
    /// Do fim para o começo: o fato na saída de um bloco vem dos sucessores.
    Backward,
}

/// Uma análise de fluxo de dados. Os rótulos são os blocos básicos.
///
/// O algoritmo termina se `transfer` for monótona (um fato maior na chegada
/// nunca dá um menor na partida) e se nenhum fato puder crescer para sempre.
pub trait MonotoneFramework {
    /// O fato: um elemento do reticulado `L`.
    type Value: Clone;

    fn direction(&self) -> Direction;

    /// `⊥`, o fato de que se parte onde ainda não chegou informação. É o
    /// elemento neutro de `join`: `∅` numa análise com união, e o universo
    /// inteiro numa análise com interseção.
    fn bottom(&self) -> Self::Value;

    /// `ι`, o fato na borda da função: antes da entrada (*forward*) ou depois
    /// de um `return` (*backward*).
    fn extremal_value(&self) -> Self::Value;

    /// `E`, os blocos onde vale `ι`. Um laço infinito não tem nenhum numa
    /// análise *backward*, e a solução ainda existe.
    fn extremal_labels(&self, cfg: &Cfg) -> Vec<BlockId> {
        match self.direction() {
            Direction::Forward => vec![Cfg::ENTRY],
            Direction::Backward => {
                let is_final = |id: &BlockId| cfg.block(*id).terminator.successors().is_empty();
                cfg.ids().filter(is_final).collect()
            }
        }
    }

    /// `⊔`, o fato que resume dois caminhos que se encontram.
    fn join(&self, a: &Self::Value, b: &Self::Value) -> Self::Value;

    /// `⊑`, coerente com `join`: `a ⊑ b` quando `a ⊔ b = b`.
    fn is_less_or_eq(&self, a: &Self::Value, b: &Self::Value) -> bool;

    /// `f_ℓ`, o efeito de um bloco inteiro, inclusive do terminador. Recebe o
    /// fato no lado por onde a análise chega ao bloco e devolve o do outro
    /// lado.
    fn transfer(&self, label: BlockId, block: &Block, value: &Self::Value) -> Self::Value;
}

/// Os fatos na entrada e na saída de cada bloco, sempre na ordem em que o
/// programa executa, qualquer que seja a direção da análise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Solution<V> {
    entry: Vec<V>,
    exit: Vec<V>,
}

impl<V> Solution<V> {
    pub fn entry(&self, label: BlockId) -> &V {
        &self.entry[label.0]
    }

    pub fn exit(&self, label: BlockId) -> &V {
        &self.exit[label.0]
    }
}

/// Calcula o MFP (*maximal fixed point*), a menor solução das equações da
/// análise, com uma lista de trabalho.
///
/// A lista guarda os saltos que ainda podem levar informação nova. Ela começa
/// com todos, e um salto volta para ela quando o fato na sua origem muda.
pub fn solve_mfp<F: MonotoneFramework>(cfg: &Cfg, framework: &F) -> Solution<F::Value> {
    let mut flow = cfg.edges();
    if framework.direction() == Direction::Backward {
        for (from, to) in &mut flow {
            std::mem::swap(from, to);
        }
    }

    // O fato no lado por onde a análise chega a cada bloco.
    let mut arriving = vec![framework.bottom(); cfg.blocks.len()];
    for label in framework.extremal_labels(cfg) {
        arriving[label.0] = framework.extremal_value();
    }

    let transfer =
        |label: BlockId, value: &F::Value| framework.transfer(label, cfg.block(label), value);

    // Qualquer ordem chega à mesma solução. Tratar primeiro os blocos do lado
    // por onde a análise começa faz a maioria deles ser visitada já com o fato
    // pronto: os do início do texto (*forward*) ou os do fim (*backward*).
    let mut worklist: BTreeSet<_> = flow.iter().copied().collect();
    let next = |worklist: &mut BTreeSet<_>| match framework.direction() {
        Direction::Forward => worklist.pop_first(),
        Direction::Backward => worklist.pop_last(),
    };
    while let Some((from, to)) = next(&mut worklist) {
        let leaving = transfer(from, &arriving[from.0]);
        if !framework.is_less_or_eq(&leaving, &arriving[to.0]) {
            arriving[to.0] = framework.join(&arriving[to.0], &leaving);
            worklist.extend(flow.iter().filter(|(from, _)| *from == to));
        }
    }

    let leaving = cfg
        .ids()
        .map(|label| transfer(label, &arriving[label.0]))
        .collect();
    match framework.direction() {
        Direction::Forward => Solution {
            entry: arriving,
            exit: leaving,
        },
        Direction::Backward => Solution {
            entry: leaving,
            exit: arriving,
        },
    }
}
