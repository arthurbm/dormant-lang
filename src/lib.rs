//! Dormant: um subconjunto de TypeScript para workflows duráveis.
//!
//! A biblioteca tem a AST ([`ast`]), o parser ([`parser`]) e o universo de
//! tipos ([`ty`]). O binário `dormant` (em `src/main.rs`) é uma camada fina
//! sobre a biblioteca.

pub mod ast;
pub mod parser;
pub mod ty;

pub use parser::{ParseError, parse_program};
pub use ty::Ty;
