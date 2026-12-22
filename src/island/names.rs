//! Os nomes do prelúdio que aparecem fora dos Workflows.
//!
//! Dentro de um Workflow, `idiv` é sempre o do prelúdio. Se o arquivo tem um
//! `idiv` próprio, o mesmo texto quer dizer uma coisa para o `tsc` e outra para
//! o Dormant, e o resultado mudaria sem aviso.
//!
//! São muitas as formas de criar um nome em TypeScript (`import`,
//! desestruturação, `for (var …)`), e reconhecê-las exigiria a gramática
//! inteira. Como no censo das diretivas, a regra não tenta adivinhar. O uso de
//! um nome num Workflow é aceito em dois casos:
//!
//! - o arquivo o declara com `declare function`, `declare const` ou `declare
//!   let`. O `tsc` não deixa o mesmo arquivo criar outro com esse nome;
//! - o nome não aparece na água. Então nada no arquivo o cria.

use std::collections::BTreeSet;

use super::lexer::{Token, TokenKind};
use crate::checker::is_workflow_prelude;

/// Onde está um token da água.
pub struct Place<'a> {
    /// Fora de qualquer chave.
    pub top_level: bool,
    pub starts_statement: bool,
    pub previous: Option<TokenKind<'a>>,
}

/// O avanço num comando `declare`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Ambient {
    #[default]
    None,
    /// Logo depois de `declare`.
    Keyword,
    /// O próximo token é o nome. `list` diz se pode haver outros, separados
    /// por vírgula.
    Name { list: bool },
    /// Depois do nome, com a quantidade de parênteses, colchetes e `<` abertos.
    /// Uma vírgula dentro deles não separa declarações.
    Rest { nesting: usize },
}

#[derive(Debug, Default)]
pub struct PreludeNames<'a> {
    ambient: Ambient,
    declared: BTreeSet<&'a str>,
    /// Os que aparecem na água sem ser num `declare`.
    in_water: BTreeSet<&'a str>,
    /// Se há um nome escrito com escapes (`D\u0049A`), que pode ser qualquer um.
    has_escapes: bool,
    /// Quantos `.` seguidos vieram antes: um acessa uma propriedade, e três são
    /// as reticências, que podem criar um nome.
    dots: usize,
    /// Os que um Workflow usa, com o byte de cada uso.
    used: Vec<(&'a str, usize)>,
}

impl<'a> PreludeNames<'a> {
    /// O primeiro uso, num Workflow, de um nome que o arquivo pode ter
    /// redefinido.
    pub fn conflict(&self) -> Option<(&'a str, usize)> {
        self.used
            .iter()
            .find(|(name, _)| {
                !self.declared.contains(name) && (self.has_escapes || self.in_water.contains(name))
            })
            .copied()
    }

    /// Um token de dentro de um Workflow.
    pub fn in_workflow(&mut self, token: &Token<'a>) {
        if let TokenKind::Word(name) = token.kind
            && is_workflow_prelude(name)
        {
            self.used.push((name, token.start));
        }
    }

    /// Um token da água.
    pub fn in_water(&mut self, token: &Token<'a>, at: &Place<'a>) {
        let declares = at.top_level && self.advance_ambient(token, at);
        match token.kind {
            TokenKind::Word(name) if is_workflow_prelude(name) => {
                if declares {
                    self.declared.insert(name);
                } else if self.dots != 1 {
                    self.in_water.insert(name);
                }
            }
            TokenKind::Word(word)
                if word.starts_with('u') && at.previous == Some(TokenKind::Punct('\\')) =>
            {
                self.has_escapes = true;
            }
            _ => {}
        }
        let is_dot = token.kind == TokenKind::Punct('.');
        self.dots = if is_dot { self.dots + 1 } else { 0 };
    }

    /// Acompanha um `declare` de topo e diz se este token é o nome declarado.
    fn advance_ambient(&mut self, token: &Token, at: &Place) -> bool {
        let is_keyword = token.kind == TokenKind::Word("declare")
            && (at.starts_statement || at.previous == Some(TokenKind::Word("export")));
        let (next, declares) = match (self.ambient, token.kind) {
            _ if is_keyword => (Ambient::Keyword, false),
            (Ambient::Keyword, TokenKind::Word("function")) => {
                (Ambient::Name { list: false }, false)
            }
            (Ambient::Keyword, TokenKind::Word("const" | "let")) => {
                (Ambient::Name { list: true }, false)
            }
            (Ambient::Name { list: true }, _) => (Ambient::Rest { nesting: 0 }, true),
            (Ambient::Name { list: false }, _) => (Ambient::None, true),
            (Ambient::Rest { nesting: 0 }, TokenKind::Punct(',')) => {
                (Ambient::Name { list: true }, false)
            }
            // Depois da vírgula, porque um tipo pode acabar em `}`.
            (Ambient::Rest { .. }, _) if at.starts_statement => (Ambient::None, false),
            (Ambient::Rest { nesting }, TokenKind::Punct('(' | '[' | '<')) => (
                Ambient::Rest {
                    nesting: nesting + 1,
                },
                false,
            ),
            (Ambient::Rest { nesting }, TokenKind::Punct(')' | ']' | '>')) => {
                let nesting = nesting.saturating_sub(1);
                (Ambient::Rest { nesting }, false)
            }
            (rest @ Ambient::Rest { .. }, _) => (rest, false),
            _ => (Ambient::None, false),
        };
        self.ambient = next;
        declares
    }
}
