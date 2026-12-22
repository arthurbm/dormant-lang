//! O corpus compartilhado de valores (`tests/fixtures/values/corpus.json`).
//!
//! Cada vetor traz o texto esperado escrito à mão, e o mesmo arquivo é
//! conferido em Rust (aqui) e em JavaScript (`tests/js/value.test.mjs`). É o
//! que garante que o interpretador e o Runtime gravam e imprimem o mesmo.
//!
//! - `accepted`: `json` é decodificado como `type`; o `console.log` do valor
//!   é `format`, e codificá-lo de novo dá `canonical` (ou `json`, se
//!   `canonical` não aparece).
//! - `rejected`: `json` é JSON válido, mas não é um `type`.
//! - `unrepresentable`: o texto não descreve nenhum valor do Dormant. O
//!   `serde_json` já o recusa ao ler; o `JSON.parse` aceita, e quem recusa é
//!   o codec.

mod common;

use common::node::{assert_success, node};
use dormant::Ty;
use dormant::value::{Value, decode, format_value};
use serde::Deserialize;

#[derive(Deserialize)]
struct Corpus {
    accepted: Vec<Accepted>,
    rejected: Vec<Rejected>,
    unrepresentable: Vec<Unrepresentable>,
}

#[derive(Deserialize)]
struct Accepted {
    #[serde(rename = "type")]
    ty: String,
    json: String,
    canonical: Option<String>,
    format: String,
}

#[derive(Deserialize)]
struct Rejected {
    #[serde(rename = "type")]
    ty: String,
    json: String,
    error: String,
}

#[derive(Deserialize)]
struct Unrepresentable {
    json: String,
}

fn corpus() -> Corpus {
    serde_json::from_str(include_str!("fixtures/values/corpus.json")).unwrap()
}

/// O tipo escrito como no fonte (`int[][]`), o inverso do `Display` de [`Ty`].
fn parse_ty(text: &str) -> Ty {
    if let Some(element) = text.strip_suffix("[]") {
        return Ty::List(Box::new(parse_ty(element)));
    }
    match text {
        "int" => Ty::Int,
        "float" => Ty::Float,
        "boolean" => Ty::Bool,
        "string" => Ty::Str,
        "void" => Ty::Void,
        _ => panic!("tipo desconhecido no corpus: {text}"),
    }
}

#[test]
fn valores_aceitos_formatam_e_voltam_ao_texto_canonico() {
    for vector in corpus().accepted {
        let json = serde_json::from_str(&vector.json).unwrap();
        let value = decode(&json, &parse_ty(&vector.ty))
            .unwrap_or_else(|err| panic!("{} como {}: {err}", vector.json, vector.ty));
        assert_eq!(format_value(&value), vector.format, "{}", vector.json);
        assert_eq!(
            serde_json::to_string(&value).unwrap(),
            vector.canonical.unwrap_or(vector.json)
        );
    }
}

#[test]
fn valores_de_outro_tipo_sao_recusados_com_o_caminho() {
    for vector in corpus().rejected {
        let json = serde_json::from_str(&vector.json).unwrap();
        let err = decode(&json, &parse_ty(&vector.ty))
            .expect_err(&format!("{} não é {}", vector.json, vector.ty));
        assert_eq!(err.to_string(), vector.error, "{}", vector.json);
    }
}

#[test]
fn textos_sem_valor_correspondente_sao_recusados_na_leitura() {
    for vector in corpus().unrepresentable {
        assert!(
            serde_json::from_str::<serde_json::Value>(&vector.json).is_err(),
            "{}",
            vector.json
        );
    }
}

/// Amarra o marcador ao valor: os vetores do corpus comparam só textos.
#[test]
fn valores_especiais_tem_marcador_proprio() {
    let cases = [
        (Value::Num(f64::NAN), r#"{"$dormant":"NaN"}"#),
        (Value::Num(f64::INFINITY), r#"{"$dormant":"Infinity"}"#),
        (Value::Num(f64::NEG_INFINITY), r#"{"$dormant":"-Infinity"}"#),
        (Value::Num(-0.0), r#"{"$dormant":"-0"}"#),
        (Value::Void, r#"{"$dormant":"void"}"#),
    ];
    for (value, json) in cases {
        let ty = match value {
            Value::Void => Ty::Void,
            _ => Ty::Float,
        };
        assert_eq!(serde_json::to_string(&value).unwrap(), json);
        assert_eq!(
            decode(&serde_json::from_str(json).unwrap(), &ty).unwrap(),
            value
        );
    }
}

#[test]
fn o_lado_javascript_passa_no_mesmo_corpus() {
    let output = node()
        .args(["--test", "tests/js/value.test.mjs"])
        .output()
        .expect("não consegui rodar o node; o Node >= 22.18 está instalado?");
    assert_success(&output);
}
