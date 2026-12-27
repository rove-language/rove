//! The parser: tokens in, syntax tree out.
//!
//! It's a plain recursive-descent parser. Each statement has its own
//! method, and expressions go through one method per level of precedence,
//! from loosest to tightest:
//!
//! ```text
//! pipeline    a |> f()
//! or          a or b
//! and         a and b
//! not         not a
//! comparison  a == b, a < b, ...
//! range       a...b
//! additive    a + b, a - b
//! term        a * b, a / b, a % b
//! unary       -a
//! postfix     f(x), a[i], a.name, value <tag: ...>
//! primary     numbers, text, names, lists, (grouping), fn(x) = ...
//! ```
//!
//! Each level reads the next tighter one for its operands, which is how
//! `1 + 2 * 3` ends up multiplying first.

mod expressions;
mod statements;
mod text;

use crate::ast::*;
use crate::error::{did_you_mean, RoveError};
use crate::span::Span;
use crate::tags::{TAG_CLOSE, TAG_OPEN};
use crate::token::{Token, TokenKind, KEYWORDS};

pub type ParseResult<T> = Result<T, RoveError>;

pub fn parse(tokens: Vec<Token>) -> ParseResult<Program> {
    let mut parser = Parser::new(tokens);
    let mut statements = Vec::new();
    while !matches!(parser.peek().kind, TokenKind::End) {
        statements.push(parser.statement()?);
    }
    Ok(Program { statements })
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    /// How many settings tags we're inside. While above zero, the closing
    /// tag bracket ends the tag instead of meaning "greater than".
    in_tag: usize,
    /// True while reading a `{slot}` in text. A tag at the end of a slot
    /// formats the whole value, so only calls get to keep their own tag.
    in_text_slot: bool,
    /// How many expressions we're inside, like `((1))`. Capped, so a
    /// runaway program gets an error instead of crashing the compiler.
    depth: usize,
}

/// The most expressions one can sit inside, like Python's limit.
const MAX_DEPTH: usize = 200;
/// The most parts one chain like `1 + 2 + 3` can have. Each part nests
/// one level deeper in the C we make, and C compilers slow right down.
const MAX_CHAIN: usize = 1000;

impl Parser {
    fn new(tokens: Vec<Token>) -> Parser {
        assert!(matches!(tokens.last().map(|t| &t.kind), Some(TokenKind::End)), "tokens must end with End");
        Parser { tokens, pos: 0, in_tag: 0, in_text_slot: false, depth: 0 }
    }

    // ---- Looking at tokens ----

    fn peek(&self) -> &Token {
        self.peek_ahead(0)
    }

    fn peek_ahead(&self, n: usize) -> &Token {
        &self.tokens[(self.pos + n).min(self.tokens.len() - 1)]
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        token
    }

    fn is_sym(&self, symbol: &str) -> bool {
        self.peek().is_symbol(symbol)
    }

    fn is_kw(&self, word: &str) -> bool {
        self.peek().is_keyword(word)
    }

    fn take_sym(&mut self, symbol: &str) -> Option<Token> {
        self.is_sym(symbol).then(|| self.advance())
    }

    fn error_here(&self, message: impl Into<String>) -> RoveError {
        RoveError::new(message, self.peek().span)
    }

    fn expect_sym(&mut self, symbol: &str, where_text: &str) -> ParseResult<Token> {
        match self.take_sym(symbol) {
            Some(token) => Ok(token),
            None => Err(self.error_here(format!(
                "I expected \"{symbol}\" {where_text}, but found {}.",
                self.peek().describe()
            ))),
        }
    }

    fn expect_name(&mut self, where_text: &str) -> ParseResult<Name> {
        let token = self.peek();
        match &token.kind {
            TokenKind::Name(text) => {
                let name = Name { text: text.clone(), span: token.span };
                self.advance();
                Ok(name)
            }
            TokenKind::Keyword(word) => Err(self
                .error_here(format!("\"{word}\" is a special word in Rove, so it can't be used as a name."))
                .with_fix("pick a different name.")),
            _ => {
                Err(self
                    .error_here(format!("I expected a name {where_text}, but found {}.", token.describe())))
            }
        }
    }

    /// The name in `row.name`. Nothing but a name can follow a dot, so a
    /// special word is fine here: `row.type`.
    fn name_after_dot(&mut self) -> ParseResult<Name> {
        if let TokenKind::Keyword(word) = self.peek().kind {
            let name = Name { text: word.to_string(), span: self.peek().span };
            self.advance();
            return Ok(name);
        }
        self.expect_name("after the dot")
    }

    /// Run `read` with tag mode switched off. Inside ( ) and [ ], a `>` can
    /// only mean "greater than", even when the brackets sit inside a tag.
    fn outside_tag<T>(&mut self, read: impl FnOnce(&mut Self) -> ParseResult<T>) -> ParseResult<T> {
        let saved = std::mem::replace(&mut self.in_tag, 0);
        let result = read(self);
        self.in_tag = saved;
        result
    }
}

fn binary(op: BinaryOp, span: Span, left: Expr, right: Expr) -> Expr {
    Expr { kind: ExprKind::Binary { op, left: Box::new(left), right: Box::new(right) }, span }
}

/// For pipelines: make `value` the first argument of the call in `target`.
/// Hands `value` back if `target` isn't a call.
fn put_first_argument(target: &mut Expr, value: Expr) -> Result<(), Expr> {
    match &mut target.kind {
        ExprKind::Call { args, .. } => {
            args.insert(0, value);
            Ok(())
        }
        ExprKind::Tagged { expr, .. } => put_first_argument(expr, value),
        _ => Err(value),
    }
}

#[cfg(test)]
mod tests;

fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Running a section: a call to it, with the data for `it` if there is some.
fn section_call(name: Name, args: Vec<Expr>) -> Expr {
    let span = name.span;
    let func = Expr { kind: ExprKind::Name(name.text), span };
    Expr { kind: ExprKind::Call { func: Box::new(func), args }, span }
}
