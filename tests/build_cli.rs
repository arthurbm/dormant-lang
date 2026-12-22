//! `dormant build` pela CLI: os arquivos gravados, os canais e os códigos de
//! saída (issue #12).

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::cli::dormant;
use common::durable::Finished;

const INVOICE: &str = "tests/fixtures/valid/invoice.ts";

/// Um diretório que ainda não existe, só deste teste.
fn out_dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("build_cli")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[track_caller]
fn assert_success(out: &Finished) {
    assert_eq!(out.code, Some(0), "stderr: {}", out.stderr);
    assert_eq!(out.stderr, "");
    assert!(out.stdout.is_empty());
}

#[test]
fn build_cria_o_diretorio_e_grava_os_metadados() {
    let dir = out_dir("metadados").join("aninhado");
    assert_success(&dormant(&["build", INVOICE, "-o", dir.to_str().unwrap()]));

    let json = fs::read_to_string(dir.join("invoice.metadata.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    let workflow = &json["workflows"]["cobrar"];
    let steps = serde_json::json!([
        "buscarValor",
        "emitirFatura",
        "consultarPagamento",
        "enviarLembrete"
    ]);
    assert_eq!(workflow["effectSet"]["conservative"], steps);
    assert_eq!(workflow["effectSet"]["refined"], steps);
    let vars: Vec<String> = workflow["stackMaps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| point["vars"].to_string())
        .collect();
    assert_eq!(
        vars,
        [
            r#"{"pedido":"int"}"#,
            "{}",
            r#"{"fatura":"string"}"#,
            r#"{"fatura":"string"}"#,
            r#"{"fatura":"string"}"#,
            r#"{"fatura":"string"}"#,
            "{}",
        ]
    );
    assert!(!dir.join("invoice.tac").exists(), "sem --emit-tac");
}

#[test]
fn emit_tac_grava_o_tac_e_vale_em_qualquer_posicao() {
    let dir = out_dir("tac");
    let dir_arg = dir.to_str().unwrap();
    for args in [
        ["build", INVOICE, "-o", dir_arg, "--emit-tac"],
        ["build", "--emit-tac", "-o", dir_arg, INVOICE],
    ] {
        let _ = fs::remove_dir_all(&dir);
        assert_success(&dormant(&args));
        let tac = fs::read_to_string(dir.join("invoice.tac")).unwrap();
        assert!(
            tac.starts_with("workflow cobrar(pedido: int): string\n"),
            "{tac}"
        );
        assert!(
            tac.contains("  suspend #3 pago = step consultarPagamento(fatura) goto L4\n"),
            "{tac}"
        );
        assert!(dir.join("invoice.metadata.json").exists());
    }
}

#[test]
fn erro_no_programa_sai_com_1_e_nao_grava_nada() {
    let dir = out_dir("erro");
    for (path, message) in [
        ("tests/fixtures/invalid/missing-semicolon.ts", ":2:12: "),
        (
            "tests/fixtures/semantic/invalid/await-in-if.ts",
            "`principal`",
        ),
    ] {
        let out = dormant(&["build", path, "-o", dir.to_str().unwrap()]);
        assert_eq!(out.code, Some(1), "{path}");
        assert!(out.stderr.contains(message), "stderr: {}", out.stderr);
        assert!(!dir.exists(), "{path}");
    }
}

#[test]
fn erros_de_uso_do_build_saem_com_2_e_imprimem_o_uso() {
    let dir = out_dir("uso");
    let dir_arg = dir.to_str().unwrap();
    let cases: &[&[&str]] = &[
        &["build"],
        &["build", INVOICE],
        &["build", INVOICE, "-o"],
        &["build", "-o", dir_arg],
        &["build", INVOICE, INVOICE, "-o", dir_arg],
        &["build", INVOICE, "-o", dir_arg, "-o", dir_arg],
        &["build", INVOICE, "-o", dir_arg, "--desconhecida"],
        &["build", INVOICE, "-o", "--emit-tac"],
        &["build", "tests/fixtures/nao-existe.ts", "-o", dir_arg],
        // Um arquivo no lugar do diretório de saída.
        &["build", INVOICE, "-o", INVOICE],
    ];
    for args in cases {
        let out = dormant(args);
        assert_eq!(out.code, Some(2), "args: {args:?}");
        let text = out.stderr;
        for usage in [
            "uso: dormant parse <arquivo>",
            "     dormant build <arquivo.ts> -o <dir> [--emit-tac]",
        ] {
            assert!(
                text.lines().any(|line| line == usage),
                "args: {args:?}, stderr: {text}"
            );
        }
        assert!(!dir.exists(), "args: {args:?}");
    }
}

#[test]
fn build_grava_o_modulo_o_runtime_e_o_package_json() {
    let dir = out_dir("arquivos");
    let dir_arg = dir.to_str().unwrap();
    // A segunda vez regrava por cima da primeira.
    for _ in 0..2 {
        assert_success(&dormant(&["build", INVOICE, "-o", dir_arg]));
    }
    let mut names: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "dormant-runtime.js",
            "invoice.js",
            "invoice.metadata.json",
            "package.json"
        ]
    );
    let package = fs::read_to_string(dir.join("package.json")).unwrap();
    assert_eq!(package, "{\"type\":\"module\"}\n");
}

#[test]
fn build_nao_apaga_um_package_json_que_ja_existia() {
    let dir = out_dir("package");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("package.json");
    let build = || dormant(&["build", INVOICE, "-o", dir.to_str().unwrap()]);

    // Este já faz o que o módulo gerado precisa.
    let own = r#"{ "name": "loja", "type": "module" }"#;
    fs::write(&path, own).unwrap();
    assert_success(&build());
    assert_eq!(fs::read_to_string(&path).unwrap(), own);
    fs::remove_file(dir.join("invoice.js")).unwrap();

    for own in [r#"{ "name": "loja" }"#, "{ isto não é JSON"] {
        fs::write(&path, own).unwrap();
        let out = build();
        assert_eq!(out.code, Some(2));
        assert!(
            out.stderr
                .contains(r#"package.json já existe e não tem "type": "module""#),
            "{}",
            out.stderr
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), own);
        assert!(!dir.join("invoice.js").exists());
    }
}

#[test]
fn fonte_com_o_nome_do_runtime_e_recusado() {
    let dir = out_dir("colisao");
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("dormant-runtime.ts");
    fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join(INVOICE), &source).unwrap();
    let out = dormant(&[
        "build",
        source.to_str().unwrap(),
        "-o",
        dir.join("out").to_str().unwrap(),
    ]);
    assert_eq!(out.code, Some(2));
    assert!(
        out.stderr
            .contains("`dormant-runtime.js` é o nome do arquivo do Runtime"),
        "{}",
        out.stderr
    );
    assert!(!dir.join("out").exists());
}

