//! `parse_islands`: o que é ilha, o que é água, e o que precisa ser recusado
//! em vez de virar água em silêncio (issue #16).

mod common;

use common::named;
use dormant::ast::{Function, Param, Type};
use dormant::checker::ExternalStepDecl;
use dormant::{IslandModule, parse_islands, parse_program};

/// O Workflow que os testes põem no meio da água. Tem de propósito chaves,
/// `//` e uma diretiva falsa dentro de strings.
const WORKFLOW: &str = r#"export async function cobrar(pedido: int): Promise<string> {
  "use workflow"; // comentário com }
  const aviso = "} // \"use step\";";
  let total: int = await buscar(pedido);
  while (total > 10) { total = total - 1; }
  if (total === 3) { return aviso; } else { await sleep(DIA); }
  return "fim";
}"#;

const STEP: &str =
    r#"export async function buscar(pedido: int): Promise<int> { "use step"; return pedido; }"#;

#[track_caller]
fn islands(source: &str) -> IslandModule {
    parse_islands(source).unwrap_or_else(|err| panic!("recusado: {err}\n{source}"))
}

/// A posição e a mensagem do erro.
#[track_caller]
fn refused(source: &str) -> (usize, usize, String) {
    match parse_islands(source) {
        Ok(module) => panic!("aceito por engano: {module:#?}\n{source}"),
        Err(err) => (err.line, err.column, err.message),
    }
}

/// O arquivo precisa ser recusado na posição do trecho marcado com `«`.
#[track_caller]
fn refused_at_mark(source: &str, message: &str) {
    let mark = source.find('«').expect("falta a marca");
    let before = &source[..mark];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap().chars().count() + 1;
    let source = source.replace('«', "");
    let found = refused(&source);
    assert_eq!((found.0, found.1), (line, column), "{}\n{source}", found.2);
    assert!(found.2.contains(message), "{}\n{source}", found.2);
}

fn step_names(module: &IslandModule) -> Vec<&str> {
    module.steps.iter().map(|step| step.name.as_str()).collect()
}

fn workflow(source: &str) -> Vec<Function> {
    parse_program(source).unwrap().functions
}

/// Pedaços de TypeScript que o Dormant não lê. Nenhum contém uma diretiva de
/// verdade, e todos deixam as chaves equilibradas.
const WATER: &[&str] = &[
    "",
    "\u{feff}",
    "import { readFile } from \"node:fs/promises\";\n",
    "import type { A } from './a.js'\n",
    "type int = number;\ndeclare function sleep(ms: int): Promise<void>;\n",
    "declare function semPontoEVirgula(ms: number): Promise<void>\n",
    "interface Pedido { id: number; itens: { nome: string }[] }\n",
    "// function falsa() { \"use step\";\n",
    "/* export async function falsa() { \"use workflow\"; */\n",
    "/** } } } ` ' \" */\n",
    "const a = \"function f() { 'use step'; }\";\n",
    "const b = 'export async function f() { \"use step\"; }';\n",
    "const c = \"escape \\\" } \\\\\";\n",
    "const d = 'linha \\\n continuada }';\n",
    "const e = `} \"use step\"; ${ { x: `}${ \"}\" }{` }.x } \\` \\${ {`;\n",
    "const f = `\n\"use step\";\n`;\n",
    "const f = [`use step`, `use workflow`, \"use  step\", 'use steps', \"use step \"];\n",
    "const g = `${ (() => { return `${ { a: 1 }.a }`; })() }`;\n",
    "function livre(x: { a: number } = { a: 1 }): { b: string } { return { b: `${x.a}` }; }\n",
    "function generica<T extends { a: () => void }>(x: T): x is T & { b: 1 } { return true; }\n",
    "function sobre(a: string): void;\nfunction sobre(a: number): void;\nfunction sobre(a: any) {}\n",
    "function sobre(a: string): void\nfunction sobre(a: any): void {}\n",
    "async function* gerar(): AsyncGenerator<number> { yield 1; }\n",
    "export default class Loja { @log() static async abrir() { return 1 / 2 / 3; } }\n",
    "@decorada({ nome: \"x\" })\nexport class Outra { #privado = 1; get x() { return this.#privado; } }\n",
    "export const seta = async (x: number) => { return x; };\n",
    "namespace N { export function f() {} }\n",
    "const media = total / 2; const metade = (total) / 2;\n",
    "const semPonto = new Map<string, number>()\n",
    "type Aberto = Promise<string>\n",
    "const ação = \"ünïcode 🐉\";\r\n",
];

