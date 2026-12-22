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
//! água e sumir sem aviso. Por isso há um **censo**: toda string do arquivo com
//! o texto exato de uma diretiva precisa ser a diretiva de uma ilha
//! reconhecida, ou é erro. O censo não tenta adivinhar se ela é uma diretiva
//! fora do lugar ou um valor, porque um palpite errado faria uma ilha sumir.

mod lexer;
mod names;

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
use names::PreludeNames;

/// O texto de cada diretiva, sem as aspas.
const DIRECTIVES: [&str; 2] = ["use workflow", "use step"];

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
        in_workflow: false,
        names: PreludeNames::default(),
        module: IslandModule {
            workflows: Vec::new(),
            steps: Vec::new(),
        },
    };
    while let Some(token) = scanner.lexer.next().map_err(|err| scanner.water(err))? {
        scanner.token(token)?;
    }
    if let Some((name, offset)) = scanner.names.conflict() {
        let message = format!(
            "`{name}` aqui é o do prelúdio do Dormant, mas o nome também aparece fora dos \
             Workflows; se lá ele é outra coisa, renomeie-o; se é o do prelúdio, declare-o no topo \
             do arquivo (`{}`)",
            ambient_declaration(name)
        );
        return Err(scanner.error(offset, message));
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

/// O token anterior ao que está sendo lido.
#[derive(Debug, Clone, Copy)]
struct Previous<'a> {
    kind: TokenKind<'a>,
    /// Se depois dele ainda falta um operando ou um tipo: o comando não pode
    /// acabar nele, e um `{` em seguida não abre o corpo de uma função.
    expects_operand: bool,
}

/// O percurso do arquivo, token a token.
struct Scanner<'a> {
    source: &'a str,
    lexer: Lexer<'a>,
    previous: Option<Previous<'a>>,
    /// Os modificadores lidos até aqui, se o próximo token pode ser `function`.
    prefix: Option<Declaration>,
    header: Option<Header>,
    /// A função de topo em cujo corpo o percurso está.
    body: Option<Declaration>,
    /// Se esse corpo é o de um Workflow.
    in_workflow: bool,
    names: PreludeNames<'a>,
    module: IslandModule,
}

impl<'a> Scanner<'a> {
    fn token(&mut self, token: Token<'a>) -> Result<(), ParseError> {
        if let TokenKind::Str(text) = token.kind {
            self.census(&token, text)?;
        }
        self.track_name(&token);
        // O `{` já conta: a chave que abre o corpo está no nível 1.
        match (self.lexer.depth(), token.kind) {
            (0, TokenKind::Punct('}')) => {
                self.body = None;
                self.in_workflow = false;
            }
            (0, _) => self.top_level(&token),
            (1, TokenKind::Punct('{')) => self.open_brace(),
            _ => {}
        }
        self.previous = Some(Previous {
            kind: token.kind,
            expects_operand: self.expects_operand(&token),
        });
        Ok(())
    }

    /// Anota os nomes do prelúdio, separando os Workflows do resto do arquivo.
    fn track_name(&mut self, token: &Token<'a>) {
        if self.in_workflow {
            self.names.in_workflow(token);
            return;
        }
        let top_level = self.lexer.depth() == 0;
        let at = names::Place {
            top_level,
            starts_statement: top_level && self.starts_statement(token),
            previous: self.previous.map(|previous| previous.kind),
        };
        self.names.in_water(token, &at);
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
            && self
                .previous
                .is_some_and(|previous| !previous.expects_operand)
        {
            self.body = Some(header.declaration);
            self.header = None;
        }
    }

    /// Se `token` começa um comando. Sem `;`, quem decide é a quebra de linha,
    /// desde que o comando anterior possa acabar ali.
    fn starts_statement(&self, token: &Token) -> bool {
        let Some(previous) = self.previous else {
            return true;
        };
        matches!(previous.kind, TokenKind::Punct(';' | '{' | '}'))
            || (token.after_newline && !previous.expects_operand)
    }

