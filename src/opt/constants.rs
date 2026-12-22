//! Troca pelo valor o que a Propagação de constantes descobriu, e remove os
//! caminhos que nunca executam.

use crate::analysis::{ConstantPropagation, Constants, Knowledge, solve_mfp};
use crate::cfg::Cfg;
use crate::tac::{Constant, Function, Instr, Local, Operand, Terminator};
use crate::value::Value;

/// Propaga e dobra constantes até nada mais mudar.
///
/// Remover um ramo que nunca executa tira um dos caminhos que se encontravam
/// adiante, e um lugar que recebia dois valores pode passar a receber um só.
/// Por isso o passe repete enquanto algum desvio for resolvido.
pub fn propagate_constants(function: &mut Function) {
    loop {
        function.cfg = replace_constants(function);
        if !resolve_branches(&mut function.cfg) {
            return;
        }
        function.cfg.remove_unreachable();
    }
}

fn replace_constants(function: &Function) -> Cfg {
    let analysis = ConstantPropagation::new(function);
    let solution = solve_mfp(&function.cfg, &analysis);
    let mut cfg = function.cfg.clone();
    for (id, block) in function.cfg.ids().zip(&mut cfg.blocks) {
        let mut constants = solution.entry(id).clone();
        for instr in &mut block.instrs {
            // Os operandos são lidos antes de o destino ser escrito.
            replace_reads(function, &constants, instr.operands_mut());
            analysis.step_forward(instr, &mut constants);
            if let Some(dst) = instr.dst()
                && let Some(src) = constant(function, &constants, dst)
            {
                *instr = Instr::Copy { dst, src };
            }
        }
        replace_reads(function, &constants, block.terminator.operands_mut());
    }
    cfg
}

fn replace_reads(function: &Function, constants: &Constants, operands: Vec<&mut Operand>) {
    for operand in operands {
        if let Operand::Local(local) = operand
            && let Some(value) = constant(function, constants, *local)
        {
            *operand = value;
        }
    }
}

/// O valor de `local`, se é conhecido, com o tipo do lugar. O valor sozinho não
/// diz se é `int` ou `float`.
fn constant(function: &Function, constants: &Constants, local: Local) -> Option<Operand> {
    match constants.get(local) {
        Knowledge::Const(value) => Some(Operand::Const(Constant {
            value: value.clone(),
            ty: function.local_ty(local).clone(),
        })),
        _ => None,
    }
}

/// Troca por um salto todo desvio de condição constante, e diz se havia algum.
fn resolve_branches(cfg: &mut Cfg) -> bool {
    let mut resolved = false;
    for block in &mut cfg.blocks {
        if let Terminator::JumpIfFalse {
            cond: Operand::Const(cond),
            target,
            next,
        } = &block.terminator
        {
            let taken = if cond.value == Value::Bool(false) {
                *target
            } else {
                *next
            };
            block.terminator = Terminator::Jump { target: taken };
            resolved = true;
        }
    }
    resolved
}
