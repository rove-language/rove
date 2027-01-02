//! The lexer turns source text into a flat list of tokens.
//!
//! Most of it is the usual business of reading names, numbers and symbols.
//! The interesting part is indentation: like Python, Rove uses it to mark
//! blocks, so the lexer compares each line's indent with the one above and
//! emits `Indent` / `Dedent` tokens. The parser then never has to think
//! about spaces.

use crate::error::RoveError;
use crate::span::Span;
use crate::tags::{TAG_CLOSE, TAG_OPEN};
use crate::token::{Token, TokenKind, KEYWORDS};

const SYMBOLS: [&str; 31] = [
    "...", "|>", "=>", "->", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "+", "-", "*", "/", "%", "<",
    ">", "=", "(", ")", "[", "]", "{", "}", ",", ":", ".", "|", "?",
];

/// Every symbol the lexer knows, longest first, so that `...` wins over `.`
/// and `==` over `=`.
fn symbol_table() -> Vec<(&'static str, Vec<char>)> {
    let mut table = SYMBOLS.to_vec();
    for tag in [TAG_OPEN, TAG_CLOSE] {
        if !table.contains(&tag) {
            table.push(tag);
        }
    }
    // A stable sort, so symbols of the same length keep the order above.
    table.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
    table.into_iter().map(|s| (s, s.chars().collect())).collect()
}

fn closer_for(opener: &str) -> &'static str {
    match opener {
        "(" => ")",
        "[" => "]",
        _ => "}",
    }
}

pub fn tokenize(source: &str) -> Result<Vec<Token>, RoveError> {
    Lexer::new().run(source)
}