#[test]
fn a_agua_em_volta_nao_muda_o_workflow() {
    let expected = workflow(WORKFLOW);
    for before in WATER {
        for after in WATER {
            let module = islands(&format!("{before}{WORKFLOW}\n{after}"));
            assert_eq!(module.workflows, expected, "{before}\n---\n{after}");
            assert_eq!(module.steps, []);
        }
    }
}

#[test]
fn a_agua_em_volta_e_dentro_nao_muda_o_step() {
    let expected = [ExternalStepDecl {
        name: "buscar".to_string(),
        is_async: true,
        params: vec![Param {
            name: "pedido".to_string(),
            ty: named("int", 0),
        }],
        return_type: Type::Promise(Box::new(named("int", 0))),
    }];
    for water in WATER {
        // `export` e `import` não cabem dentro de uma função, mas o corpo é
        // pulado sem ser entendido.
        let body = STEP.replace("return pedido;", &format!("\n{water}\nreturn pedido;"));
        for source in [format!("{water}{STEP}\n{water}"), body] {
            let module = islands(&source);
            assert_eq!(module.steps, expected, "{source}");
            assert_eq!(module.workflows, [], "{source}");
        }
    }
}

#[test]
fn ilhas_e_agua_se_alternam_na_ordem_do_fonte() {
    let source = format!(
        "#!/usr/bin/env node\nimport x from 'x'\n{STEP}\nfunction livre() {{}}\n{WORKFLOW}\n\
         const y = {{ a: 1 }}\n{}\n// fim",
        STEP.replace("buscar", "outro")
            .replace("{ \"use step\"", "{ /* doc */ // }\n \"use step\"")
    );
    let module = islands(&source);
    assert_eq!(step_names(&module), ["buscar", "outro"]);
    assert_eq!(module.workflows, workflow(WORKFLOW));
}

#[test]
fn um_workflow_pode_nao_ser_exportado_nem_vir_depois_de_ponto_e_virgula() {
    let source = "let a = b\nasync function w(): Promise<void> { \"use workflow\"; }\n\
                  type T = Array<int>\nasync function v(): Promise<void> { \"use workflow\"; }";
    let module = islands(source);
    let names: Vec<_> = module.workflows.iter().map(|w| w.name.as_str()).collect();
    assert_eq!(names, ["w", "v"]);
}

/// Sem `;`, quem separa os comandos é a quebra de linha. Um `++`, um `--` ou
/// um `!` no fim da linha não esperam um operando na seguinte.
#[test]
fn um_operador_posfixo_encerra_a_linha() {
    for line in [
        "n++",
        "n--",
        "xs[0]++",
        "const a = b!",
        "const a = b[0]!",
        "const a = f()!",
        "const a = b!!",
        "let a = 1, b = a\n++b",
    ] {
        let source = format!("{line}\nasync function w(): Promise<void> {{ \"use workflow\"; }}");
        let module = islands(&source);
        assert_eq!(module.workflows[0].name, "w", "{source}");
    }
    // Aqui o operador é prefixo ou binário, e a função é um valor.
    for line in [
        "const a =\n!",
        "const a = b +",
        "f(b)\n!",
        "const a = b + +",
    ] {
        refused_at_mark(
            &format!("{line}\nasync function w() {{ «\"use workflow\"; }}"),
            "função declarada no nível superior",
        );
    }
}

