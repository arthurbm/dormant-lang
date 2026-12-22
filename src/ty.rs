//! O universo canônico de tipos do Dormant, compartilhado pelo verificador,
//! pelo codec de valores, pelo TAC e pelos metadados.
//!
//! `Promise` não aparece aqui: ela só existe na assinatura de Workflows e
//! Steps, nunca como tipo de um valor (ADR 0006).

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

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

impl Ty {
    const SCALARS: [Ty; 5] = [Ty::Int, Ty::Float, Ty::Bool, Ty::Str, Ty::Void];

    /// O tipo escalar com este nome no fonte.
    pub fn scalar(name: &str) -> Option<Ty> {
        Ty::SCALARS.into_iter().find(|ty| ty.to_string() == name)
    }

    /// `T[]`, `T[][]`…: este tipo dentro de `dims` listas.
    pub fn nested(self, dims: usize) -> Ty {
        (0..dims).fold(self, |element, _| Ty::List(Box::new(element)))
    }
}

/// O texto do tipo como no fonte (`int`, `boolean`, `string[][]`). É a forma
/// gravada em `metadata.json`, e o único lugar do compilador com esses nomes.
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

/// O texto do [`Display`](fmt::Display).
impl Serialize for Ty {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Ty {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Ty, D::Error> {
        let text = String::deserialize(deserializer)?;
        let scalar = text.trim_end_matches("[]");
        let dims = (text.len() - scalar.len()) / "[]".len();
        match Ty::scalar(scalar) {
            Some(ty) => Ok(ty.nested(dims)),
            None => Err(de::Error::custom(format!("`{text}` não é um tipo"))),
        }
    }
}
