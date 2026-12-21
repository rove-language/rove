use crate::span::Span;

/// Words that mean something to Rove and can't be used as names.
pub const KEYWORDS: [&str; 21] = [
    "let", "var", "fn", "return", "if", "else", "for", "in", "while", "and", "or", "not", "true", "false",
    "nothing", "break", "continue", "using", "use", "match", "type",
];

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    /// A whole number, like `42`.
    Whole(i64),
    /// A number with a point, like `2.5`.
    Decimal(f64),
    /// Text in quotes, stored exactly as written between the quotes. Escapes
    /// and `{slots}` are handled later by the parser.
    Text(String),
    Name(String),
    Keyword(&'static str),
    Symbol(&'static str),
    /// The end of a statement.
    Newline,
    /// The start of an indented block.
    Indent,
    /// The end of an indented block.
    Dedent,
    /// The end of the file.
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

impl Token {
    pub fn is_symbol(&self, symbol: &str) -> bool {
        matches!(self.kind, TokenKind::Symbol(s) if s == symbol)
    }

    pub fn is_keyword(&self, word: &str) -> bool {
        matches!(self.kind, TokenKind::Keyword(k) if k == word)
    }

    pub fn is_name(&self) -> bool {
        matches!(self.kind, TokenKind::Name(_))
    }

    pub fn is_name_of(&self, name: &str) -> bool {
        matches!(&self.kind, TokenKind::Name(n) if n == name)
    }

    /// True for anything that ends a line of code.
    pub fn ends_statement(&self) -> bool {
        matches!(self.kind, TokenKind::Newline | TokenKind::Dedent | TokenKind::End)
    }

    /// How we talk about this token in an error message.
    pub fn describe(&self) -> String {
        match &self.kind {
            TokenKind::Newline => "the end of the line".into(),
            TokenKind::End => "the end of the file".into(),
            TokenKind::Indent | TokenKind::Dedent => "a change in indentation".into(),
            TokenKind::Text(_) => "some text".into(),
            TokenKind::Whole(n) => format!("\"{n}\""),
            TokenKind::Decimal(n) => format!("\"{n}\""),
            TokenKind::Name(word) => format!("\"{word}\""),
            TokenKind::Keyword(word) | TokenKind::Symbol(word) => format!("\"{word}\""),
        }
    }
}
