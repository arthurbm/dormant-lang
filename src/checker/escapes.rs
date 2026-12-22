//! Decodifica os escapes de um literal de string. O parser guarda o texto como
//! foi escrito; daqui em diante o compilador trabalha com o valor.

/// Um escape que a linguagem não aceita.
#[derive(Debug, PartialEq, Eq)]
pub struct InvalidEscape {
    /// O escape como está no fonte (`\q`).
    pub escape: String,
    pub reason: &'static str,
}

/// Aceita `\"`, `\\`, `\n`, `\r`, `\t`, `\0` e `\uXXXX`. Um caractere fora do
/// plano básico do Unicode (como um emoji) é escrito com dois `\uXXXX`
/// seguidos, um par de *surrogates*. Metade de um par não é um caractere: o
/// JavaScript a aceita, mas ela não existe em UTF-8 e se perderia no
/// Checkpoint.
pub fn decode(raw: &str) -> Result<String, InvalidEscape> {
    let mut decoded = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('\\') {
        decoded.push_str(&rest[..start]);
        rest = &rest[start..];
        let (c, len) = escape(rest)?;
        decoded.push(c);
        rest = &rest[len..];
    }
    decoded.push_str(rest);
    Ok(decoded)
}

/// O caractere do escape no começo de `text` e quantos bytes ele ocupa.
fn escape(text: &str) -> Result<(char, usize), InvalidEscape> {
    let c = match text[1..].chars().next() {
        Some('"') => '"',
        Some('\\') => '\\',
        Some('n') => '\n',
        Some('r') => '\r',
        Some('t') => '\t',
        Some('0') => {
            return match text[2..].chars().next() {
                Some(digit) if digit.is_ascii_digit() => Err(InvalidEscape {
                    escape: text[..3].to_string(),
                    reason: "escape octal não é aceito",
                }),
                _ => Ok(('\0', 2)),
            };
        }
        Some('u') => return unicode(text),
        other => {
            return Err(InvalidEscape {
                escape: format!("\\{}", other.unwrap_or_default()),
                reason: "escape inválido; use `\\\"`, `\\\\`, `\\n`, `\\r`, `\\t`, `\\0` ou `\\uXXXX`",
            });
        }
    };
    Ok((c, 2))
}

/// `\uXXXX`, ou o par de surrogates `\uD8xx\uDCxx`.
fn unicode(text: &str) -> Result<(char, usize), InvalidEscape> {
    let Some(first) = code_unit(text) else {
        let digits = text[2..]
            .chars()
            .take(4)
            .take_while(char::is_ascii_hexdigit)
            .count();
        return Err(InvalidEscape {
            escape: text[..2 + digits].to_string(),
            reason: "`\\u` precisa de exatamente quatro dígitos hexadecimais",
        });
    };
    if let Some(c) = char::from_u32(first.into()) {
        return Ok((c, 6));
    }
    let pair = [first, code_unit(&text[6..]).unwrap_or_default()];
    match char::decode_utf16(pair).next() {
        Some(Ok(c)) => Ok((c, 12)),
        _ => Err(InvalidEscape {
            escape: text[..6].to_string(),
            reason: "surrogate isolado não é um caractere; escreva o par completo",
        }),
    }
}

/// O valor de um `\uXXXX` no começo de `text`.
fn code_unit(text: &str) -> Option<u16> {
    let digits = text.strip_prefix("\\u")?.get(..4)?;
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u16::from_str_radix(digits, 16).ok()
}
