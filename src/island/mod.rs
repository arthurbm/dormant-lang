//! O modo `--islands`: Workflows em Dormant e Steps em TypeScript livre, no
//! mesmo arquivo.
//!
//! Uma **Island Grammar** (L. Moonen, 2001) descreve em detalhe só as
//! construções que interessam, as *ilhas*, e trata o resto do arquivo como
//! *água*, que se atravessa sem entender. Aqui há duas ilhas:
//!
//! - uma função com `"use workflow";`, lida inteira pelo parser do Dormant;
//! - uma função com `"use step";`, da qual só a assinatura é lida. O corpo é
//!   água.
//!
//! O perigo de uma Island Grammar é uma ilha malformada ser confundida com
//! água e sumir sem aviso. Por isso há um **censo**: toda diretiva do arquivo
//! precisa pertencer a uma ilha reconhecida, ou é erro.

mod lexer;

use nom::{
    IResult, Parser,
    branch::alt,
    combinator::{cut, opt, value},
    error::{Error, ErrorKind},
    multi::separated_list1,
    sequence::terminated,
};

use crate::ast::{self, Directive};
use crate::checker::ExternalStepDecl;
use crate::parser::ParseError;
use crate::parser::lexical::{ident, keyword, symbol};
use crate::parser::program;

use lexer::{Lexer, Token, TokenKind, WaterError};

/// As ilhas de um arquivo, cada grupo na ordem do fonte.
#[derive(Debug, Clone, PartialEq)]
pub struct IslandModule {
    pub workflows: Vec<ast::Function>,
    pub steps: Vec<ExternalStepDecl>,
}

/// Lê as ilhas de um arquivo TypeScript, ou devolve o primeiro erro, com a
/// linha e a coluna no arquivo inteiro.
pub fn parse_islands(source: &str) -> Result<IslandModule, ParseError> {
    let mut scanner = Scanner {
        source,
        lexer: Lexer::new(source),
        previous: None,
        prefix: None,
        header: None,
        body: None,
        module: IslandModule {
            workflows: Vec::new(),
            steps: Vec::new(),
        },
    };
    while let Some(token) = scanner.lexer.next().map_err(|err| scanner.water(err))? {
        scanner.token(token)?;
    }
    Ok(scanner.module)
}

/// O começo de uma declaração de função no nível superior do arquivo.
#[derive(Debug, Clone, Copy)]
struct Declaration {
    /// O byte do primeiro modificador (`export`, `async`) ou de `function`.
    start: usize,
    exported: bool,
    /// `export default`
    default: bool,
}

/// Uma função de topo cujo corpo ainda não abriu.
#[derive(Debug, Clone, Copy)]
struct Header {
    declaration: Declaration,
    /// Quantos `(` estão abertos.
    parens: usize,
    /// Se algum `)` já voltou ao nível zero. Antes dos parâmetros não há corpo.
    has_params: bool,
}

/// O percurso do arquivo, token a token.
struct Scanner<'a> {
    source: &'a str,
    lexer: Lexer<'a>,
    previous: Option<TokenKind<'a>>,
    /// Os modificadores lidos até aqui, se o próximo token pode ser `function`.
    prefix: Option<Declaration>,
    header: Option<Header>,
    /// A função de topo em cujo corpo o percurso está.
    body: Option<Declaration>,
    module: IslandModule,
}

impl<'a> Scanner<'a> {
    fn token(&mut self, token: Token<'a>) -> Result<(), ParseError> {
        if let TokenKind::Str("use workflow" | "use step") = token.kind
            && self.is_directive(&token)
        {
            let jumped = self.directive(&token)?;
            self.previous = Some(if jumped {
                TokenKind::Punct('}')
            } else {
                token.kind
            });
            return Ok(());
        }
        // O `{` já conta: a chave que abre o corpo está no nível 1.
        match (self.lexer.depth(), token.kind) {
            (0, TokenKind::Punct('}')) => self.body = None,
            (0, _) => self.top_level(&token),
            (1, TokenKind::Punct('{')) => self.open_brace(),
            _ => {}
        }
        self.previous = Some(token.kind);
        Ok(())
    }

