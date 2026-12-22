//! O verificador: operadores, promoção de `int` para `float`, listas e
//! strings.

mod semantic_support;

use dormant::Ty;
use dormant::typed::{BinaryOp, ExprKind};
use semantic_support::{accepts, expr, in_helper, rejects, returned, type_in_f};

/// O tipo de `const r = <source>;`, com variáveis de cada tipo à disposição.
#[track_caller]
fn type_of(source: &str) -> String {
    type_in_f(&format!("{SAMPLES} const r = {source};"), "r")
}

#[track_caller]
fn rejects_expr(source: &str, symbol: &str) -> String {
    rejects(
        &in_helper(&format!("{SAMPLES} const r = {source};")),
        "f",
        symbol,
    )
}

const SAMPLES: &str = "const i = 1; const x = 1.5; const s = \"a\"; const b = true; \
                       const is = [1]; const xs = [1.5];";

// Operadores

#[test]
fn aritmetica_preserva_int_e_promove_quando_ha_float() {
    for op in ["+", "-", "*", "%"] {
        assert_eq!(type_of(&format!("i {op} i")), "int", "{op}");
        assert_eq!(type_of(&format!("i {op} x")), "float", "{op}");
        assert_eq!(type_of(&format!("x {op} i")), "float", "{op}");
        assert_eq!(type_of(&format!("x {op} x")), "float", "{op}");
        rejects_expr(&format!("i {op} b"), op);
        rejects_expr(&format!("is {op} i"), op);
    }
    assert_eq!(type_of("-i"), "int");
    assert_eq!(type_of("-x"), "float");
    rejects_expr("-s", "-");
}

#[test]
fn barra_sempre_da_float_e_idiv_da_int() {
    assert_eq!(type_of("i / i"), "float");
    assert_eq!(type_of("idiv(i, 2)"), "int");
    rejects_expr("s / i", "/");
    rejects_expr("idiv(x, 2)", "idiv");
    rejects_expr("idiv(i)", "idiv");
    rejects_expr("idiv", "idiv");
    rejects(&in_helper("const n: int = 4 / 2;"), "f", "n");
}

#[test]
fn mais_concatena_string_com_escalares() {
    for source in ["s + s", "s + i", "x + s", "s + b", "b + s"] {
        assert_eq!(type_of(source), "string", "{source}");
    }
    rejects_expr("s + is", "+");
    rejects_expr("s - s", "-");
    rejects(
        "function g(): void {} function f(): void { const r = \"a\" + g(); }",
        "f",
        "+",
    );
}

#[test]
fn igualdade_compara_escalares_do_mesmo_tipo_e_nunca_listas() {
    for source in ["i === i", "i === x", "s !== s", "b === b"] {
        assert_eq!(type_of(source), "boolean", "{source}");
    }
    for op in ["===", "!=="] {
        rejects_expr(&format!("i {op} s"), op);
        let message = rejects_expr(&format!("is {op} is"), op);
        assert!(message.contains("lista"), "{message}");
    }
}

#[test]
fn ordem_so_compara_numeros() {
    for op in ["<", "<=", ">", ">="] {
        assert_eq!(type_of(&format!("i {op} x")), "boolean");
        let message = rejects_expr(&format!("s {op} s"), op);
        assert!(message.contains("string"), "{message}");
        rejects_expr(&format!("b {op} b"), op);
    }
}

#[test]
fn logicos_so_aceitam_boolean() {
    assert_eq!(type_of("b && !b || i < x"), "boolean");
    rejects_expr("b && i", "&&");
    rejects_expr("s || b", "||");
    rejects_expr("!i", "!");
}

// Promoção: aparece como um nó na árvore

#[test]
fn int_e_promovido_onde_se_espera_float() {
    let program = accepts(
        "function g(x: float): float { return 1; }
         function f(): float { let y: float = 2; y = 3; return g(4); }",
    );
    let one = expr(ExprKind::Int(1), Ty::Int);
    assert_eq!(
        returned(program.helper("g").unwrap()),
        &expr(ExprKind::Promote(Box::new(one)), Ty::Float)
    );
    let four = expr(ExprKind::Int(4), Ty::Int);
    assert_eq!(
        returned(program.helper("f").unwrap()),
        &expr(
            ExprKind::Call {
                helper: "g".into(),
                args: vec![expr(ExprKind::Promote(Box::new(four)), Ty::Float)],
            },
            Ty::Float
        )
    );
}

#[test]
fn divisao_entre_ints_promove_os_dois_lados() {
    let program = accepts("function f(): float { return 1 / 2; }");
    let promoted = |n| {
        let int = expr(ExprKind::Int(n), Ty::Int);
        Box::new(expr(ExprKind::Promote(Box::new(int)), Ty::Float))
    };
    assert_eq!(
        returned(program.helper("f").unwrap()),
        &expr(
            ExprKind::Binary {
                op: BinaryOp::Div,
                lhs: promoted(1),
                rhs: promoted(2),
            },
            Ty::Float
        )
    );
}

// Listas

#[test]
fn literal_de_lista_infere_o_tipo_dos_elementos() {
    assert_eq!(type_of("[1, 2]"), "int[]");
    assert_eq!(type_of("[1, 2.5]"), "float[]");
    assert_eq!(type_of("[2.5, i]"), "float[]");
    assert_eq!(type_of("[[1], [2.5]]"), "float[][]");
    assert_eq!(type_of("[[\"a\"], []]"), "string[][]");
    assert_eq!(type_of("[[], [[], [1]]]"), "int[][][]");
    let message = rejects_expr("[1, \"a\"]", "r");
    assert!(message.contains("`int` e `string`"), "{message}");
}

