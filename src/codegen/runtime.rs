//! O Runtime como o compilador o entrega: um arquivo só.

/// O nome com que o módulo gerado importa o Runtime.
pub const RUNTIME_FILE: &str = "dormant-runtime.js";

const VALUE: &str = include_str!("../../runtime/value.js");
const RUNTIME: &str = include_str!("../../runtime/dormant-runtime.js");

/// A linha com que o Runtime importa `value.js` no repositório.
const VALUE_IMPORT: &str =
    "import { decode, decodeAny, encode, formatLog, formatValue, idiv } from \"./value.js\";\n";

/// O conteúdo de [`RUNTIME_FILE`].
///
/// No repositório, o codec e o Runtime são dois módulos, porque o prelúdio
/// também usa o codec. Aqui eles são emendados num só: `value.js` não importa
/// nada, então basta trocar a linha que o importa pelo texto dele.
pub fn runtime() -> String {
    let (before, after) = RUNTIME
        .split_once(VALUE_IMPORT)
        .expect("runtime/dormant-runtime.js importa value.js com esta linha");
    [before, VALUE, after].concat()
}
