//! `rove-read`: read a Rove file and print what the reader made of it.
//!
//!     rove-read program.rv            print the tree, as fully bracketed Rove
//!     rove-read --tokens program.rv   print the tokens, one per line

use std::path::Path;
use std::process::ExitCode;

use rove_reader::{lexer, read, show::show_program, RoveError};

const USAGE: &str = "usage: rove-read [--tokens] <file.rv>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (tokens_only, path) = match args.as_slice() {
        [flag, path] if flag == "--tokens" => (true, path),
        [path] if !path.starts_with('-') => (false, path),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };

    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(err) => {
            eprintln!("Couldn't open {path}: {err}");
            return ExitCode::from(2);
        }
    };
    let filename = Path::new(path).file_name().map_or(path.clone(), |f| f.to_string_lossy().into_owned());
    let fail = |err: RoveError| {
        eprintln!("{}", err.report(&filename, &source));
        ExitCode::FAILURE
    };

    if tokens_only {
        return match lexer::tokenize(&source) {
            Ok(tokens) => {
                for token in tokens {
                    println!("{:>4}:{:<4} {:?}", token.span.line, token.span.col, token.kind);
                }
                ExitCode::SUCCESS
            }
            Err(err) => fail(err),
        };
    }

    match read(&source) {
        Ok(program) => {
            print!("{}", show_program(&program));
            ExitCode::SUCCESS
        }
        Err(err) => fail(err),
    }
}
