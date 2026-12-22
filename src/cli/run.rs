//! `dormant run <arquivo.ts> --fn <nome> --args '<json>' --log <arquivo.jsonl>`:
//! executa um Workflow no interpretador, com retomada por Replay.
//!
//! O JavaScript compilado aceita as mesmas opções, com `--checkpoint` no lugar
//! de `--log`. Mudar uma regra ou uma mensagem daqui exige mudá-la lá.

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use dormant::interpreter::{Crash, RunError, RunOptions, run_workflow};
use dormant::typed::Signature;
use dormant::value::{Value, decode};

pub fn run(args: &[String]) -> ExitCode {
    let options = match Options::parse(args) {
        Ok(options) => options,
        Err(message) => return refuse(&message),
    };
    let path = options.path;
    let program = match super::load_program(path) {
        Ok(program) => program,
        Err(code) => return code,
    };
    let program = match dormant::check_program(&program) {
        Ok(program) => program,
        Err(errors) => {
            for error in &errors {
                eprintln!("{path}: {error}");
            }
            return ExitCode::from(super::PROGRAM_ERROR);
        }
    };
    let Some(workflow) = program.workflow(options.function) else {
        return refuse(&format!(
            "não há um Workflow `{}` em {path}",
            options.function
        ));
    };
    let values = match decode_args(options.args, &workflow.signature) {
        Ok(values) => values,
        Err(message) => return refuse(&message),
    };

    let mut stdout = io::stdout();
    let result = run_workflow(
        &program,
        workflow,
        values,
        Path::new(options.log),
        options.run,
        &mut stdout,
    )
    .and_then(|result| {
        let json = serde_json::to_string(&result).expect("um valor sempre vira JSON");
        writeln!(stdout, "{json}").map_err(RunError::Output)
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err @ RunError::OpenLog(_)) => refuse(&format!("{}: {err}", options.log)),
        Err(err @ RunError::SimulatedCrash(_)) => {
            eprintln!("{path}: {err}");
            ExitCode::from(super::SIMULATED_CRASH)
        }
        Err(err) => {
            eprintln!("{path}: {err}");
            ExitCode::from(super::PROGRAM_ERROR)
        }
    }
}

/// Imprime o motivo e o uso, e devolve o código de uso errado.
fn refuse(message: &str) -> ExitCode {
    eprintln!("{message}");
    super::usage_error()
}

/// As opções da linha de comando, já validadas no que não depende do programa.
struct Options<'a> {
    path: &'a str,
    function: &'a str,
    args: &'a str,
    log: &'a str,
    run: RunOptions,
}

impl<'a> Options<'a> {
    /// Aceita as opções em qualquer ordem, antes ou depois do arquivo. O `Err`
    /// é a mensagem para quem digitou o comando.
    fn parse(args: &'a [String]) -> Result<Options<'a>, String> {
        if args.iter().any(|arg| arg == "--islands") {
            return Err(
                "`dormant run` não aceita `--islands`: o interpretador não executa \
                 Steps escritos em TypeScript livre"
                    .to_string(),
            );
        }

        let mut path = None;
        let mut function = None;
        let mut json = None;
        let mut log = None;
        let mut time_scale = None;
        let mut crash_after = None;
        let mut crash_before = None;
        let mut args = args.iter().map(String::as_str);
        while let Some(arg) = args.next() {
            let slot = match arg {
                "--fn" => &mut function,
                "--args" => &mut json,
                "--log" => &mut log,
                "--time-scale" => &mut time_scale,
                "--crash-after" => &mut crash_after,
                "--crash-before" => &mut crash_before,
                _ if arg.starts_with("--") => {
                    return Err(format!("opção desconhecida: `{arg}`"));
                }
                _ if path.is_some() => return Err(format!("argumento inesperado: `{arg}`")),
                _ => {
                    path = Some(arg);
                    continue;
                }
            };
            // Uma opção no lugar do valor é um valor esquecido.
            let value = args
                .next()
                .filter(|value| !value.starts_with("--"))
                .ok_or_else(|| format!("falta o valor de `{arg}`"))?;
            if slot.replace(value).is_some() {
                return Err(format!("`{arg}` repetida"));
            }
        }

        let crash = match (crash_after, crash_before) {
            (Some(_), Some(_)) => {
                return Err(
                    "`--crash-after` e `--crash-before` não podem ser usadas juntas".to_string(),
                );
            }
            (Some(n), None) => Some(Crash::After(positive("--crash-after", n)?)),
            (None, Some(n)) => Some(Crash::Before(positive("--crash-before", n)?)),
            (None, None) => None,
        };
        Ok(Options {
            path: path.ok_or("falta o arquivo do programa")?,
            function: function.ok_or("falta `--fn`")?,
            args: json.unwrap_or("[]"),
            log: log.ok_or("falta `--log`")?,
            run: RunOptions {
                time_scale: time_scale.map_or(Ok(1.0), scale)?,
                crash,
            },
        })
    }
}

/// Lê um inteiro maior ou igual a 1, escrito só com dígitos.
fn positive(option: &str, text: &str) -> Result<u64, String> {
    text.parse()
        .ok()
        .filter(|n| *n >= 1 && text.bytes().all(|byte| byte.is_ascii_digit()))
        .ok_or_else(|| {
            format!("`{option}` precisa ser um inteiro maior ou igual a 1, veio `{text}`")
        })
}

fn scale(text: &str) -> Result<f64, String> {
    text.parse()
        .ok()
        .filter(|scale: &f64| scale.is_finite() && *scale > 0.0)
        .ok_or_else(|| format!("`--time-scale` precisa ser um número maior que 0, veio `{text}`"))
}

/// Lê `--args`: um array JSON com um valor por parâmetro, na ordem.
fn decode_args(text: &str, function: &Signature) -> Result<Vec<Value>, String> {
    let json: Vec<serde_json::Value> =
        serde_json::from_str(text).map_err(|err| format!("`--args` não é um array JSON: {err}"))?;
    let params = &function.params;
    if json.len() != params.len() {
        return Err(format!(
            "`{}` espera {} argumento(s), e `--args` tem {}",
            function.name,
            params.len(),
            json.len()
        ));
    }
    json.iter()
        .zip(params)
        .enumerate()
        .map(|(index, (json, param))| {
            decode(json, &param.ty)
                .map_err(|err| format!("argumento {} (`{}`): {err}", index + 1, param.name))
        })
        .collect()
}
