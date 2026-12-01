//! The Rove reader: turns the text of a Rove program into a syntax tree.

pub mod error;
pub mod span;
pub mod tags;

pub use error::RoveError;
pub use span::Span;
