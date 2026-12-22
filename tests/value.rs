//! O módulo `value`: igualdades e formatação de valores em tempo de execução.
//! O codec JSON e a paridade com o JavaScript ficam em `tests/value_corpus.rs`.

use dormant::value::{Value, format_log, format_value};

fn num(n: f64) -> Value {
    Value::Num(n)
}

fn text(s: &str) -> Value {
    Value::Str(s.to_string())
}

#[test]
fn numeros_sao_formatados_como_no_javascript() {
    let cases = [
        (0.0, "0"),
        (-0.0, "0"),
        (1500.0, "1500"),
        (0.1 + 0.2, "0.30000000000000004"),
        (9007199254740992.0, "9007199254740992"),
        (123456789012345680000.0, "123456789012345680000"),
        (1e21, "1e+21"),
        (0.000001, "0.000001"),
        (1e-7, "1e-7"),
        (f64::NAN, "NaN"),
        (f64::INFINITY, "Infinity"),
        (f64::NEG_INFINITY, "-Infinity"),
    ];
    for (n, expected) in cases {
        assert_eq!(format_value(&num(n)), expected);
    }
}

#[test]
fn string_so_ganha_aspas_dentro_de_lista() {
    assert_eq!(format_value(&text("a\n\"b\"")), "a\n\"b\"");
    assert_eq!(
        format_value(&Value::List(vec![text("a\n\"b\""), text("é")])),
        r#"["a\n\"b\"", "é"]"#
    );
}

#[test]
fn listas_booleanos_e_void_tem_formato_fixo() {
    let nested = Value::List(vec![
        Value::List(vec![num(1.0), num(-0.0)]),
        Value::List(vec![]),
    ]);
    assert_eq!(format_value(&nested), "[[1, 0], []]");
    assert_eq!(format_value(&Value::Bool(true)), "true");
    assert_eq!(format_value(&Value::Bool(false)), "false");
    assert_eq!(format_value(&Value::Void), "undefined");
}

#[test]
fn console_log_junta_os_argumentos_com_espaco() {
    assert_eq!(format_log(&[]), "");
    assert_eq!(
        format_log(&[text("total"), num(1.5), Value::List(vec![text("a")])]),
        r#"total 1.5 ["a"]"#
    );
}

#[test]
fn igualdade_da_linguagem_segue_ieee_754() {
    assert!(!num(f64::NAN).strict_equals(&num(f64::NAN)));
    assert!(num(0.0).strict_equals(&num(-0.0)));
    assert!(num(2.0).strict_equals(&num(2.0)));
    assert!(text("a").strict_equals(&text("a")));
    assert!(!text("a").strict_equals(&text("b")));
    assert!(!Value::Bool(true).strict_equals(&Value::Bool(false)));
}

#[test]
fn identidade_compara_bits_com_um_nan_so() {
    // Um NaN com outros bits (sinal e carga) ainda é o mesmo valor.
    let other_nan = f64::from_bits(0xfff8_0000_0000_0001);
    assert!(other_nan.is_nan());
    assert_eq!(num(f64::NAN), num(other_nan));
    assert_ne!(num(0.0), num(-0.0));
    assert_eq!(
        Value::List(vec![num(f64::NAN), text("a")]),
        Value::List(vec![num(other_nan), text("a")])
    );
    assert_ne!(Value::List(vec![num(0.0)]), Value::List(vec![num(-0.0)]));
    assert_ne!(Value::Void, Value::Bool(false));
}