struct Lexer {
    tokens: Vec<Token>,
    symbols: Vec<(&'static str, Vec<char>)>,
    /// Widths of the blocks we're inside, like [0, 4, 8].
    indents: Vec<usize>,
    /// Brackets that are still open. While any are, line breaks and
    /// indentation are ignored, so a list can spread over several lines.
    open_brackets: Vec<(&'static str, Span)>,
}

impl Lexer {
    fn new() -> Lexer {
        Lexer { tokens: Vec::new(), symbols: symbol_table(), indents: vec![0], open_brackets: Vec::new() }
    }

    fn push(&mut self, kind: TokenKind, span: Span) {
        self.tokens.push(Token { kind, span });
    }

    fn run(mut self, source: &str) -> Result<Vec<Token>, RoveError> {
        let mut line_count = 0;
        let mut line: Vec<char> = Vec::new();
        for (index, text) in source.split('\n').enumerate() {
            line_count = index + 1;
            line.clear();
            line.extend(text.trim_end_matches('\r').chars());
            self.line(&line, line_count)?;
        }

        if let Some(&(bracket, span)) = self.open_brackets.last() {
            return Err(RoveError::new(format!("this \"{bracket}\" is never closed."), span)
                .with_fix(format!("add a \"{}\" where it should end.", closer_for(bracket))));
        }

        while self.indents.len() > 1 {
            self.indents.pop();
            self.push(TokenKind::Dedent, Span::new(line_count, 1, 1));
        }
        self.push(TokenKind::End, Span::new(line_count, 1, 1));
        Ok(self.tokens)
    }

    fn line(&mut self, line: &[char], line_no: usize) -> Result<(), RoveError> {
        let mut i = 0;

        if self.open_brackets.is_empty() {
            let indent = line.iter().take_while(|c| **c == ' ' || **c == '\t').count();
            let rest = &line[indent..];
            if rest.is_empty() || rest[0] == '#' {
                return Ok(()); // blank lines and comments don't affect blocks
            }
            if line[..indent].contains(&'\t') {
                return Err(RoveError::new("this line is indented with a tab.", Span::new(line_no, 1, 1))
                    .with_fix("indent with spaces instead (4 spaces is the usual choice)."));
            }
            self.indentation(indent, rest, line_no)?;
            i = indent;
        }

        while i < line.len() {
            let c = line[i];
            let col = i + 1;
            match c {
                ' ' | '\t' => i += 1,
                '#' => break,
                '0'..='9' => i = self.number(line, i, line_no)?,
                '"' => i = self.text(line, i, line_no)?,
                c if c.is_alphabetic() || c == '_' => {
                    let end = i + line[i..].iter().take_while(|c| c.is_alphanumeric() || **c == '_').count();
                    let word = &line[i..end];
                    let span = Span::new(line_no, col, end - i);
                    match KEYWORDS.iter().find(|k| k.len() == word.len() && k.chars().eq(word.iter().copied())) {
                        Some(keyword) => self.push(TokenKind::Keyword(keyword), span),
                        None => self.push(TokenKind::Name(word.iter().collect()), span),
                    }
                    i = end;
                }
                _ => i = self.symbol(line, i, line_no)?,
            }
        }

        // A line break ends the statement, unless a bracket is still open.
        let last_is_break = matches!(
            self.tokens.last().map(|t| &t.kind),
            None | Some(TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent)
        );
        if self.open_brackets.is_empty() && !last_is_break {
            self.push(TokenKind::Newline, Span::new(line_no, line.len() + 1, 1));
        }
        Ok(())
    }

    fn indentation(&mut self, width: usize, rest: &[char], line_no: usize) -> Result<(), RoveError> {
        // A line starting with |> carries on the line above, so a pipeline
        // can be written one step per line.
        if rest.starts_with(&['|', '>'])
            && matches!(self.tokens.last().map(|t| &t.kind), Some(TokenKind::Newline))
        {
            self.tokens.pop();
            return Ok(());
        }

        let current = *self.indents.last().unwrap();
        if width > current {
            self.indents.push(width);
            self.push(TokenKind::Indent, Span::new(line_no, 1, 1));
        }
        while width < *self.indents.last().unwrap() {
            self.indents.pop();
            self.push(TokenKind::Dedent, Span::new(line_no, 1, 1));
        }
        if width != *self.indents.last().unwrap() {
            return Err(RoveError::new(
                "this line's indentation doesn't line up with the lines above it.",
                Span::new(line_no, 1, width),
            )
            .with_fix("line it up exactly with the other lines in its block."));
        }
        Ok(())
    }

    fn number(&mut self, line: &[char], start: usize, line_no: usize) -> Result<usize, RoveError> {
        let digits = |from: usize| from + line[from..].iter().take_while(|c| c.is_ascii_digit()).count();
        let mut end = digits(start);

        // Only a dot followed by a digit makes a decimal, so 1...3 is still a range.
        let is_decimal = line.get(end) == Some(&'.') && line.get(end + 1).is_some_and(|c| c.is_ascii_digit());
        if is_decimal {
            end = digits(end + 1);
        }

        // 1e20 or 2.5e-3: always a decimal, as when Rove shows one.
        let exponent = matches!(line.get(end), Some('e' | 'E'))
            && match line.get(end + 1) {
                Some('+' | '-') => line.get(end + 2).is_some_and(|c| c.is_ascii_digit()),
                Some(c) => c.is_ascii_digit(),
                None => false,
            };
        if exponent {
            end = digits(end + 2);
        }

        let written: String = line[start..end].iter().collect();
        let span = Span::new(line_no, start + 1, end - start);
        // -9223372036854775808 is a whole number, but without the - it's one
        // too big: it's read as (-9223372036854775807 - 1).
        if written == "9223372036854775808" && self.minus_before() {
            let minus = self.tokens.pop().expect("there's a - before it");
            let at = |from: usize| Span::new(line_no, start + 1 + from, if from == 0 { end - start } else { 1 });
            self.push(TokenKind::Symbol("("), minus.span);
            self.push(TokenKind::Symbol("-"), minus.span);
            self.push(TokenKind::Whole(i64::MAX), at(0));
            self.push(TokenKind::Symbol("-"), at(1));
            self.push(TokenKind::Whole(1), at(2));
            self.push(TokenKind::Symbol(")"), at(end - start - 1));
            return Ok(end);
        }
        let kind = if is_decimal || exponent {
            let n: f64 = written.parse().expect("digits with one point always parse");
            if n.is_infinite() {
                return Err(RoveError::new("this number is too big.", span)
                    .with_fix("the biggest number is about 1.8e308."));
            }
            TokenKind::Decimal(n)
        } else {
            match written.parse() {
                Ok(n) => TokenKind::Whole(n),
                Err(_) => {
                    return Err(RoveError::new("this number is too big for a whole number.", span)
                        .with_fix(format!("the biggest whole number is {}.", i64::MAX)))
                }
            }
        };
        self.push(kind, span);
        Ok(end)
    }

    /// Whether the last token is a - that makes what comes next negative,
    /// and doesn't take it away from something.
    fn minus_before(&self) -> bool {
        let mut last = self.tokens.iter().rev().map(|t| &t.kind);
        last.next() == Some(&TokenKind::Symbol("-"))
            && !matches!(
                last.next(),
                Some(TokenKind::Whole(_) | TokenKind::Decimal(_) | TokenKind::Text(_) | TokenKind::Name(_) | TokenKind::Symbol(")" | "]"))
            )
    }

    fn text(&mut self, line: &[char], start: usize, line_no: usize) -> Result<usize, RoveError> {
        let i = text_end(line, start + 1).unwrap_or(line.len());
        if i >= line.len() {
            return Err(RoveError::new(
                "this text is missing its closing quote.",
                Span::new(line_no, start + 1, 1),
            )
            .with_fix("end the text with a \" on the same line."));
        }
        let raw: String = line[start + 1..i].iter().collect();
        self.push(TokenKind::Text(raw), Span::new(line_no, start + 1, i + 1 - start));
        Ok(i + 1)
    }

    fn symbol(&mut self, line: &[char], i: usize, line_no: usize) -> Result<usize, RoveError> {
        let col = i + 1;
        let found = self.symbols.iter().find(|(_, chars)| line[i..].starts_with(chars));
        let Some((sym, length)) = found.map(|(sym, chars)| (*sym, chars.len())) else {
            return Err(unknown_character(line[i], Span::new(line_no, col, 1)));
        };
        let span = Span::new(line_no, col, length);

        match sym {
            "(" | "[" | "{" => self.open_brackets.push((sym, span)),
            ")" | "]" | "}" => {
                let opener = match sym {
                    ")" => "(",
                    "]" => "[",
                    _ => "{",
                };
                match self.open_brackets.pop() {
                    None => {
                        return Err(RoveError::new(
                            format!("this \"{sym}\" doesn't have a matching \"{opener}\" before it."),
                            span,
                        ))
                    }
                    Some((open, _)) if open != opener => {
                        return Err(RoveError::new(
                            format!("this \"{sym}\" is trying to close a \"{open}\"."),
                            span,
                        )
                        .with_fix(format!("close the \"{open}\" with \"{}\" first.", closer_for(open))))
                    }
                    Some(_) => {}
                }
            }
            _ => {}
        }
        self.push(TokenKind::Symbol(sym), span);
        Ok(i + length)
    }
}

/// People coming from other languages tend to reach for the same few
/// characters, so for those we can say what Rove uses instead.
fn unknown_character(c: char, span: Span) -> RoveError {
    let err = RoveError::new(format!("I don't know what \"{c}\" means here."), span);
    match c {
        '&' => err.with_fix("to ask if both are true, use the word and: if a and b. Rove has no signs for single bits: n % 2 == 1 asks for the last one."),
        '!' => err.with_fix("Rove uses the word not, like: if not done:"),
        '\'' => err.with_fix("text goes in double quotes, like \"hello\"."),
        '{' | '}' => err.with_fix("curly braces only go inside text, like \"Hi {name}\"."),
        '^' => err.with_fix("to raise to a power, put use math at the top and write math.pow(2, 3)."),
        ';' => err.with_fix("there's no need for ; in Rove. Each statement goes on its own line."),
        _ => err,
    }
}

/// Where the text that starts at `from` (just after its opening quote)
/// ends: the place of its closing quote. The code in a `{ }` slot can hold
/// text of its own, like `"{ages["Mia"]}"`, so slots are skipped whole.
pub fn text_end(chars: &[char], from: usize) -> Option<usize> {
    let mut i = from;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2, // whatever is escaped, including a quote
            '"' => return Some(i),
            // A { with no closing } is left for the parser to explain.
            '{' => i = slot_end(chars, i + 1).map_or(i + 1, |end| end + 1),
            _ => i += 1,
        }
    }
    None
}

