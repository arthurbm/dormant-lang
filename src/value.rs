//! Os valores em tempo de execução: formatação e igualdades.
//!
//! O mesmo programa roda no interpretador em Rust e como JavaScript, e os
//! dois precisam imprimir e gravar exatamente o mesmo texto. Este módulo é o
//! lado Rust desse contrato; o lado JavaScript é `runtime/value.js`. Os dois
//! são conferidos no mesmo corpus, `tests/fixtures/values/corpus.json`.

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