#[test]
fn build_nao_sobrescreve_o_proprio_fonte() {
    let dir = out_dir("fonte-na-saida");
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("prog.js");
    fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join(INVOICE), &source).unwrap();
    let before = fs::read_to_string(&source).unwrap();
    let out = dormant(&[
        "build",
        source.to_str().unwrap(),
        "-o",
        dir.to_str().unwrap(),
    ]);
    assert_eq!(out.code, Some(2));
    assert!(
        out.stderr.contains("sobrescreveria o próprio fonte"),
        "{}",
        out.stderr
    );
    assert_eq!(fs::read_to_string(&source).unwrap(), before);
    assert!(!dir.join("dormant-runtime.js").exists());
}

#[test]
fn build_otimiza_o_tac_o_javascript_e_os_metadados() {
    let dir = out_dir("otimizado");
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("simular.ts");
    fs::write(
        &source,
        r#"
        function conferir(valor: int): int { return idiv(1000, valor); }
        async function buscarValor(pedido: int): Promise<int> { "use step"; return pedido; }
        async function enviarCobranca(valor: int): Promise<int> { "use step"; return valor; }
        export async function cobrar(pedido: int): Promise<int> {
          "use workflow";
          const SIMULAR = true;
          const valor = await buscarValor(pedido);
          const conferido = conferir(valor);
          const semLeitor = valor * 7;
          const total = valor + valor * 2;
          if (SIMULAR) { return total + valor * 2; }
          const pago = await enviarCobranca(total);
          return pago;
        }
        "#,
    )
    .unwrap();
    let out = dir.join("out");
    assert_success(&dormant(&[
        "build",
        source.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
        "--emit-tac",
    ]));

    let tac = fs::read_to_string(out.join("simular.tac")).unwrap();
    let cobrar = tac.split("\n\n").next().unwrap();
    assert_eq!(
        cobrar,
        "\
workflow cobrar(pedido: int): int
  var valor: int
  var conferido: int
  var total: int
  var $t0: int
  var $t1: int
  var $t2: int
L0:
  suspend #0 valor = step buscarValor(pedido) goto L1
L1:
  conferido = call conferir(valor) [pode falhar]
  $t0 = valor * 2
  total = valor + $t0
  goto L2
L2:
  $t1 = $t0
  $t2 = total + $t1
  return $t2"
    );
    let module = fs::read_to_string(out.join("simular.js")).unwrap();
    assert!(module.contains("$conferido_3 = $$conferir("), "{module}");
    assert!(!module.contains("SIMULAR"), "{module}");
    let json = fs::read_to_string(out.join("simular.metadata.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        json["workflows"]["cobrar"]["effectSet"],
        serde_json::json!({
            "conservative": ["buscarValor", "enviarCobranca"],
            "refined": ["buscarValor"]
        })
    );
}

/// O diretório de saída pode ainda não existir e, ainda assim, levar a um
/// diretório com arquivos do usuário.
#[test]
fn build_confere_o_que_ha_no_destino_depois_de_criar_o_caminho() {
    let dir = out_dir("caminho-novo");
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("prog.js");
    fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join(INVOICE), &source).unwrap();
    let before = fs::read_to_string(&source).unwrap();
    let package = dir.join("package.json");
    let build = |out: &str| {
        let out = dir.join(out);
        dormant(&[
            "build",
            source.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
    };

    let out = build("novo/..");
    assert_eq!(out.code, Some(2));
    assert!(
        out.stderr.contains("sobrescreveria o próprio fonte"),
        "{}",
        out.stderr
    );

    fs::write(&package, r#"{"type":"commonjs"}"#).unwrap();
    assert_eq!(build("outro/..").code, Some(2));
    assert_eq!(
        fs::read_to_string(&package).unwrap(),
        r#"{"type":"commonjs"}"#
    );
    assert_eq!(fs::read_to_string(&source).unwrap(), before);
}

#[test]
fn build_nao_escreve_atraves_de_links_na_saida() {
    let dir = out_dir("links");
    fs::create_dir_all(dir.join("out")).unwrap();
    let source = dir.join("prog.ts");
    fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join(INVOICE), &source).unwrap();
    let before = fs::read_to_string(&source).unwrap();
    let other = dir.join("outro.txt");
    fs::write(&other, "do usuário").unwrap();
    // Um nome da saída é o próprio fonte, e outro leva a um arquivo alheio.
    fs::hard_link(&source, dir.join("out/prog.js")).unwrap();
    std::os::unix::fs::symlink(&other, dir.join("out/dormant-runtime.js")).unwrap();

    let out = dir.join("out");
    assert_success(&dormant(&[
        "build",
        source.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
    ]));
    assert_eq!(fs::read_to_string(&source).unwrap(), before);
    assert_eq!(fs::read_to_string(&other).unwrap(), "do usuário");
    assert!(
        fs::read_to_string(out.join("prog.js"))
            .unwrap()
            .starts_with("// Gerado")
    );
    let leftovers = fs::read_dir(&out)
        .unwrap()
        .filter(|entry| {
            let name = entry.as_ref().unwrap().file_name();
            name.to_str().unwrap().ends_with(".tmp")
        })
        .count();
    assert_eq!(leftovers, 0);
}

#[test]
fn package_json_que_nao_da_para_ler_e_recusado() {
    let dir = out_dir("package-ilegivel");
    fs::create_dir_all(dir.join("package.json")).unwrap();
    let out = dormant(&["build", INVOICE, "-o", dir.to_str().unwrap()]);
    assert_eq!(out.code, Some(2));
    assert!(
        out.stderr.contains("não consegui ler o package.json"),
        "{}",
        out.stderr
    );
    assert!(!dir.join("invoice.js").exists());

    // Um link para um arquivo que não existe também não é nosso para trocar.
    let package = dir.join("package.json");
    fs::remove_dir(&package).unwrap();
    std::os::unix::fs::symlink("falta.json", &package).unwrap();
    let out = dormant(&["build", INVOICE, "-o", dir.to_str().unwrap()]);
    assert_eq!(out.code, Some(2));
    assert_eq!(
        fs::read_link(&package).unwrap().to_str(),
        Some("falta.json")
    );
}

/// O arquivo temporário não pode precisar de um nome maior que o final.
#[test]
fn build_aceita_nomes_do_tamanho_maximo() {
    let dir = out_dir("nome-longo");
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join(format!("{}.ts", "a".repeat(255 - ".metadata.json".len())));
    fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join(INVOICE), &source).unwrap();
    let out = dir.join("out");
    assert_success(&dormant(&[
        "build",
        source.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
    ]));
    assert_eq!(fs::read_dir(&out).unwrap().count(), 4);
}
