//! O verificador: assinaturas, nomes, escopos e caminhos de retorno.

mod semantic_support;

use dormant::Ty;
use semantic_support::{accepts, check, in_helper, rejects};

// Assinaturas

#[test]
fn chamada_a_funcao_declarada_depois_e_aceita() {
    let program = accepts(
        "function f(): int { return g(1); }
         function g(x: int): int { return x; }",
    );
    let g = program.helper("g").unwrap();
    assert_eq!(g.signature.params[0].name, "x");
    assert_eq!(g.signature.params[0].ty, Ty::Int);
    assert_eq!(g.signature.return_type, Ty::Int);
}

#[test]
fn funcao_duplicada_e_recusada() {
    rejects("function f(): void {} function f(): void {}", "f", "f");
}

#[test]
fn tipo_desconhecido_e_recusado_na_assinatura_e_na_declaracao() {
    rejects("function f(x: number): void {}", "f", "number");
    rejects("function f(): any { return 1; }", "f", "any");
    rejects(&in_helper("const x: Fatura = 1;"), "f", "Fatura");
}

#[test]
fn promise_nao_e_tipo_de_valor() {
    rejects("function f(x: Promise<int>): void {}", "f", "Promise");
    rejects(&in_helper("const x: Promise<int> = 1;"), "f", "Promise");
    rejects("function f(x: Promise[]): void {}", "f", "Promise");
}

#[test]
fn aridade_e_tipo_dos_argumentos_sao_conferidos() {
    let g = "function g(x: int, y: string): void {}";
    accepts(&format!("{g} function f(): void {{ g(1, \"a\"); }}"));
    for call in [
        "g();",
        "g(1);",
        "g(1, \"a\", 2);",
        "g(1, 2);",
        "g(1.5, \"a\");",
    ] {
        rejects(&format!("{g} function f(): void {{ {call} }}"), "f", "g");
    }
}

#[test]
fn so_funcoes_pelo_nome_podem_ser_chamadas() {
    rejects(&in_helper("const x = 1; x();"), "f", "x");
    rejects(&in_helper("inexistente();"), "f", "inexistente");
    rejects(
        "function g(): int { return 1; } function f(): void { g()(); }",
        "f",
        "()",
    );
    rejects(
        "function g(): int { return 1; } function f(): void { const x = g; }",
        "f",
        "g",
    );
}

// Prelúdio e palavras reservadas

#[test]
fn nomes_do_preludio_nao_podem_ser_redefinidos() {
    for name in [
        "SEGUNDO", "MINUTO", "HORA", "DIA", "sleep", "idiv", "console",
    ] {
        rejects(&format!("function {name}(): void {{}}"), name, name);
        rejects(&format!("function f({name}: int): void {{}}"), "f", name);
        rejects(&in_helper(&format!("const {name} = 1;")), "f", name);
        rejects(&in_helper(&format!("{name} = 1;")), "f", name);
    }
}

#[test]
fn palavras_reservadas_do_javascript_sao_recusadas_como_nomes() {
    for word in [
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
        "eval",
        "arguments",
    ] {
        rejects(&format!("function {word}(): void {{}}"), word, word);
        rejects(&format!("function f({word}: int): void {{}}"), "f", word);
        rejects(&in_helper(&format!("let {word} = 1;")), "f", word);
        let message = rejects(&in_helper(&format!("const x = {word};")), "f", word);
        assert!(message.contains("reservada"), "{message}");
    }
}

#[test]
fn member_so_existe_em_console_log() {
    accepts(&in_helper("console.log(1, \"a\", true);"));
    accepts(&in_helper("console.log();"));
    rejects(&in_helper("console.error(1);"), "f", "console.error");
    rejects(&in_helper("const x = console.log;"), "f", "console.log");
    rejects(&in_helper("const x = console;"), "f", "console");
    rejects(
        &in_helper("const xs = [1]; const n = xs.length;"),
        "f",
        "xs.length",
    );
    rejects(&in_helper("const s = \"a\"; s.trim();"), "f", "s.trim");
}

// Escopos

#[test]
fn nome_nao_declarado_e_recusado() {
    rejects(&in_helper("const x = y;"), "f", "y");
    rejects(&in_helper("y = 1;"), "f", "y");
    rejects(
        &in_helper("if (true) { const y = 1; } const x = y;"),
        "f",
        "y",
    );
}