#[test]
fn erro_dentro_de_um_workflow_tem_a_posicao_no_arquivo_inteiro() {
    let water = "import x from 'x';\nconst é = `}`; /* 🐉 */ ";
    let inside = |line: &str| {
        format!(
            "{water}async function w(): Promise<int> {{\n  \"use workflow\";\n  {line}\n}}\n{STEP}"
        )
    };
    for (line, message) in [
        ("const f = («) => 1;", "encontrou `)`"),
        ("let x = 1«\n  return x;", "esperava `;`"),
        ("for («;;) {}", "encontrou `;`"),
        ("return« `a`;", "encontrou ```"),
        ("return« 'a';", "encontrou `'`"),
        ("«/* bloco */ return 1;", "encontrou `/`"),
    ] {
        refused_at_mark(&inside(line), message);
    }
}

#[test]
fn a_assinatura_de_um_workflow_tambem_e_estrita() {
    refused_at_mark(
        "const a = 1;\nexport async function w«<T>(x: T): Promise<int> { \"use workflow\"; return 1; }",
        "encontrou `<`",
    );
    refused_at_mark(
        "async function w(x: int) «{ \"use workflow\"; }",
        "encontrou `{`",
    );
}

#[test]
fn step_sem_export_e_recusado() {
    refused_at_mark(
        "const a = 1;\n  «async function buscar(): Promise<int> { \"use step\"; return 1; }",
        "`buscar`: um Step precisa ser exportado",
    );
}

#[test]
fn a_assinatura_de_um_step_so_tem_o_que_o_dormant_conhece() {
    let hint = "a assinatura de um Step";
    for signature in [
        "buscar(x: «{ a: int }): Promise<int>",
        "buscar«<T>(x: T): Promise<int>",
        "buscar(x: int «= 1): Promise<int>",
        "buscar(x«?: int): Promise<int>",
        "buscar(«...x: int[]): Promise<int>",
        "buscar(x: int «| string): Promise<int>",
        "buscar(a: int, «{ b }: { b: int }): Promise<int>",
        "buscar(x: int): Promise<int «| string>",
        "buscar(x: int): Promise<«{ a: int }>",
        "buscar(x: int) «",
        "«* buscar(x: int): Promise<int>",
        "a«ção(x: int): Promise<int>",
    ] {
        let source =
            format!("import 'x';\nexport async function {signature} {{ \"use step\"; }}\n");
        // Sem tipo de retorno, o erro está na chave do corpo.
        let source = source.replace("« {", "«{").replace("  {", " {");
        refused_at_mark(&source, hint);
    }
}

#[test]
fn diretiva_malformada_em_funcao_de_topo_e_recusada() {
    let step = |directive: &str| {
        format!("export async function f(): Promise<int> {{\n  {directive}\n  return 1;\n}}")
    };
    refused_at_mark(&step("«'use step';"), "aspas duplas");
    refused_at_mark(&step("«'use workflow'"), "aspas duplas");
    refused_at_mark(&step("\"use step\"«"), "esperava `;`");
    refused_at_mark(&step("\"use workflow\"«"), "esperava `;`");
}

/// O que vem depois da string não importa: na abertura do corpo de uma função
/// de topo, ela é a diretiva, e a forma dela é conferida.
#[test]
fn diretiva_seguida_de_qualquer_coisa_nao_some() {
    for directive in ["use step", "use workflow"] {
        for body in [
            "\"DIR\"« return 1;",
            "\"DIR\"«\n  (1); return 1;",
            "\"DIR\"«, 1; return 1;",
            "\"DIR\"« + x; return 1;",
            "\"DIR\"«.length; return 1;",
            "\"DIR\"« as string; return 1;",
            "\"DIR\"«`a`; return 1;",
        ] {
            let body = body.replace("DIR", directive);
            let source = format!("export async function f(): Promise<int> {{ {body} }}\n{STEP}");
            refused_at_mark(&source, "esperava `;`");
        }
        let source = format!("export async function f(): Promise<int> {{ («\"{directive}\"); }}");
        refused_at_mark(&source, "função declarada no nível superior");
    }
}

