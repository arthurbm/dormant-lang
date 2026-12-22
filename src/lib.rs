//! Dormant: um subconjunto de TypeScript para workflows duráveis.
//!
//! A biblioteca tem a AST ([`ast`]), o parser ([`parser`]), o universo de
//! tipos ([`ty`]), o verificador ([`checker`]), a árvore tipada que ele
//! devolve ([`typed`]), os valores em tempo de execução ([`value`]), o
//! interpretador com Replay ([`interpreter`]), o TAC ([`tac`]), o seu grafo de
//! fluxo de controle ([`cfg`]), as análises de fluxo de dados ([`analysis`]),
//! as otimizações ([`opt`]), o que é gravado em disco ([`codegen`]) e a
//! comparação entre versões ([`compat`]). O binário `dormant` (em
//! `src/main.rs`) é uma camada fina sobre a biblioteca.

pub mod analysis;
pub mod ast;
pub mod cfg;
pub mod checker;
pub mod codegen;
pub mod compat;
pub mod interpreter;
mod operators;
pub mod opt;
pub mod parser;
pub mod tac;
pub mod ty;
pub mod typed;
pub mod value;

pub use checker::{SemanticError, check_program};
pub use parser::{ParseError, parse_program};
pub use ty::Ty;
pub use typed::TypedProgram;
