//! Variáveis vivas: em cada ponto, os lugares cujo valor ainda pode ser lido.

use std::collections::BTreeSet;

use crate::analysis::{Direction, MonotoneFramework};
use crate::cfg::{Block, BlockId};
use crate::tac::{Instr, Local, Operand, Terminator};

/// A análise é *backward*, porque quem mantém um valor vivo é a leitura que
/// vem depois, e junta caminhos com união, porque basta um deles ler. Depois
/// do `return` nada está vivo (`ι = ∅`).
pub struct LiveVariables;

impl LiveVariables {
    /// Passa de "vivo depois da instrução" para "vivo antes dela".
    pub fn step_back(instr: &Instr, live: &mut BTreeSet<Local>) {
        kill_then_gen(instr.dst(), &instr.operands(), live);
    }

    /// O mesmo que [`LiveVariables::step_back`], para o fim do bloco.
    pub fn step_back_terminator(terminator: &Terminator, live: &mut BTreeSet<Local>) {
        kill_then_gen(terminator.dst(), &terminator.operands(), live);
    }
}

/// Escrever um lugar mata o valor antigo; ler o torna vivo. A ordem importa:
/// em `n = n - 1`, o `n` está vivo antes.
fn kill_then_gen(dst: Option<Local>, operands: &[&Operand], live: &mut BTreeSet<Local>) {
    if let Some(dst) = dst {
        live.remove(&dst);
    }
    live.extend(operands.iter().filter_map(|operand| match operand {
        Operand::Local(local) => Some(*local),
        Operand::Const(_) => None,
    }));
}

impl MonotoneFramework for LiveVariables {
    type Value = BTreeSet<Local>;

    fn direction(&self) -> Direction {
        Direction::Backward
    }

    fn bottom(&self) -> Self::Value {
        BTreeSet::new()
    }

    fn extremal_value(&self) -> Self::Value {
        BTreeSet::new()
    }

    fn join(&self, a: &Self::Value, b: &Self::Value) -> Self::Value {
        a | b
    }

    fn is_less_or_eq(&self, a: &Self::Value, b: &Self::Value) -> bool {
        a.is_subset(b)
    }

    fn transfer(&self, _: BlockId, block: &Block, exit: &Self::Value) -> Self::Value {
        let mut live = exit.clone();
        LiveVariables::step_back_terminator(&block.terminator, &mut live);
        for instr in block.instrs.iter().rev() {
            LiveVariables::step_back(instr, &mut live);
        }
        live
    }
}