#[test]
fn lista_mista_promove_cada_elemento_int() {
    let program = accepts("function f(): float[] { return [1, 2.5]; }");
    let one = expr(ExprKind::Int(1), Ty::Int);
    assert_eq!(
        returned(program.helper("f").unwrap()),
        &expr(
            ExprKind::List(vec![
                expr(ExprKind::Promote(Box::new(one)), Ty::Float),
                expr(ExprKind::Float(2.5), Ty::Float),
            ]),
            Ty::List(Box::new(Ty::Float))
        )
    );
}

#[test]
fn listas_sao_invariantes_entre_int_e_float() {
    // Um literal ainda não tem tipo fixo: os elementos são promovidos.
    accepts(&in_helper("const ys: float[] = [1, 2];"));
    rejects(
        &in_helper("const is = [1]; const ys: float[] = is;"),
        "f",
        "ys",
    );
    rejects_expr("[is, [2.5]]", "r");
    rejects(
        "function g(ys: float[]): void {} function f(is: int[]): void { g(is); }",
        "f",
        "g",
    );
}

#[test]
fn lista_vazia_toma_o_tipo_do_contexto() {
    accepts(
        "function g(a: int[]): string[][] { return []; }
         function f(): string[] {
           let xs: float[] = [];
           xs = [];
           const nested: int[][] = [[], [1], []];
           g([]);
           return [];
         }",
    );
}

#[test]
fn lista_vazia_sem_contexto_e_recusada() {
    for (body, symbol) in [
        ("const xs = [];", "xs"),
        ("const xs = [[], []];", "xs"),
        ("console.log([]);", "console.log"),
        ("[];", "[]"),
    ] {
        let message = rejects(&in_helper(body), "f", symbol);
        assert!(message.contains("`[]`"), "{message}");
    }
    rejects(&in_helper("const n: int = [];"), "f", "n");
}

#[test]
fn indexacao_exige_lista_e_indice_int() {
    assert_eq!(type_of("is[0]"), "int");
    assert_eq!(type_of("[[1.5]][0]"), "float[]");
    rejects_expr("is[x]", "[]");
    rejects_expr("s[0]", "[]");
    rejects_expr("[][0]", "[]");
}

// Strings

#[test]
fn escapes_sao_decodificados() {
    let program = accepts(r#"function f(): string { return "a\"\\\n\r\t\0é\u00e9\uD83D\uDE00"; }"#);
    assert_eq!(
        returned(program.helper("f").unwrap()),
        &expr(ExprKind::Str("a\"\\\n\r\t\0éé😀".to_string()), Ty::Str)
    );
}

#[test]
fn escapes_invalidos_e_surrogates_isolados_sao_recusados() {
    for (source, symbol) in [
        (r#""\q""#, r"\q"),
        (r#""\x41""#, r"\x"),
        (r#""\u12""#, r"\u12"),
        (r#""\u{41}""#, r"\u"),
        (r#""\u+041""#, r"\u"),
        // Seria um escape octal, proibido em modo estrito.
        (r#""\01""#, r"\01"),
        (r#""\uD800""#, r"\uD800"),
        (r#""\uDC00""#, r"\uDC00"),
        (r#""\uD800\u0041""#, r"\uD800"),
        (r#""\uD800\n""#, r"\uD800"),
    ] {
        rejects_expr(source, symbol);
    }
}

// `void` e o prelúdio

#[test]
fn void_e_um_valor_que_nenhum_operador_aceita() {
    let g = "function g(): void {}";
    accepts(&format!(
        "{g} function f(): void {{ const v = g(); console.log(v); return g(); }}"
    ));
    rejects(
        &format!("{g} function f(): void {{ const v = g() === g(); }}"),
        "f",
        "===",
    );
}

#[test]
fn constantes_do_preludio_viram_literais_int() {
    for (name, value) in [
        ("SEGUNDO", 1_000),
        ("MINUTO", 60_000),
        ("HORA", 3_600_000),
        ("DIA", 86_400_000),
    ] {
        let program = accepts(&format!("function f(): int {{ return {name}; }}"));
        assert_eq!(
            returned(program.helper("f").unwrap()),
            &expr(ExprKind::Int(value), Ty::Int)
        );
    }
}

/// O log e o Checkpoint precisam ser lidos de volta, e o leitor de JSON limita
/// o aninhamento.
#[test]
fn listas_aninhadas_demais_sao_recusadas() {
    let param = |dims| format!("function f(x: int{}): void {{}}", "[]".repeat(dims));
    let literal = |dims| {
        let ty = "[]".repeat(dims);
        format!("function f(x: int{ty}): void {{ const y = [x]; }}")
    };
    let check = |source: String| dormant::check_program(&dormant::parse_program(&source).unwrap());
    assert!(check(param(64)).is_ok());
    assert!(check(literal(63)).is_ok());
    for (source, symbol) in [(param(65), "int"), (literal(64), "y")] {
        let errors = check(source).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].symbol, symbol);
        assert!(errors[0].message.contains("o limite é de 64 níveis"));
    }
}
