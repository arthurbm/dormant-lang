//! A CLI do Dormant. Este arquivo só escolhe o subcomando; cada um deles vive
//! no seu próprio arquivo em `src/cli/`.

mod cli;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, args)) = args.split_first() else {
        return cli::usage_error();
    };
    match command.as_str() {
        "build" => cli::build::run(args),
        "check" => cli::check::run(args),
        "compat" => cli::compat::run(args),
        "parse" => cli::parse::run(args),
        "run" => cli::run::run(args),
        _ => cli::usage_error(),
    }
}
