//! Os valores em tempo de execução: formatação, igualdades e codec JSON.
//!
//! O mesmo programa roda no interpretador em Rust e como JavaScript, e os
//! dois precisam imprimir e gravar exatamente o mesmo texto. Este módulo é o
//! lado Rust desse contrato; o lado JavaScript é `runtime/value.js`. Os dois
//! são conferidos no mesmo corpus, `tests/fixtures/values/corpus.json`.

use std::fmt;

use serde::ser::{Error as _, Serialize, SerializeMap, Serializer};
use serde_json::value::RawValue;

use crate::ty::Ty;

/// Um valor em tempo de execução.
///
/// `int` e `float` dividem a mesma variante porque em JavaScript os dois são
/// `number`. Quem os distingue é o tipo declarado ([`crate::Ty`]).
///
/// O `==` de Rust compara a **identidade** (ver [`PartialEq`] abaixo). O
/// `===` da linguagem é [`Value::strict_equals`].
#[derive(Debug, Clone)]
pub enum Value {
    Num(f64),
    Bool(bool),
    Str(String),
    List(Vec<Value>),
    Void,
}

impl Value {
    /// O `===` da linguagem, com a igualdade de números do IEEE 754:
    /// `NaN !== NaN` e `0.0 === -0.0`.
    ///
    /// # Panics
    ///
    /// Se os dois lados são listas: o verificador recusa essa comparação,
    /// porque o JavaScript compararia referências.
    pub fn strict_equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::List(_), Value::List(_)) => {
                unreachable!("o verificador recusa === entre listas")
            }
            _ => self == other,
        }
    }
}

/// Identidade: dois números são iguais se têm os mesmos bits, com todos os
/// `NaN` contados como um só. Assim `NaN == NaN` e `0.0 != -0.0`.
///
/// É a comparação da conferência do Replay e do reticulado da propagação de
/// constantes. Com a igualdade do IEEE 754, um `NaN` nunca seria igual a si
/// mesmo: o Replay acusaria divergência onde não há, e o ponto fixo da
/// análise nunca estabilizaria.
impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Num(a), Value::Num(b)) => canonical_bits(*a) == canonical_bits(*b),
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::List(a), Value::List(b)) => a == b,
            (Value::Void, Value::Void) => true,
            _ => false,
        }
    }
}

impl Eq for Value {}

/// Os bits do número, com um representante só para os muitos `NaN` do `f64`.
fn canonical_bits(n: f64) -> u64 {
    if n.is_nan() { f64::NAN } else { n }.to_bits()
}

/// A linha que `console.log(a, b, ...)` imprime, sem a quebra no fim.
pub fn format_log(args: &[Value]) -> String {
    let parts: Vec<String> = args.iter().map(format_value).collect();
    parts.join(" ")
}

/// O texto de um valor em `console.log`: uma string sai sem aspas, mas
/// dentro de uma lista ganha aspas e escapes.
pub fn format_value(value: &Value) -> String {
    match value {
        Value::Num(n) => format_number(*n),
        Value::Bool(b) => b.to_string(),
        Value::Str(s) => s.clone(),
        Value::List(items) => {
            let parts: Vec<String> = items.iter().map(format_element).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Void => "undefined".to_string(),
    }
}

fn format_element(value: &Value) -> String {
    match value {
        Value::Str(s) => serde_json::Value::from(s.as_str()).to_string(),
        _ => format_value(value),
    }
}

/// O texto que `String(n)` dá em JavaScript. O `Display` de `f64` não serve:
/// ele nunca usa expoente e escreve `-0`.
fn format_number(n: f64) -> String {
    ryu_js::Buffer::new().format(n).to_string()
}

/// A chave que marca um valor sem representação em JSON.
const MARKER: &str = "$dormant";

/// Codifica o valor em JSON, com o mesmo texto que o JavaScript geraria.
///
/// O JSON não tem `NaN`, `Infinity`, `-Infinity`, `-0` (o `JSON.stringify`
/// escreve `0`) nem `undefined`. Esses valores viram um objeto marcado, como
/// `{"$dormant":"NaN"}`. A marca não colide com dados do programa, porque a
/// linguagem não tem objetos.
///
/// Use um serializador de texto do `serde_json` (`to_string`, `to_writer`).
/// Passar por `serde_json::Value` trocaria a escrita dos números (`1e+21`
/// viraria `1e21`).
impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Value::Num(n) => match number_marker(*n) {
                Some(marker) => serialize_marker(marker, serializer),
                None => RawValue::from_string(format_number(*n))
                    .map_err(S::Error::custom)?
                    .serialize(serializer),
            },
            Value::Bool(b) => serializer.serialize_bool(*b),
            Value::Str(s) => serializer.serialize_str(s),
            Value::List(items) => serializer.collect_seq(items),
            Value::Void => serialize_marker("void", serializer),
        }
    }
}