    /// O valor de [`Previous::expects_operand`] para este token.
    fn expects_operand(&self, token: &Token) -> bool {
        match token.kind {
            TokenKind::Str(_) | TokenKind::Template => false,
            // Antes do operando, um `++` prefixo; depois, um posfixo. Nenhum
            // dos dois aceita uma função ou uma chave em seguida.
            TokenKind::Increment => false,
            TokenKind::Hole | TokenKind::Arrow => true,
            // O `!` do TypeScript em `b!` vem depois de um operando, na mesma
            // linha. A negação vem no lugar de um.
            TokenKind::Punct('!') => {
                token.after_newline
                    || self
                        .previous
                        .is_none_or(|previous| previous.expects_operand)
            }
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

    /// O censo de uma string. Se ela é a diretiva de uma função de topo, lê a
    /// ilha. O percurso segue por dentro da ilha como se fosse água, e assim o
    /// censo vale também ali.
    fn census(&mut self, token: &Token, text: &str) -> Result<(), ParseError> {
        // Se a string abre o corpo de uma função de topo.
        let function = self.body.filter(|_| {
            self.lexer.depth() == 1
                && self
                    .previous
                    .is_some_and(|previous| previous.kind == TokenKind::Punct('{'))
        });
        if !DIRECTIVES.contains(&text) {
            let meant = DIRECTIVES.iter().find(|name| is_almost(text, name));
            return match (function, meant) {
                (Some(_), Some(meant)) => {
                    let message = format!("diretiva malformada: você quis dizer `\"{meant}\";`?");
                    Err(self.error(token.start, message))
                }
                _ => Ok(()),
            };
        }
        let Some(declaration) = function.filter(|declaration| !declaration.default) else {
            let message = format!(
                "`\"{text}\"` só vale como primeiro comando de uma função declarada no nível \
                 superior do arquivo, e não numa arrow function, num método, numa função \
                 aninhada, num `export default` ou como valor (se é só um texto, escreva-o entre \
                 crases)"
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
        //
        // A diretiva vem primeiro. Sozinho, o `program::function` leria
        // `"use workflow" + x;` como um comando qualquer.
        let (_, directive) =
            program::directive(&self.source[token.start..]).map_err(|err| self.syntax(err))?;
        let island = &self.source[declaration.start..];
        if directive == Directive::Workflow {
            let (_, function) = program::function(island).map_err(|err| self.syntax(err))?;
            self.module.workflows.push(function);
            self.in_workflow = true;
            return Ok(());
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
        self.module.steps.push(step);
        Ok(())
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

/// Como o arquivo declara para o `tsc` um nome do prelúdio.
fn ambient_declaration(name: &str) -> String {
    match name {
        "sleep" => "declare function sleep(ms: int): Promise<void>;".to_string(),
        "idiv" => "declare function idiv(a: int, b: int): int;".to_string(),
        constant => format!("declare const {constant}: int;"),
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

/// Se `text` é a diretiva `directive` com um engano: maiúsculas, espaços ou
/// pontuação a mais, ou uma letra trocada, a mais, a menos ou fora de ordem.
fn is_almost(text: &str, directive: &str) -> bool {
    let letters = |text: &str| -> Vec<char> {
        let text = text.chars().filter(|c| c.is_alphabetic());
        text.flat_map(char::to_lowercase).collect()
    };
    let (text, directive) = (letters(text), letters(directive));
    let start = common_len(text.iter(), directive.iter());
    let (text, directive) = (&text[start..], &directive[start..]);
    let end = common_len(text.iter().rev(), directive.iter().rev());
    // O que sobra no meio, tirado o que é igual nas duas pontas.
    match (
        &text[..text.len() - end],
        &directive[..directive.len() - end],
    ) {
        ([] | [_], [] | [_]) => true,
        ([a, b], [c, d]) => (a, b) == (d, c),
        _ => false,
    }
}

/// Quantos caracteres são iguais desde o começo.
fn common_len<'a>(a: impl Iterator<Item = &'a char>, b: impl Iterator<Item = &'a char>) -> usize {
    a.zip(b).take_while(|(a, b)| a == b).count()
}