/// O censo não tenta adivinhar se a string é uma diretiva ou um valor.
#[test]
fn o_censo_recusa_o_texto_da_diretiva_usado_como_valor() {
    for directive in ["use step", "use workflow"] {
        for source in [
            "registrar(«DIR);",
            "const a = [1, «DIR];",
            "const t = { «DIR: 1 };",
            "const t = { modo: «DIR };",
            "enum Cor { Azul = «DIR }",
            "type Diretiva =\n  | «DIR\n  | null;",
            "switch (x) { case «DIR: break; }",
            "const f = () => «DIR;",
            "const t = `${ «DIR }`;",
            "function f(x = «DIR) {}",
            "import x from «DIR;",
        ] {
            for quote in ['"', '\''] {
                let source = source.replace("DIR", &format!("{quote}{directive}{quote}"));
                let message = "função declarada no nível superior";
                refused_at_mark(&source, message);
                if !source.starts_with("import") {
                    let in_step = format!("\n{source}\nreturn pedido;");
                    refused_at_mark(&STEP.replace("return pedido;", &in_step), message);
                }
            }
        }
    }
}

#[test]
fn o_censo_vale_dentro_de_um_workflow() {
    for line in [
        "const x = «\"use step\";",
        "«\"use step\";",
        "«\"use workflow\";",
        "if (true) { «\"use step\"; }",
    ] {
        let source = format!("async function w(): Promise<void> {{ \"use workflow\"; {line} }}");
        refused_at_mark(&source, "função declarada no nível superior");
    }
}

#[test]
fn quase_uma_diretiva_no_comeco_de_uma_funcao_de_topo_e_recusada() {
    let function = |text: &str| {
        format!("const a = 1;\nasync function f(): Promise<int> {{\n  «{text};\n  return 1;\n}}")
    };
    for (text, meant) in [
        ("\"use workflows\"", "use workflow"),
        ("\"use steps\"", "use step"),
        ("\"Use workflow\"", "use workflow"),
        ("\"USE STEP\"", "use step"),
        ("\"use  step\"", "use step"),
        ("\" use workflow\"", "use workflow"),
        ("\"use step \"", "use step"),
        ("\"use step;\"", "use step"),
        ("\"use-workflow\"", "use workflow"),
        ("\"usestep\"", "use step"),
        ("\"use worflow\"", "use workflow"),
        ("\"use worfklow\"", "use workflow"),
        ("\"use stap\"", "use step"),
        ("'use steps'", "use step"),
    ] {
        let message = format!("diretiva malformada: você quis dizer `\"{meant}\";`?");
        refused_at_mark(&function(text), &message);
        let default = function(text).replace("async function f", "export default async function");
        refused_at_mark(&default, &message);
    }

    // Outras diretivas, e outros lugares.
    for text in [
        "use strict",
        "use client",
        "use server",
        "use cache",
        "use asm",
        "use memo",
        "use",
        "",
        "passo",
    ] {
        islands(&function(&format!("\"{text}\"")).replace('«', ""));
    }
    islands("function f() { g(); \"use steps\"; }\nconst g = () => { \"use workflows\"; };");
}

#[test]
fn o_censo_recusa_diretiva_fora_de_funcao_de_topo() {
    for directive in ["use step", "use workflow"] {
        for source in [
            "export const f = async () => { «DIR; return 1; };",
            "export const f = async function g() { «DIR; };",
            "export const f =\n  async function g() { «DIR; };",
            "export const f = () =>\n  async function g() { «DIR; };",
            "class A { async f(): Promise<int> { «DIR; return 1; } }",
            "export const o = { async f() { «DIR } };",
            "export async function fora() { async function dentro() { «DIR; } }",
            "export async function fora() { const x = 1; «DIR; }",
            "export async function fora() { const x = f()\n «DIR\n return 1 }",
            "export async function fora() { \"use strict\"; «DIR; }",
            "export default async function f(): Promise<int> { «DIR; return 1; }",
            "export default async () => { «DIR; };",
            "namespace N { export async function f(): Promise<int> { «DIR; return 1; } }",
            "const t = `${ (() => { «DIR; })() }`;",
            "function f(x = () => { «DIR; }) {}",
            "function f<T extends () => void>(x = class A { m() { «DIR; } }) {}",
            "declare function f(): void\nclass A { static { «DIR; } }",
            "«DIR;\nexport const x = 1;",
            "import 'x'\n«DIR",
        ] {
            for quote in ['"', '\''] {
                let literal = format!("{quote}{directive}{quote}");
                refused_at_mark(
                    &source.replace("DIR", &literal),
                    "função declarada no nível superior",
                );
            }
        }
    }
    // Também dentro do corpo de um Step.
    refused_at_mark(
        &STEP.replace("return pedido;", "const f = () => { «'use step'; };"),
        "função declarada no nível superior",
    );
}

