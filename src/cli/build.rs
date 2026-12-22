//! `dormant build [--islands] <arquivo.ts> -o <dir> [--emit-tac]`: compila o
//! programa, com otimizações, e grava os resultados em `<dir>`.
//!
//! Com `--islands`, `<dir>/<arquivo>.js` é do `tsc`, e o módulo gerado vai ao
//! lado, em `<dir>/<arquivo>.dormant.js`.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use dormant::codegen::{RUNTIME_FILE, javascript, metadata, runtime, sibling_javascript};
use dormant::{opt, tac};

struct Options<'a> {
    source: &'a str,
    out_dir: &'a Path,
    emit_tac: bool,
    islands: bool,
}

pub fn run(args: &[String]) -> ExitCode {
    let Some(options) = parse_args(args) else {
        return super::usage_error();
    };
    let stem = Path::new(options.source)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let module = format!("{stem}.js");
    if module == RUNTIME_FILE {
        eprintln!(
            "{}: `{RUNTIME_FILE}` é o nome do arquivo do Runtime; dê outro nome ao programa",
            options.source
        );
        return super::usage_error();
    }
    let load = if options.islands {
        super::load_typed_islands
    } else {
        super::load_typed_program
    };
    let program = match load(options.source) {
        Ok(program) => program,
        Err(code) => return code,
    };
    let mut tac = tac::lower(&program);
    opt::optimize(&mut tac);
    let module = if options.islands {
        let javascript = sibling_javascript(&program, &tac, &module);
        (format!("{stem}.dormant.js"), javascript)
    } else {
        (module, javascript(&program, &tac))
    };
    let mut files = vec![
        module,
        (
            format!("{stem}.metadata.json"),
            metadata(&program, &tac).to_json(),
        ),
        (RUNTIME_FILE.to_string(), runtime()),
    ];
    // As conferências abaixo olham o que já existe no diretório. Antes de ele
    // existir, um caminho como `novo/..` não leva a lugar nenhum, e elas não
    // veriam os arquivos que a gravação encontraria.
    if let Err(err) = fs::create_dir_all(options.out_dir) {
        eprintln!("{}: {err}", options.out_dir.display());
        return super::usage_error();
    }
    match package_json(options.out_dir) {
        Ok(None) => {}
        Ok(Some(contents)) => files.push(("package.json".to_string(), contents)),
        Err(message) => {
            eprintln!("{}: {message}", options.out_dir.display());
            return super::usage_error();
        }
    }
    if options.emit_tac {
        files.push((format!("{stem}.tac"), tac.to_string()));
    }
    if let Some(name) = overwrites_source(&options, &files) {
        eprintln!(
            "{}: gravar `{name}` em {} sobrescreveria o próprio fonte",
            options.source,
            options.out_dir.display()
        );
        return super::usage_error();
    }
    match write_files(options.out_dir, &files) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{}: {err}", options.out_dir.display());
            super::usage_error()
        }
    }
}

/// As opções podem vir em qualquer ordem. `None` é erro de uso.
fn parse_args(args: &[String]) -> Option<Options<'_>> {
    let mut source = None;
    let mut out_dir = None;
    let mut emit_tac = false;
    let mut islands = false;
    let mut args = args.iter().map(String::as_str);
    while let Some(arg) = args.next() {
        match arg {
            "-o" if out_dir.is_none() => {
                out_dir = Some(args.next().filter(|dir| !dir.starts_with('-'))?);
            }
            "--emit-tac" => emit_tac = true,
            "--islands" => islands = true,
            _ if arg.starts_with('-') || source.is_some() => return None,
            _ => source = Some(arg),
        }
    }
    Some(Options {
        source: source?,
        out_dir: Path::new(out_dir?),
        emit_tac,
        islands,
    })
}

/// O `package.json` que falta em `dir` para o Node ler os `.js` de lá como
/// módulos ESM, ou `None` se o que existe já basta. O diretório de saída pode
/// ser o de um projeto, e o arquivo do projeto não é nosso para trocar.
fn package_json(dir: &Path) -> Result<Option<String>, String> {
    let path = dir.join("package.json");
    let existing = match fs::read(&path) {
        Ok(existing) => existing,
        // Um link para um arquivo que não existe também dá `NotFound`, mas o
        // nome já é de alguém.
        Err(err) if err.kind() == io::ErrorKind::NotFound && path.symlink_metadata().is_err() => {
            return Ok(Some("{\"type\":\"module\"}\n".to_string()));
        }
        Err(err) => return Err(format!("não consegui ler o package.json: {err}")),
    };
    let is_module = serde_json::from_slice(&existing)
        .is_ok_and(|json: serde_json::Value| json["type"] == "module");
    if is_module {
        Ok(None)
    } else {
        Err("o package.json já existe e não tem \"type\": \"module\"".to_string())
    }
}

/// O nome do arquivo de saída que cairia em cima do fonte, se houver: é o que
/// acontece com um `prog.js` compilado para o próprio diretório.
fn overwrites_source<'a>(options: &Options, files: &'a [(String, String)]) -> Option<&'a str> {
    let source = Path::new(options.source).canonicalize().ok()?;
    files.iter().map(|(name, _)| name.as_str()).find(|name| {
        options
            .out_dir
            .join(name)
            .canonicalize()
            .is_ok_and(|output| output == source)
    })
}

/// Grava cada arquivo, dado pelo nome e pelo conteúdo, em `dir`.
///
/// O conteúdo vai para um arquivo ao lado, que depois toma o nome final. Se o
/// nome já existe e é um link para outro arquivo, inclusive um *hard link* para
/// o fonte, só o nome é trocado, e o outro arquivo fica como estava.
fn write_files(dir: &Path, files: &[(String, String)]) -> io::Result<()> {
    // O nome não leva o do arquivo final, que já pode ter o tamanho máximo.
    let temporary = dir.join(format!(".dormant-{}.tmp", std::process::id()));
    for (name, contents) in files {
        // Só cria: um arquivo que já tenha esse nome não é nosso.
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let written = file
            .write_all(contents.as_bytes())
            .and_then(|()| fs::rename(&temporary, dir.join(name)));
        if let Err(err) = written {
            // O erro que importa é o da gravação.
            let _ = fs::remove_file(&temporary);
            return Err(err);
        }
    }
    Ok(())
}