    /// Um token fora de qualquer chave: acompanha as declarações de função.
    fn top_level(&mut self, token: &Token<'a>) {
        let starts_statement = self.starts_statement(token);
        if let Some(header) = &mut self.header {
            match token.kind {
                TokenKind::Punct('(') => header.parens += 1,
                TokenKind::Punct(')') => {
                    header.parens = header.parens.saturating_sub(1);
                    header.has_params |= header.parens == 0;
                }
                _ => {}
            }
            // Uma sobrecarga ou um `declare function` acaba sem corpo, num `;`
            // ou no começo do comando seguinte.
            let ended = match token.kind {
                TokenKind::Punct(';') => true,
                TokenKind::Word("extends" | "is") => false,
                TokenKind::Word(_) => header.has_params && starts_statement,
                _ => false,
            };
            if header.parens > 0 || !ended {
                return;
            }
            self.header = None;
        }

        let prefix = self.prefix.take();
        let here = Declaration {
            start: token.start,
            exported: false,
            default: false,
        };
        let TokenKind::Word(word) = token.kind else {
            return;
        };
        match word {
            // É uma palavra reservada: fora de chaves, só pode abrir um comando.
            "export" => {
                self.prefix = Some(Declaration {
                    exported: true,
                    ..here
                });
            }
            "default" => {
                self.prefix = prefix.map(|prefix| Declaration {
                    default: true,
                    ..prefix
                });
            }
            "async" | "declare" => {
                self.prefix = prefix.or(starts_statement.then_some(here));
            }
            "function" => {
                let declaration = prefix.or(starts_statement.then_some(here));
                self.header = declaration.map(|declaration| Header {
                    declaration,
                    parens: 0,
                    has_params: false,
                });
            }
            _ => {}
        }
    }

    /// Um `{` no nível superior. Ele abre o corpo da função em curso, a não
    /// ser que esteja nos parâmetros ou faça parte de um tipo, como em
    /// `function f(): { a: int } {`.
    fn open_brace(&mut self) {
        self.prefix = None;
        if let Some(header) = self.header
            && header.parens == 0
            && header.has_params
            && !self.previous.is_none_or(expects_operand)
        {
            self.body = Some(header.declaration);
            self.header = None;
        }
    }

    /// Se `token` começa um comando. Sem `;`, quem decide é a quebra de linha,
    /// desde que o comando anterior possa acabar ali.
    fn starts_statement(&self, token: &Token) -> bool {
        match self.previous {
            None | Some(TokenKind::Punct(';' | '{' | '}')) => true,
            Some(previous) => token.after_newline && !expects_operand(previous),
        }
    }

    /// Se esta string é um comando sozinho, e não um valor (`f("use step")`),
    /// uma chave de objeto ou um tipo.
    fn is_directive(&self, token: &Token) -> bool {
        // Se o resto da água não fecha, o percurso chega ao erro adiante.
        self.starts_statement(token)
            && match self.lexer.clone().next() {
                Err(_) | Ok(None) => true,
                Ok(Some(next)) => match next.kind {
                    TokenKind::Punct(';' | '}') => true,
                    TokenKind::Punct('{' | '@' | '!' | '~' | '#') => next.after_newline,
                    TokenKind::Punct(_) | TokenKind::Arrow | TokenKind::Hole => false,
                    TokenKind::Word("as" | "in" | "instanceof" | "satisfies") => false,
                    TokenKind::Word(_) | TokenKind::Str(_) | TokenKind::Template => {
                        next.after_newline
                    }
                },
            }
    }