#[test]
fn agua_que_nao_fecha_e_recusada_onde_abriu() {
    refused_at_mark("const a = 1;\nfunction f() «{ if (x) { }", "`{` sem o `}`");
    refused_at_mark("const a = {};\n  «} const b = 1;", "`}` sem o `{`");
    refused_at_mark("const a = «\"abc\nconst b = 1;", "string sem fechar");
    refused_at_mark("const a = «'abc", "string sem fechar");
    refused_at_mark("const a = «`abc ${ 1 } ", "template sem fechar");
    refused_at_mark("const a = `abc «${ 1 ", "`${` sem o `}`");
    refused_at_mark("const a = 1; «/* abc", "comentário sem fechar");
    // O corpo do Step é o último lugar em que um Workflow poderia sumir.
    let source = format!("{}\n{WORKFLOW}", STEP.replace("return pedido;", "if (x) {"));
    let (_, _, message) = refused(&source);
    assert!(
        message.contains("função declarada no nível superior"),
        "{message}"
    );
}

/// O scanner não distingue divisão de expressão regular. Quando uma regex o
/// confunde, o arquivo é recusado, e a mensagem diz o motivo provável.
#[test]
fn regex_com_aspas_ou_chaves_e_uma_limitacao_que_se_ve() {
    for regex in ["/\"/g", "/'/", "/`/", "/}/", "/\\{/"] {
        let source = STEP.replace(
            "return pedido;",
            &format!("x.match({regex});\n return pedido;"),
        );
        let (_, _, message) = refused(&format!("{source}\nconst fim = 1;\n"));
        assert!(
            message.contains("expressões regulares"),
            "{regex}: {message}"
        );
    }
    islands(&STEP.replace(
        "return pedido;",
        "x.match(/^[a-z]+\\/\\d{2,}$/gi);\n return a / b;",
    ));
}

/// Cortado em qualquer byte, o arquivo é aceito ou recusado, sem pânico nem
/// laço infinito.
#[test]
fn entradas_truncadas_nunca_quebram_o_scanner() {
    let source = format!("{}{WORKFLOW}\n{STEP}\n{}", WATER.concat(), WATER.concat());
    let source = format!("{source}\nx.match(/[\"'`}}]/);");
    let bytes = source.as_bytes();
    for end in 0..=bytes.len() {
        let _ = parse_islands(&String::from_utf8_lossy(&bytes[..end]));
        let _ = parse_islands(&String::from_utf8_lossy(&bytes[end..]));
    }
}

#[test]
fn aninhamento_profundo_na_agua_nao_estoura_a_pilha() {
    let deep = 100_000;
    let templates = format!("{}1{}", "`${".repeat(deep), "}`".repeat(deep));
    let braces = format!("{}{}", "{".repeat(deep), "}".repeat(deep));
    let module = islands(&format!("const a = {templates};\n{braces}\n{STEP}"));
    assert_eq!(step_names(&module), ["buscar"]);
}

#[test]
fn todo_terminador_de_linha_acaba_um_comentario() {
    for newline in ['\n', '\r', '\u{2028}', '\u{2029}'] {
        let source = format!(
            "#!/usr/bin/env node{newline}// texto{newline}export async function w(): Promise<int> {{ \"use workflow\"; return 1; }}"
        );
        assert_eq!(islands(&source).workflows.len(), 1, "{newline:?}");
    }
}

/// Um Workflow que usa `idiv` e `sleep`, depois de `water`.
fn uses_prelude(water: &str) -> String {
    format!(
        "{water}\nexport async function w(): Promise<int> {{ \"use workflow\"; await sleep(1); return idiv(4, 2); }}"
    )
}

