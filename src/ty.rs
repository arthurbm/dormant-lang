//! O universo canônico de tipos do Dormant, compartilhado pelo verificador,
//! pelo codec de valores, pelo TAC e pelos metadados.
//!
//! `Promise` não aparece aqui: ela só existe na assinatura de Workflows e
//! Steps, nunca como tipo de um valor (ADR 0006).

use std::fmt;

/// O tipo de um valor em tempo de execução.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Ty {
    Int,
    Float,
    Bool,
    Str,
    Void,
    /// `T[]`
    List(Box<Ty>),
}

/// O texto do tipo como no fonte (`int`, `boolean`, `string[][]`). É a forma
/// gravada em `metadata.json`.
impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ty::Int => f.write_str("int"),
            Ty::Float => f.write_str("float"),
            Ty::Bool => f.write_str("boolean"),
            Ty::Str => f.write_str("string"),
            Ty::Void => f.write_str("void"),
            Ty::List(element) => write!(f, "{element}[]"),
        }
    }
}
