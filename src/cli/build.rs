//! `dormant build <arquivo.ts> -o <dir> [--emit-tac]`: compila o programa e
//! grava os resultados em `<dir>`.

use std::io;
use std::path::Path;
use std::process::ExitCode;

use dormant::codegen::metadata;
use dormant::tac;

struct Options<'a> {
    source: &'a str,
    out_dir: &'a Path,
    emit_tac: bool,
}

pub fn run(args: &[String]) -> ExitCode {
    let Some(options) = parse_args(args) else {
        return super::usage_error();
    };
    let program = match super::load_typed_program(options.source) {
        Ok(program) => program,
        Err(code) => return code,
    };
    let tac = tac::lower(&program);
    let mut files = vec![("metadata.json", metadata(&program, &tac).to_json())];
    if options.emit_tac {
        files.push(("tac", tac.to_string()));
    }
    match write_files(&options, &files) {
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
    let mut args = args.iter().map(String::as_str);
    while let Some(arg) = args.next() {
        match arg {
            "-o" if out_dir.is_none() => {
                out_dir = Some(args.next().filter(|dir| !dir.starts_with('-'))?);
            }
            "--emit-tac" => emit_tac = true,
            _ if arg.starts_with('-') || source.is_some() => return None,
            _ => source = Some(arg),
        }
    }
    Some(Options {
        source: source?,
        out_dir: Path::new(out_dir?),
        emit_tac,
    })
}

/// Grava cada conteúdo em `<dir>/<nome do fonte>.<extensão>`.
fn write_files(options: &Options, files: &[(&str, String)]) -> io::Result<()> {
    let stem = Path::new(options.source).file_stem().unwrap_or_default();
    std::fs::create_dir_all(options.out_dir)?;
    for (extension, contents) in files {
        let mut name = stem.to_os_string();
        name.push(format!(".{extension}"));
        std::fs::write(options.out_dir.join(name), contents)?;
    }
    Ok(())
}
