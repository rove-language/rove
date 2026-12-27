//! Text in quotes: escapes like `\n`, and `{slots}` that drop a value in.
//!
//! The lexer hands us the raw characters between the quotes. Each slot is
//! lexed and parsed again on its own, with the token positions shifted so
//! errors still point at the right column in the file.

use super::{ParseResult, Parser};
use crate::ast::{Expr, ExprKind, Setting, TextPart};
use crate::error::RoveError;
use crate::lexer::tokenize;
use crate::span::Span;
use crate::token::TokenKind;

/// Settings that change how a value looks in text rather than what a call
/// does. They are kept apart here; when the call takes one itself, like
/// `round` and `digits` in `"{round(x) <digits: 1>}"`, the settings
/// resolver gives it to the call instead.
const FORMAT_SETTINGS: [&str; 4] = ["digits", "width", "align", "commas"];

impl Parser {
    /// `raw` is the text between the quotes, and `span` covers the quotes too.
    pub(super) fn text(&mut self, raw: &str, span: Span) -> ParseResult<Expr> {
        let chars: Vec<char> = raw.chars().collect();
        let mut parts = Vec::new();
        let mut plain = String::new();
        let mut i = 0;

        while i < chars.len() {
            // +1 to step past the opening quote.
            let col = span.col + 1 + i;
            let here = |len| Span::new(span.line, col, len);

            match chars[i] {
                // `\u{2713}` is the character with that hex number: ✓
                '\\' if chars.get(i + 1) == Some(&'u') => {
                    let close = (i + 2..chars.len()).find(|&j| chars[j] == '}');
                    let hex: Option<String> = close
                        .filter(|_| chars.get(i + 2) == Some(&'{'))
                        .map(|c| chars[i + 3..c].iter().collect());
                    let found =
                        hex.as_deref().and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32);
                    let (Some(c), Some(close)) = (found, close) else {
                        return Err(RoveError::new(
                            "\\u needs a character's hex number in { }, like \\u{2713}.",
                            here(2),
                        ));
                    };
                    plain.push(c);
                    i = close + 1;
                }
                '\\' => {
                    let escaped = match chars.get(i + 1) {
                        Some('n') => '\n',
                        Some('t') => '\t',
                        Some('r') => '\r',
                        Some('"') => '"',
                        Some('\\') => '\\',
                        Some('{') => '{',
                        Some('}') => '}',
                        other => {
                            let shown: String = other.into_iter().collect();
                            return Err(RoveError::new(
                                format!("\"\\{shown}\" isn't a special character I know."),
                                here(2),
                            )
                            .with_fix(r#"use \n for a new line, \t for a tab, \" for a quote, \{ for a curly brace, \u{2713} for a character by its number."#));
                        }
                    };
                    plain.push(escaped);
                    i += 2;
                }
                '{' => {
                    let Some(close) = crate::lexer::slot_end(&chars, i + 1) else {
                        return Err(RoveError::new("this { doesn't have a closing }.", here(1))
                            .with_fix(r"to show a real curly brace in text, write \{"));
                    };
                    let inner: String = chars[i + 1..close].iter().collect();
                    if inner.trim().is_empty() {
                        return Err(RoveError::new("there's nothing inside these { }.", here(close - i + 1))
                            .with_fix("put a value inside, like {name}"));
                    }
                    if let Some(hash) = comment_in(&inner) {
                        let at = col + 1 + hash;
                        return Err(RoveError::new(
                            "# starts a comment, so it can't go inside { }.",
                            Span::new(span.line, at, 1),
                        )
                        .with_fix("to show a # in text, put it outside the { }."));
                    }
                    if !plain.is_empty() {
                        parts.push(TextPart::Plain(std::mem::take(&mut plain)));
                    }
                    parts.push(self.slot(&inner, span.line, col + 1)?);
                    i = close + 1;
                }
                '}' => {
                    return Err(RoveError::new("this } doesn't have an opening {.", here(1))
                        .with_fix(r"to show a real curly brace in text, write \}"));
                }
                c => {
                    plain.push(c);
                    i += 1;
                }
            }
        }

        if parts.is_empty() {
            return Ok(Expr { kind: ExprKind::Text(plain), span });
        }
        if !plain.is_empty() {
            parts.push(TextPart::Plain(plain));
        }
        Ok(Expr { kind: ExprKind::TextWithSlots(parts), span })
    }

    /// The code inside one `{ }`, which starts at `col` on `line`.
    fn slot(&mut self, inner: &str, line: usize, col: usize) -> ParseResult<TextPart> {
        let leading_spaces = inner.chars().take_while(|c| c.is_whitespace()).count();
        let offset = col - 1 + leading_spaces;
        let shift = |s: Span| Span::new(line, s.col + offset, s.len);

        let mut tokens = tokenize(inner.trim()).map_err(|mut err| {
            err.span = err.span.map(shift);
            err
        })?;
        for token in &mut tokens {
            token.span = shift(token.span);
        }

        let mut sub = Parser::new(tokens);
        sub.in_text_slot = true;
        let mut expr = sub.expression()?;
        if sub.at_settings_tag() {
            let tag_span = sub.peek().span;
            let settings = sub.settings_tag()?;
            expr = Expr { kind: ExprKind::Tagged { expr: Box::new(expr), settings }, span: tag_span };
        }
        if !matches!(sub.peek().kind, TokenKind::Newline | TokenKind::End) {
            return Err(
                sub.error_here(format!("I didn't expect {} inside the {{ }}.", sub.peek().describe()))
            );
        }

        // A tag on a plain value is all formatting. A tag on a call can mix
        // both: `{take(xs, 2) <from: end, width: 8>}` sends `from` to take
        // and uses `width` to lay out the result.
        let span = expr.span;
        let (expr, format) = match expr.kind {
            ExprKind::Tagged { expr: inner, settings } => {
                let (format, rest): (Vec<Setting>, Vec<Setting>) =
                    if matches!(inner.kind, ExprKind::Call { .. }) {
                        settings.into_iter().partition(|s| FORMAT_SETTINGS.contains(&s.name.text.as_str()))
                    } else {
                        (settings, Vec::new())
                    };
                let expr = if rest.is_empty() {
                    *inner
                } else {
                    Expr { kind: ExprKind::Tagged { expr: inner, settings: rest }, span }
                };
                (expr, format)
            }
            kind => (Expr { kind, span }, Vec::new()),
        };
        Ok(TextPart::Slot { expr, format })
    }
}

/// Where a # that would start a comment is, in the code inside { }
/// (counted in characters): one inside a quoted text, like {"#{n}"},
/// is only a character of that text.
fn comment_in(code: &str) -> Option<usize> {
    let mut in_text = false;
    let mut escaped = false;
    for (at, c) in code.chars().enumerate() {
        if escaped {
            escaped = false;
        } else if in_text && c == '\\' {
            escaped = true;
        } else if c == '"' {
            in_text = !in_text;
        } else if c == '#' && !in_text {
            return Some(at);
        }
    }
    None
}
