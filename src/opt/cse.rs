//! CSE (*common subexpression elimination*, eliminação de subexpressões
//! comuns): uma conta que já foi feita vira a leitura do lugar que a guardou.

use crate::analysis::{AvailableExpressions, Expression, solve_mfp};
use crate::tac::{Function, Instr, Operand};

/// Troca as contas repetidas por cópias.
///
/// A análise diz o que chega pronto a cada bloco. Dentro dele, a mesma função
/// de transferência avança uma instrução por vez, e as repetições locais são
/// encontradas pelo mesmo caminho.
pub fn eliminate_common_subexpressions(function: &mut Function) {
    let analysis = AvailableExpressions::new(&function.cfg);
    let solution = solve_mfp(&function.cfg, &analysis);
    for (id, block) in function.cfg.ids().zip(&mut function.cfg.blocks) {
        let mut available = solution.entry(id).clone();
        block.instrs.retain_mut(|instr| {
            let holders: Vec<_> = Expression::of(instr)
                .iter()
                .flat_map(|expression| analysis.holders(expression, &available))
                .collect();
            // A solução é a do programa original, e o passo também precisa
            // ser. A cópia deixa em `dst` o mesmo valor que a conta deixava.
            analysis.step_forward(instr, &mut available);
            let (Some(dst), Some(holder)) = (instr.dst(), holders.iter().min()) else {
                return true;
            };
            if holders.contains(&dst) {
                return false;
            }
            let src = Operand::Local(*holder);
            *instr = Instr::Copy { dst, src };
            true
        });
    }
}