    /// O censo: a diretiva precisa ser o primeiro comando de uma função de
    /// topo. Se for, lê a ilha. Devolve se o percurso saltou para depois dela.
    fn directive(&mut self, token: &Token) -> Result<bool, ParseError> {
        let TokenKind::Str(text) = token.kind else {
            unreachable!("uma diretiva é uma string");
        };
        let island = self.body.filter(|declaration| {
            self.lexer.depth() == 1
                && self.previous == Some(TokenKind::Punct('{'))
                && !declaration.default
        });
        let Some(declaration) = island else {
            let message = format!(
                "`\"{text}\"` só vale como primeiro comando de uma função declarada no nível \
                 superior do arquivo, e não numa arrow function, num método, numa função aninhada \
                 ou num `export default`"
            );
            return Err(self.error(token.start, message));
        };
        if self.source[token.start..].starts_with('\'') {
            let message = format!("a diretiva precisa de aspas duplas: `\"{text}\";`");
            return Err(self.error(token.start, message));
        }

        // Os parsers recebem o fonte daquele ponto até o fim do arquivo, e não
        // um recorte. A posição do erro sai do tamanho do que sobrou, e assim
        // já é a do arquivo inteiro.
        let island = &self.source[declaration.start..];
        if text == "use workflow" {
            let (rest, function) = program::function(island).map_err(|err| self.syntax(err))?;
            self.module.workflows.push(function);
            self.lexer.resume_at_top(self.source.len() - rest.len());
            self.body = None;
            return Ok(true);
        }
        let (_, step) = step_signature(island).map_err(|err| {
            let err = self.syntax(err);
            let message = format!(
                "{} (a assinatura de um Step usa só a sintaxe e os tipos do Dormant)",
                err.message
            );
            ParseError { message, ..err }
        })?;
        if !declaration.exported {
            let message = format!(
                "`{}`: um Step precisa ser exportado (`export async function`), para que o \
                 módulo gerado possa importá-lo",
                step.name
            );
            return Err(self.error(declaration.start, message));
        }
        let (_, directive) =
            program::directive(&self.source[token.start..]).map_err(|err| self.syntax(err))?;
        debug_assert_eq!(directive, Directive::Step);
        self.module.steps.push(step);
        Ok(false)
    }

    fn syntax(&self, err: nom::Err<Error<&str>>) -> ParseError {
        ParseError::from_nom(self.source, err)
    }

    fn water(&self, err: WaterError) -> ParseError {
        self.error(err.offset, err.message)
    }

    /// Um erro com mensagem própria no byte `offset`.
    fn error(&self, offset: usize, message: String) -> ParseError {
        let at = Error::new(&self.source[offset..], ErrorKind::Fail);
        ParseError {
            message,
            ..self.syntax(nom::Err::Failure(at))
        }
    }
}

/// `"export"? "async"? "function" ident "(" Params? ")" ":" Type "{"`: a regra
/// `Function` da gramática até a chave do corpo.
fn step_signature(input: &str) -> IResult<&str, ExternalStepDecl> {
    let (input, (_, is_async)) = (opt(keyword("export")), opt(keyword("async"))).parse(input)?;
    cut((
        keyword("function"),
        ident,
        symbol("("),
        step_params,
        symbol(":"),
        program::type_,
        symbol("{"),
    ))
    .map(|(_, name, _, params, _, return_type, _)| ExternalStepDecl {
        name: name.to_string(),
        is_async: is_async.is_some(),
        params,
        return_type,
    })
    .parse(input)
}

/// `Params? ")"`. Na regra da gramática um parâmetro que falha faz o parser
/// voltar ao começo da lista, e o erro sairia ali. Um Step é a fronteira com o
/// TypeScript, onde `x: { a: int }` é um engano provável, e o `cut` faz o erro
/// apontar para o tipo.
fn step_params(input: &str) -> IResult<&str, Vec<ast::Param>> {
    alt((
        value(Vec::new(), symbol(")")),
        cut(terminated(
            separated_list1(symbol(","), cut(program::param)),
            symbol(")"),
        )),
    ))
    .parse(input)
}

/// Se depois deste token ainda falta um operando ou um tipo: o comando não
/// pode acabar nele, e um `{` em seguida não abre o corpo de uma função.
fn expects_operand(token: TokenKind) -> bool {
    match token {
        TokenKind::Str(_) | TokenKind::Template => false,
        TokenKind::Hole | TokenKind::Arrow => true,
        // O `>` fecha um tipo genérico muito mais vezes do que compara.
        TokenKind::Punct(c) => !matches!(c, ')' | ']' | '}' | '>' | ';'),
        TokenKind::Word(word) => matches!(
            word,
            "await"
                | "case"
                | "default"
                | "delete"
                | "do"
                | "else"
                | "extends"
                | "in"
                | "infer"
                | "instanceof"
                | "is"
                | "keyof"
                | "new"
                | "readonly"
                | "return"
                | "throw"
                | "typeof"
                | "yield"
        ),
    }
}
