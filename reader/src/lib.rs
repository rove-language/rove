//! The Rove reader: turns the text of a Rove program into a syntax tree.
//!
//! Reading happens in two passes:
//!
//! 1. The [`lexer`] chops the text into tokens: names, numbers, text,
//!    symbols, and the line breaks and indentation that shape blocks.
//! 2. The [`parser`] arranges those tokens into a tree ([`ast`]) that the
//!    rest of Rove (checker, settings, translator) can walk.
//!
//! Nothing here runs a program. If the reader is happy, the program is
//! well-formed; whether it makes sense is the checker's job.

pub mod ast;
pub mod error;
pub mod lexer;
pub mod lower;
pub mod parser;
mod promises;
pub mod show;
pub mod span;
pub mod tags;
pub mod token;

pub use ast::Program;
pub use error::RoveError;
pub use span::Span;

/// Read a whole Rove program.
pub fn read(source: &str) -> Result<Program, RoveError> {
    let tokens = lexer::tokenize(source)?;
    parser::parse(tokens)
}
