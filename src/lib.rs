//! Dormant: um subconjunto de TypeScript para workflows duráveis.
//!
//! A biblioteca tem a AST ([`ast`]), o parser ([`parser`]), o universo de
//! tipos ([`ty`]), o verificador ([`checker`]), a árvore tipada que ele
//! devolve ([`typed`]) e os valores em tempo de execução ([`value`]). O
//! binário `dormant` (em `src/main.rs`) é uma camada fina sobre a biblioteca.

pub mod ast;
pub mod checker;
pub mod parser;
pub mod ty;
pub mod typed;
pub mod value;

pub use checker::{SemanticError, check_program};
pub use parser::{ParseError, parse_program};
pub use ty::Ty;
pub use typed::TypedProgram;
