//! Os nomes do prelúdio que o arquivo declara para si.
//!
//! Dentro de um Workflow, `idiv` é sempre o do prelúdio. Se a água tem uma
//! função `idiv` própria, o mesmo texto quer dizer uma coisa para o `tsc` e
//! outra para o Dormant, e o resultado mudaria sem aviso. Só é erro se algum
//! Workflow usa o nome: os Steps podem ter o `sleep` deles.

use std::collections::BTreeSet;

use super::lexer::{Token, TokenKind};
use crate::checker::is_prelude;

/// Onde está um token da água.
pub struct Place<'a> {
    /// Fora de qualquer chave.
    pub top_level: bool,
    pub starts_statement: bool,
    /// Se o próximo nome é o de uma função de topo.
    pub names_function: bool,
    pub previous: Option<TokenKind<'a>>,
    /// O fonte, a partir do token.
    pub rest: &'a str,
}

/// A parte do comando de topo que decide se um nome solto é uma declaração.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Binding {
    #[default]
    None,
    /// Entre `const` e o `=`: um nome ou uma desestruturação.
    Pattern,
    /// Depois do `=`, onde uma vírgula pode abrir outra declaração.
    Initializer,
    /// Entre `import` e o nome do módulo.
    Import,
}

#[derive(Debug, Default)]
pub struct PreludeNames<'a> {
    declared: BTreeSet<&'a str>,
    /// Os que um Workflow usa, com o byte de cada uso.
    read: Vec<(&'a str, usize)>,
    binding: Binding,
    /// Se o comando em curso só descreve algo para o `tsc` (`declare`).
    ambient: bool,
}

impl<'a> PreludeNames<'a> {
    /// O primeiro uso, num Workflow, de um nome que o arquivo também declara.
    pub fn conflict(&self) -> Option<(&'a str, usize)> {
        self.read
            .iter()
            .find(|(name, _)| self.declared.contains(name))
            .copied()
    }

    /// Um token de dentro de um Workflow.
    pub fn read(&mut self, token: &Token<'a>) {
        if let TokenKind::Word(name) = token.kind
            && is_prelude(name)
        {
            self.read.push((name, token.start));
        }
    }

    /// Um token de fora dos Workflows.
    pub fn declare(&mut self, token: &Token<'a>, at: &Place<'a>) {
        if at.starts_statement {
            self.binding = Binding::None;
            self.ambient = false;
        }
        let after = |words: &[&str]| matches!(at.previous, Some(TokenKind::Word(word)) if words.contains(&word));
        match token.kind {
            TokenKind::Word("declare") if at.top_level => self.ambient = true,
            TokenKind::Word("import") if at.starts_statement => self.binding = Binding::Import,
            // `import type` some na compilação, e `import(...)` e `import.meta`
            // são expressões.
            TokenKind::Word("type") | TokenKind::Punct('(' | '.')
                if self.binding == Binding::Import && after(&["import"]) =>
            {
                self.binding = Binding::None;
            }
            TokenKind::Str(_) if self.binding == Binding::Import => self.binding = Binding::None,
            TokenKind::Word("const" | "let" | "var")
                if at.starts_statement || (at.top_level && after(&["export", "declare"])) =>
            {
                self.binding = Binding::Pattern;
            }
            TokenKind::Punct('=') if at.top_level && self.binding == Binding::Pattern => {
                self.binding = Binding::Initializer;
            }
            TokenKind::Word(name)
                if is_prelude(name) && !self.ambient && self.declares(name, at) =>
            {
                self.declared.insert(name);
            }
            _ => {}
        }
    }

    /// Se `name`, neste lugar, é um nome que o arquivo cria.
    fn declares(&self, name: &str, at: &Place) -> bool {
        if at.names_function {
            return true;
        }
        let next = at.rest[name.len()..].trim_start();
        match (self.binding, at.previous) {
            (Binding::Pattern, Some(previous)) => matches!(
                previous,
                TokenKind::Word("const" | "let" | "var")
                    | TokenKind::Punct('{' | '[' | ',' | ':' | '.')
            ),
            (Binding::Initializer, Some(TokenKind::Punct(','))) => {
                at.top_level && next.starts_with(['=', ':'])
            }
            (Binding::Import, previous) => {
                // Em `idiv as dividir`, o nome criado é o outro.
                previous != Some(TokenKind::Word("type")) && !next.starts_with("as ")
            }
            (_, Some(TokenKind::Word("class" | "enum" | "namespace"))) => at.top_level,
            _ => false,
        }
    }
}
