//! Os nomes que um programa não pode declarar: as palavras reservadas do
//! JavaScript e os nomes do prelúdio.

/// Palavras reservadas do JavaScript em modo estrito e em módulos ESM (*ES
/// modules*), além das que o parser já reserva. Um programa que as usasse como
/// nome não seria TypeScript válido.
const JS_RESERVED: &[&str] = &[
    "arguments",
    "break",
    "case",
    "catch",
    "class",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "enum",
    "eval",
    "extends",
    "finally",
    "for",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "try",
    "typeof",
    "var",
    "void",
    "with",
    "yield",
];

pub fn is_js_reserved(name: &str) -> bool {
    JS_RESERVED.contains(&name)
}

/// Um nome que existe em todo programa sem ser declarado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prelude {
    /// Uma unidade de tempo, em milissegundos.
    Constant(i64),
    /// `idiv(a: int, b: int): int`
    Idiv,
    /// `sleep(ms: int): Promise<void>`
    Sleep,
    /// `console`, que só serve para `console.log`.
    Console,
}

pub fn prelude(name: &str) -> Option<Prelude> {
    match name {
        "SEGUNDO" => Some(Prelude::Constant(1_000)),
        "MINUTO" => Some(Prelude::Constant(60_000)),
        "HORA" => Some(Prelude::Constant(3_600_000)),
        "DIA" => Some(Prelude::Constant(86_400_000)),
        "idiv" => Some(Prelude::Idiv),
        "sleep" => Some(Prelude::Sleep),
        "console" => Some(Prelude::Console),
        _ => None,
    }
}

/// Se um Workflow pode usar `name` do prelúdio. O `console` fica de fora: num
/// Workflow ele é sempre erro.
pub fn is_workflow_prelude(name: &str) -> bool {
    prelude(name).is_some_and(|prelude| prelude != Prelude::Console)
}

/// O motivo por que `name` não pode ser declarado, se houver.
pub fn why_not_declarable(name: &str) -> Option<&'static str> {
    if is_js_reserved(name) {
        Some("palavra reservada do JavaScript não pode ser usada como nome")
    } else if prelude(name).is_some() {
        Some("nome do prelúdio não pode ser redefinido")
    } else {
        None
    }
}