#[test]
fn um_workflow_nao_usa_um_nome_do_preludio_que_o_arquivo_pode_redefinir() {
    for water in [
        "function idiv(a: int, b: int): int { return a + b; }",
        "export const idiv = Math.max;",
        "const\n  idiv = Math.max;",
        "let outro = 1, idiv /* soma */ = Math.max;",
        "const outro = 0, { idiv } = contas;",
        "const { max: idiv } = Math;",
        "const [a, ... /* resto */ idiv] = lista;",
        "for (var idiv = Math.max; false; ) {}",
        "{ var idiv = Math.max; }",
        "class idiv {}",
        "import idiv from \"./contas\";",
        "import { \"soma\" as idiv } from \"./contas\";",
        "import {\n  dividir as idiv,\n} from \"./contas\";",
        "declare const x: int;\nfunction idiv() {}",
        // Um `declare` que não é o deste nome.
        "declare const f: (a: int, idiv: int) => int;\nconst idiv = Math.max;",
        // O `tsc` aceita um `var` depois do outro.
        "declare var idiv: any;\nvar idiv: any = Math.max;",
    ] {
        let source = uses_prelude(water);
        let (line, _, message) = refused(&source);
        assert_eq!(line, source.lines().count(), "{source}");
        assert!(message.contains("`idiv` aqui é o do prelúdio"), "{message}");
        assert!(
            message.contains("`declare function idiv(a: int, b: int): int;`"),
            "{message}"
        );
    }
    // Um nome escrito com escapes pode ser qualquer um, e o erro cita o primeiro
    // que o Workflow usa.
    for water in [
        "const \\u0069div = Math.max;",
        "const id\\u{69}v = Math.max;",
    ] {
        let (_, _, message) = refused(&uses_prelude(water));
        assert!(message.contains("`sleep` aqui"), "{message}");
    }
    // O Workflow pode vir antes da declaração.
    let (_, _, message) = refused(&format!("{}\nfunction sleep() {{}}", uses_prelude("")));
    assert!(message.contains("`sleep` aqui"), "{message}");
}

/// Com o `declare`, o `tsc` garante que não há outro. O nome pode aparecer em
/// qualquer lugar da água, como propriedade, parâmetro ou variável local.
#[test]
fn um_nome_do_preludio_declarado_no_arquivo_e_aceito() {
    for declaration in [
        "declare function idiv(a: int, b: int): int;",
        "export declare function idiv(a: int, b: int): int",
        "declare const\n  idiv: (a: int, b: int) => int;",
        "declare const x: { a: int }, y: Map<int, (b: int) => int>, idiv: any;",
        "declare let idiv: any;",
    ] {
        for water in [
            "",
            "const { idiv: dividir } = contas;",
            "const x: { idiv: int } = { idiv: 12 };",
            "const x = (a: number, idiv: number) => a + idiv;",
            "import { idiv as\n  dividir } from \"./contas\";",
            "const metade = idiv(4, 2);",
            "function livre() { const idiv = 1; return idiv; }",
        ] {
            let source = uses_prelude(&format!("{declaration}\n{water}"));
            assert_eq!(islands(&source).workflows.len(), 1, "{source}");
        }
    }
}

#[test]
fn um_nome_do_preludio_que_nao_aparece_na_agua_nao_precisa_de_declare() {
    for water in [
        "",
        "// idiv\nconst texto = \"idiv\" + `idiv`;",
        "contas.idiv = contas?.idiv ?? 1;",
    ] {
        assert_eq!(islands(&uses_prelude(water)).workflows.len(), 1, "{water}");
    }
    // Sem um Workflow que use o nome, não há o que confundir.
    islands(
        "function sleep(ms: number) {}\nexport async function w(): Promise<int> { \"use workflow\"; return 1; }",
    );
}

#[test]
fn a_linha_do_erro_conta_todo_terminador_de_linha() {
    for newline in ["\n", "\r", "\r\n", "\u{2028}", "\u{2029}"] {
        let source = format!(
            "// oi{newline}{newline}export async function w(): Promise<int> {{ \"use workflow\"; return @; }}"
        );
        let (line, column, _) = refused(&source);
        assert_eq!((line, column), (3, 65), "{newline:?}");
    }
}