#[test]
fn uso_antes_da_declaracao_e_recusado() {
    for body in [
        "const x = y; const y = 1;",
        "const y = y;",
        "y = 2; let y = 1;",
        // Em JavaScript o `y` de dentro cobre o de fora desde a chave do
        // bloco, então a leitura falharia em vez de ver o `y` de fora.
        "const y = 1; if (true) { const x = y; const y = 2; }",
    ] {
        let message = rejects(&in_helper(body), "f", "y");
        assert!(message.contains("antes da declaração"), "{message}");
    }
    // O mesmo vale para uma variável que cobre uma função.
    rejects(
        "function g(): int { return 1; } function f(): void { const g = g(); }",
        "f",
        "g",
    );
}

#[test]
fn redeclaracao_no_mesmo_escopo_e_recusada() {
    rejects(&in_helper("const x = 1; let x = 2;"), "f", "x");
    rejects("function f(x: int, x: int): void {}", "f", "x");
    rejects("function f(x: int): void { const x = 1; }", "f", "x");
}

#[test]
fn sombreamento_em_bloco_interno_ganha_outro_var_id_e_guarda_o_nome() {
    let program = accepts("function f(x: int): void { if (true) { const x = \"a\"; } x = 2; }");
    let vars = &program.helper("f").unwrap().vars;
    let seen: Vec<_> = vars.iter().map(|v| (v.name.as_str(), &v.ty)).collect();
    assert_eq!(seen, [("x", &Ty::Int), ("x", &Ty::Str)]);
}

#[test]
fn const_nao_pode_ser_reatribuida_e_let_e_parametro_podem() {
    accepts("function f(p: int): void { let x = 1; x = 2; p = x; }");
    let message = rejects(&in_helper("const x = 1; x = 2;"), "f", "x");
    assert!(message.contains("const"), "{message}");
    rejects(&in_helper("f = 1;"), "f", "f");
}

#[test]
fn atribuicao_confere_o_tipo_da_variavel() {
    rejects(&in_helper("let x = 1; x = \"a\";"), "f", "x");
    rejects(&in_helper("let x = 1; x = 1.5;"), "f", "x");
    rejects(&in_helper("let x: string = 1;"), "f", "x");
}

// Retornos

#[test]
fn return_e_conferido_contra_o_tipo_declarado() {
    rejects("function f(): int { return \"a\"; }", "f", "return");
    rejects("function f(): int { return; }", "f", "return");
    rejects("function f(): void { return 1; }", "f", "return");
    accepts("function f(): void { return; }");
    accepts("function f(): void {}");
}

#[test]
fn todo_caminho_alcancavel_de_funcao_nao_void_precisa_de_return() {
    for body in [
        "return 1;",
        "if (c) { return 1; } return 2;",
        "if (c) { return 1; } else { return 2; }",
        "if (c) { return 1; } else if (!c) { return 2; } else { return 3; }",
        "return 1; const x = 2;",
        // Sem `break` na linguagem, nada depois deste laço é alcançável.
        "while (true) { if (c) { return 1; } }",
    ] {
        accepts(&format!("function f(c: boolean): int {{ {body} }}"));
    }
    for body in [
        "",
        "if (c) { return 1; }",
        "if (c) { return 1; } else if (!c) { return 2; }",
        "if (c) { const x = 1; } else { return 2; }",
        "while (c) { return 1; }",
    ] {
        let message = rejects(
            &format!("function f(c: boolean): int {{ {body} }}"),
            "f",
            "return",
        );
        assert!(message.contains("caminho"), "{message}");
    }
}

#[test]
fn condicao_de_if_e_while_precisa_ser_boolean() {
    rejects(&in_helper("if (1) {}"), "f", "if");
    rejects(&in_helper("while (\"a\") {}"), "f", "while");
}

// Relato de erros

#[test]
fn todos_os_erros_saem_em_ordem_de_fonte_e_sem_cascata() {
    let errors = check(
        "function f(): int {
           const a = naoExiste;
           const b = a + 1;
           const c: int = \"texto\";
           return c;
         }
         function g(): void { h(); }",
    )
    .unwrap_err();
    let seen: Vec<_> = errors
        .iter()
        .map(|e| (e.function.as_str(), e.symbol.as_str()))
        .collect();
    // `b` depende de `a`, que já falhou: não gera um segundo erro.
    assert_eq!(seen, [("f", "naoExiste"), ("f", "c"), ("g", "h")]);
    assert!(errors[0].to_string().contains("`f`"), "{}", errors[0]);
    assert!(errors[0].to_string().contains("`naoExiste`"));
}
