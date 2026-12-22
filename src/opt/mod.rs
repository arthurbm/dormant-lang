//! As otimizações sobre o TAC.
//!
//! Cada passe recebe uma função, pergunta a uma análise ([`crate::analysis`])
//! o que vale em cada ponto e reescreve o CFG. O programa otimizado devolve e
//! imprime o mesmo, falha nos mesmos lugares e chama os mesmos Steps.

mod constants;
mod cse;

pub use constants::propagate_constants;
pub use cse::eliminate_common_subexpressions;
