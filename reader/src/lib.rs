//! The Rove reader: turns the text of a Rove program into a syntax tree.

pub mod error;
pub mod lexer;
pub mod span;
pub mod tags;
pub mod token;

pub use error::RoveError;
pub use span::Span;
