//! O léxico da água: o mínimo de TypeScript para atravessar um arquivo sem se
//! enganar com o que está dentro de strings, templates e comentários.
//!
//! O que ele não reconhece são expressões regulares. Decidir se um `/` divide
//! ou abre uma regex exige a gramática inteira do TypeScript, e aqui ele é
//! sempre um símbolo. Uma regex com aspas, crases ou chaves desequilibradas
//! confunde a leitura.

use crate::parser::lexical::is_line_terminator;

/// Um erro da água: o byte em que está e a mensagem.
#[derive(Debug)]
pub struct WaterError {
    pub offset: usize,
    pub message: String,
}

const REGEX_HINT: &str = "o modo `--islands` não reconhece expressões regulares, e uma com aspas, \
                          crases ou chaves pode ser a causa";

fn unbalanced(offset: usize, what: &str) -> WaterError {
    WaterError {
        offset,
        message: format!("{what} ({REGEX_HINT})"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind<'a> {
    /// Uma palavra: nome, palavra reservada ou número.
    Word(&'a str),
    /// Uma string, com o texto entre as aspas.
    Str(&'a str),
    /// O fim de um template.
    Template,
    /// O `${` de um template.
    Hole,
    /// `++` ou `--`.
    Increment,
    /// `=>`, separado do `>` que fecha um tipo genérico.
    Arrow,
    /// Qualquer outro símbolo, um caractere por vez.
    Punct(char),
}

#[derive(Debug, Clone, Copy)]
pub struct Token<'a> {
    pub kind: TokenKind<'a>,
    /// O byte em que o token começa.
    pub start: usize,
    /// Se há uma quebra de linha entre ele e o token anterior.
    pub after_newline: bool,
}

/// O que está aberto e precisa de um `}`, com o byte em que abriu.
#[derive(Debug, Clone, Copy)]
enum Open {
    Brace(usize),
    /// O `${` de um template. O `}` dele volta ao texto do template, que
    /// começa no byte `template`.
    Hole {
        start: usize,
        template: usize,
    },
}

#[derive(Debug)]
pub struct Lexer<'a> {
    source: &'a str,
    pos: usize,
    /// Uma pilha explícita, e não recursão: a profundidade vem do arquivo.
    open: Vec<Open>,
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str) -> Lexer<'a> {
        // A linha `#!/usr/bin/env node` só existe no começo do arquivo.
        let shebang = source.starts_with("#!");
        let pos = shebang.then(|| source.find(is_line_terminator).unwrap_or(source.len()));
        Lexer {
            source,
            pos: pos.unwrap_or(0),
            open: Vec::new(),
        }
    }

    /// Quantas chaves e `${` estão abertos.
    pub fn depth(&self) -> usize {
        self.open.len()
    }

    fn rest(&self) -> &'a str {
        &self.source[self.pos..]
    }

    fn eat(&mut self, text: &str) -> bool {
        let found = self.rest().starts_with(text);
        if found {
            self.pos += text.len();
        }
        found
    }

    /// O próximo token, ou `None` no fim do arquivo.
    pub fn next(&mut self) -> Result<Option<Token<'a>>, WaterError> {
        let after_newline = self.skip_trivia()?;
        let start = self.pos;
        let Some(first) = self.rest().chars().next() else {
            return match self.open.last() {
                None => Ok(None),
                Some(Open::Brace(at)) => Err(unbalanced(*at, "`{` sem o `}` correspondente")),
                Some(Open::Hole { start, .. }) => {
                    Err(unbalanced(*start, "`${` sem o `}` correspondente"))
                }
            };
        };
        self.pos += first.len_utf8();
        let kind = match first {
            '"' | '\'' => self.string(first, start)?,
            '`' => self.template(start)?,
            '{' => {
                self.open.push(Open::Brace(start));
                TokenKind::Punct('{')
            }
            '}' => match self.open.pop() {
                None => return Err(unbalanced(start, "`}` sem o `{` correspondente")),
                Some(Open::Brace(_)) => TokenKind::Punct('}'),
                Some(Open::Hole { template, .. }) => self.template(template)?,
            },
            '=' if self.eat(">") => TokenKind::Arrow,
            '+' if self.eat("+") => TokenKind::Increment,
            '-' if self.eat("-") => TokenKind::Increment,
            c if is_word_char(c) => {
                let rest = self.rest();
                self.pos += rest.find(|c| !is_word_char(c)).unwrap_or(rest.len());
                TokenKind::Word(&self.source[start..self.pos])
            }
            c => TokenKind::Punct(c),
        };
        Ok(Some(Token {
            kind,
            start,
            after_newline,
        }))
    }

    /// Pula espaços e comentários. Devolve se passou por uma quebra de linha.
    fn skip_trivia(&mut self) -> Result<bool, WaterError> {
        let start = self.pos;
        loop {
            let rest = self.rest();
            // O `\u{feff}` é a marca de ordem de bytes, que alguns editores
            // gravam no começo do arquivo.
            let text = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
            self.pos += rest.len() - text.len();
            if text.starts_with("//") {
                self.pos += text.find(is_line_terminator).unwrap_or(text.len());
            } else if let Some(comment) = text.strip_prefix("/*") {
                let Some(end) = comment.find("*/") else {
                    return Err(unbalanced(self.pos, "comentário sem fechar"));
                };
                self.pos += 2 + end + 2;
            } else {
                return Ok(self.source[start..self.pos].contains(is_line_terminator));
            }
        }
    }

    /// O resto de uma string, depois da aspa de abertura.
    fn string(&mut self, quote: char, start: usize) -> Result<TokenKind<'a>, WaterError> {
        let content = self.pos;
        let mut chars = self.rest().char_indices();
        while let Some((index, c)) = chars.next() {
            if c == quote {
                self.pos = content + index + c.len_utf8();
                return Ok(TokenKind::Str(&self.source[content..content + index]));
            }
            match c {
                '\n' | '\r' => break,
                // Uma barra no fim da linha continua a string na seguinte.
                '\\' if matches!(chars.next(), Some((_, '\r')))
                    && chars.as_str().starts_with('\n') =>
                {
                    chars.next();
                }
                _ => {}
            }
        }
        Err(unbalanced(start, "string sem fechar nesta linha"))
    }

    /// O texto do template que abriu no byte `template`, desde a crase ou desde
    /// o `}` de um `${ }`, até o próximo `${` ou a crase final.
    fn template(&mut self, template: usize) -> Result<TokenKind<'a>, WaterError> {
        let content = self.pos;
        let mut chars = self.rest().char_indices();
        while let Some((index, c)) = chars.next() {
            match c {
                '\\' => {
                    chars.next();
                }
                '`' => {
                    self.pos = content + index + 1;
                    return Ok(TokenKind::Template);
                }
                '$' if chars.as_str().starts_with('{') => {
                    self.pos = content + index + 2;
                    self.open.push(Open::Hole {
                        start: content + index,
                        template,
                    });
                    return Ok(TokenKind::Hole);
                }
                _ => {}
            }
        }
        Err(unbalanced(template, "template sem fechar"))
    }
}

/// Um caractere de nome ou de número. Nomes do TypeScript aceitam letras de
/// qualquer alfabeto.
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}
