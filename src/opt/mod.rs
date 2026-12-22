//! As otimizações sobre o TAC.
//!
//! Cada passe recebe uma função, pergunta a uma análise ([`crate::analysis`])
//! o que vale em cada ponto e reescreve o CFG. O programa otimizado devolve e
//! imprime o mesmo, falha nos mesmos lugares e chama os mesmos Steps.

mod constants;
mod cse;
mod dce;

use crate::tac::TacProgram;

pub use constants::propagate_constants;
pub use cse::eliminate_common_subexpressions;
pub use dce::eliminate_dead_code;

/// Otimiza todas as funções do programa.
///
/// A ordem importa. Constantes vêm primeiro, porque trocar um lugar pelo seu
/// valor revela contas iguais para a CSE e ramos que nunca executam. A DCE vem
/// por último e remove o que ficou sem leitor.
pub fn optimize(program: &mut TacProgram) {
    let TacProgram {
        workflows,
        steps,
        helpers,
    } = program;
    for function in workflows.iter_mut().chain(steps).chain(helpers) {
        propagate_constants(function);
        eliminate_common_subexpressions(function);
        eliminate_dead_code(function);
    }
}
