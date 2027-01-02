//! `rove-read`: read a Rove file and print what the reader made of it.
//!
//!     rove-read program.rv            print the tree, as fully bracketed Rove
//!     rove-read --tokens program.rv   print the tokens, one per line
//!     rove-read --lowered program.rv  print the tree after named sections
//!                                     are turned into functions (lower.rs)

use std::path::Path;
use std::process::ExitCode;

use rove_reader::token::TokenKind;
use rove_reader::{lexer, read, show::show_program, RoveError};

const USAGE: &str = "usage: rove-read [--tokens | --lowered] <file.rv>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (tokens_only, lowered, path) = match args.as_slice() {
        [flag, path] if flag == "--tokens" => (true, false, path),
        [flag, path] if flag == "--lowered" => (false, true, path),
        [path] if !path.starts_with('-') => (false, false, path),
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
                    println!("{:>4}:{:<4} {}", token.span.line, token.span.col, shown(&token.kind));
                }
                ExitCode::SUCCESS
            }
            Err(err) => fail(err),
        };
    }

    let program = read(&source).and_then(|mut program| {
        if lowered {
            rove_reader::lower::lower(&mut program)?;
        }
        Ok(program)
    });
    match program {
        Ok(program) => {
            print!("{}", show_program(&program));
            ExitCode::SUCCESS
        }
        Err(err) => fail(err),
    }
}

/// A token with its text as it's written, and only what can't be seen as
/// \u{...}: Rust's own way does that to accents that stand alone too.
fn shown(kind: &TokenKind) -> String {
    let quoted = |t: &str| {
        let mut out = String::new();
        for c in t.chars() {
            match c {
                '"' | '\\' | '\t' | '\r' | '\n' => out.extend(c.escape_default()),
                _ if c < ' ' || c == '\u{7f}' => out.extend(c.escape_unicode()),
                _ => out.push(c),
            }
        }
        out
    };
    match kind {
        TokenKind::Text(t) => format!("Text(\"{}\")", quoted(t)),
        TokenKind::Name(t) => format!("Name(\"{}\")", quoted(t)),
        _ => format!("{kind:?}"),
    }
}
