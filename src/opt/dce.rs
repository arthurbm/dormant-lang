//! DCE (*dead code elimination*, eliminação de código morto): remove as contas
//! cujo resultado ninguém lê.

use crate::analysis::{LiveVariables, solve_mfp};
use crate::tac::{Function, Terminator};
use crate::typed::Purity;

/// Remove código morto até nada mais mudar.
///
/// Uma instrução removida deixa de ler os seus operandos, e as que os
/// calculavam podem morrer em seguida, inclusive em outro bloco.
pub fn eliminate_dead_code(function: &mut Function) {
    while remove_dead_code(function) {}
}

/// Percorre cada bloco de trás para a frente, com as Variáveis vivas de cada
/// ponto, e diz se removeu alguma coisa.
///
/// Só sai o que é [`Purity::Pure`]. Uma divisão por zero ou uma chamada que não
/// termina mudam o programa mesmo quando ninguém lê o resultado. Pelo mesmo
/// motivo, um Step com o destino morto perde só o destino.
fn remove_dead_code(function: &mut Function) -> bool {
    let solution = solve_mfp(&function.cfg, &LiveVariables);
    let mut changed = false;
    for (id, block) in function.cfg.ids().zip(&mut function.cfg.blocks) {
        let mut live = solution.exit(id).clone();
        if let Terminator::StepCall { dst, .. } = &mut block.terminator
            && dst.is_some_and(|dst| !live.contains(&dst))
        {
            *dst = None;
            changed = true;
        }
        LiveVariables::step_back_terminator(&block.terminator, &mut live);

        let mut kept = Vec::with_capacity(block.instrs.len());
        for instr in std::mem::take(&mut block.instrs).into_iter().rev() {
            let is_read = instr.dst().is_some_and(|dst| live.contains(&dst));
            if instr.effect_class() == Purity::Pure && !is_read {
                changed = true;
                continue;
            }
            LiveVariables::step_back(&instr, &mut live);
            kept.push(instr);
        }
        kept.reverse();
        block.instrs = kept;
    }
    changed
}