/// The place of the `}` that closes the slot whose code starts at `from`.
pub fn slot_end(chars: &[char], from: usize) -> Option<usize> {
    let mut depth = 0;
    let mut i = from;
    while i < chars.len() {
        match chars[i] {
            '"' => i = text_end(chars, i + 1)? + 1,
            '{' => {
                depth += 1;
                i += 1;
            }
            '}' if depth == 0 => return Some(i),
            '}' => {
                depth -= 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use TokenKind::*;

    fn kinds(source: &str) -> Vec<TokenKind> {
        tokenize(source).unwrap().into_iter().map(|t| t.kind).collect()
    }

    fn error(source: &str) -> RoveError {
        tokenize(source).unwrap_err()
    }

    #[test]
    fn simple_line() {
        assert_eq!(
            kinds("let x = 2.5"),
            vec![Keyword("let"), Name("x".into()), Symbol("="), Decimal(2.5), Newline, End]
        );
    }

    #[test]
    fn ranges_are_not_decimals() {
        assert_eq!(kinds("1...3"), vec![Whole(1), Symbol("..."), Whole(3), Newline, End]);
    }

    #[test]
    fn numbers_with_e_are_decimals() {
        assert_eq!(kinds("1e-4"), vec![Decimal(0.0001), Newline, End]);
        assert_eq!(kinds("2.5E+3"), vec![Decimal(2500.0), Newline, End]);
        assert_eq!(kinds("3 e"), vec![Whole(3), Name("e".into()), Newline, End]);
        assert_eq!(error("1e999").message, "this number is too big.");
    }

    #[test]
    fn blocks_become_indent_and_dedent() {
        let source = "if x:\n    y\n\n    # comment\nz";
        assert_eq!(
            kinds(source),
            vec![
                Keyword("if"),
                Name("x".into()),
                Symbol(":"),
                Newline,
                Indent,
                Name("y".into()),
                Newline,
                Dedent,
                Name("z".into()),
                Newline,
                End,
            ]
        );
    }

    #[test]
    fn open_brackets_join_lines() {
        assert_eq!(
            kinds("[1,\n    2]"),
            vec![Symbol("["), Whole(1), Symbol(","), Whole(2), Symbol("]"), Newline, End]
        );
    }

    #[test]
    fn pipeline_lines_continue_the_statement() {
        assert_eq!(
            kinds("x\n    |> f()"),
            vec![Name("x".into()), Symbol("|>"), Name("f".into()), Symbol("("), Symbol(")"), Newline, End]
        );
    }

    #[test]
    fn text_keeps_escapes_raw() {
        assert_eq!(kinds(r#""say \"hi\"""#), vec![Text(r#"say \"hi\""#.into()), Newline, End]);
    }

    #[test]
    fn columns_count_characters() {
        let tokens = tokenize("\"é\" + x").unwrap();
        assert_eq!(tokens[1].span, Span::new(1, 5, 1));
        assert_eq!(tokens[2].span, Span::new(1, 7, 1));
    }

    #[test]
    fn helpful_errors() {
        assert_eq!(error("print(\"hi)").message, "this text is missing its closing quote.");
        assert_eq!(error("f(1, 2").message, "this \"(\" is never closed.");
        assert_eq!(error("f(1]").message, "this \"]\" is trying to close a \"(\".");
        assert_eq!(error("if a:\n\tb").message, "this line is indented with a tab.");
        assert!(error("a && b").fix.unwrap().contains("and"));
        assert_eq!(error("99999999999999999999").message, "this number is too big for a whole number.");

        let misaligned = error("if a:\n    b\n  c");
        assert_eq!(misaligned.span, Some(Span::new(3, 1, 2)));
    }
}