fn number_marker(n: f64) -> Option<&'static str> {
    if n.is_nan() {
        Some("NaN")
    } else if n == f64::INFINITY {
        Some("Infinity")
    } else if n == f64::NEG_INFINITY {
        Some("-Infinity")
    } else if n == 0.0 && n.is_sign_negative() {
        Some("-0")
    } else {
        None
    }
}

fn serialize_marker<S: Serializer>(marker: &str, serializer: S) -> Result<S::Ok, S::Error> {
    let mut map = serializer.serialize_map(Some(1))?;
    map.serialize_entry(MARKER, marker)?;
    map.end()
}

/// O JSON não é um valor do tipo declarado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError {
    /// Os índices até o elemento recusado, de fora para dentro.
    path: Vec<usize>,
    expected: Ty,
    found: &'static str,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.path.is_empty() {
            f.write_str("em ")?;
            for index in &self.path {
                write!(f, "[{index}]")?;
            }
            f.write_str(": ")?;
        }
        write!(f, "esperava {}, veio {}", self.expected, self.found)
    }
}

impl std::error::Error for DecodeError {}

/// Lê um valor do tipo `ty`, recusando qualquer JSON de outro tipo.
///
/// Um `int` precisa ser inteiro, mas pode ser `NaN`, infinito ou `-0`: a
/// aritmética de `int` é a de `f64`, e um produto grande demais chega lá.
pub fn decode(json: &serde_json::Value, ty: &Ty) -> Result<Value, DecodeError> {
    decode_at(json, ty, &mut Vec::new())
}

fn decode_at(
    json: &serde_json::Value,
    ty: &Ty,
    path: &mut Vec<usize>,
) -> Result<Value, DecodeError> {
    use serde_json::Value as Json;

    let decoded = match (ty, json) {
        (Ty::Int | Ty::Float, _) => decode_number(json)
            .filter(|n| *ty == Ty::Float || !n.is_finite() || n.fract() == 0.0)
            .map(Value::Num),
        (Ty::Bool, Json::Bool(b)) => Some(Value::Bool(*b)),
        (Ty::Str, Json::String(s)) => Some(Value::Str(s.clone())),
        (Ty::Void, _) if marker_of(json) == Some("void") => Some(Value::Void),
        (Ty::List(element), Json::Array(items)) => {
            let mut values = Vec::with_capacity(items.len());
            for (index, item) in items.iter().enumerate() {
                path.push(index);
                values.push(decode_at(item, element, path)?);
                path.pop();
            }
            Some(Value::List(values))
        }
        _ => None,
    };
    decoded.ok_or_else(|| DecodeError {
        path: path.clone(),
        expected: ty.clone(),
        found: describe(json, ty),
    })
}

fn decode_number(json: &serde_json::Value) -> Option<f64> {
    match marker_of(json) {
        Some("NaN") => Some(f64::NAN),
        Some("Infinity") => Some(f64::INFINITY),
        Some("-Infinity") => Some(f64::NEG_INFINITY),
        Some("-0") => Some(-0.0),
        _ => json.as_f64(),
    }
}

/// O texto da marca, se `json` é um objeto marcado sem nenhuma outra chave.
fn marker_of(json: &serde_json::Value) -> Option<&str> {
    let object = json.as_object().filter(|object| object.len() == 1)?;
    object.get(MARKER)?.as_str()
}

/// O que veio no lugar do valor esperado, para a mensagem de erro.
fn describe(json: &serde_json::Value, expected: &Ty) -> &'static str {
    use serde_json::Value as Json;
    match json {
        Json::Null => "null",
        Json::Bool(_) => "um booleano",
        // O único número que `int` recusa é o que tem parte fracionária.
        Json::Number(_) if *expected == Ty::Int => "um número fracionário",
        Json::Number(_) => "um número",
        Json::String(_) => "uma string",
        Json::Array(_) => "uma lista",
        Json::Object(_) => "um objeto",
    }
}
