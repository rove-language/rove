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

    /// Run `read` with tag mode switched off. Inside ( ) and [ ], a `>` can
    /// only mean "greater than", even when the brackets sit inside a tag.
    fn outside_tag<T>(&mut self, read: impl FnOnce(&mut Self) -> ParseResult<T>) -> ParseResult<T> {
        let saved = std::mem::replace(&mut self.in_tag, 0);
        let result = read(self);
        self.in_tag = saved;
        result
    }

    // ---- Statements ----

    fn statement(&mut self) -> ParseResult<Stmt> {
        let start = self.peek().clone();
        match &start.kind {
            TokenKind::Indent => {
                let next = self.peek_ahead(1).span;
                return Err(RoveError::new(
                    "this line is indented more than the line above it, but nothing opened a block there.",
                    next,
                )
                .with_fix("remove the extra spaces, or end the line above with : to start a block."));
            }
            TokenKind::Keyword(word) => match *word {
                "let" | "var" => return self.let_statement(),
                "fn" if self.peek_ahead(1).is_name() => return self.function(),
                "if" => return self.if_statement(),
                "for" => return self.for_statement(),
                "while" => return self.while_statement(),
                "match" => return self.match_statement(),
                "type" => return self.type_statement(),
                "using" => return self.using_statement(),
                "use" if self.at_use_c() => {
                    self.advance();
                    let cpp = self.advance().kind == TokenKind::Name("cpp".into()); // c or cpp
                    let header = match &self.peek().kind {
                        TokenKind::Text(h) => {
                            let h = h.clone();
                            self.advance();
                            Some(h)
                        }
                        _ => None,
                    };
                    let settings =
                        if self.looks_like_tag_start() { self.settings_tag()? } else { Vec::new() };
                    self.end_of_statement()?;
                    return Ok(Stmt { kind: StmtKind::UseC { header, settings, cpp }, span: start.span });
                }
                "use" => {
                    self.advance();
                    let module = self.expect_name("after use, like: use math")?;
                    self.end_of_statement()?;
                    return Ok(Stmt { kind: StmtKind::Use { module }, span: start.span });
                }
                "return" => {
                    self.advance();
                    let value = if self.peek().ends_statement() { None } else { Some(self.expression()?) };
                    self.end_of_statement()?;
                    return Ok(Stmt { kind: StmtKind::Return { value }, span: start.span });
                }
                "break" | "continue" => {
                    self.advance();
                    self.end_of_statement()?;
                    let kind = if *word == "break" { StmtKind::Break } else { StmtKind::Continue };
                    return Ok(Stmt { kind, span: start.span });
                }
                "else" => {
                    return Err(
                        self.error_here("this else doesn't have an if above it at the same indentation.")
                    )
                }
                _ => {}
            },
            TokenKind::Name(word)
                if (word == "c" || word == "cpp") && self.peek_ahead(1).is_keyword("fn") =>
            {
                return self.c_function();
            }
            // `test` and `expect` are only special at the start of a line,
            // so they can still be used as names.
            TokenKind::Name(word)
                if word == "test" && matches!(self.peek_ahead(1).kind, TokenKind::Text(_)) =>
            {
                self.advance();
                let name_token = self.advance();
                let TokenKind::Text(name) = name_token.kind else { unreachable!() };
                if name.trim().is_empty() {
                    return Err(RoveError::new("a test needs a name.", name_token.span)
                        .with_fix("say what it checks, like test \"adding works\":"));
                }
                if name.contains('{') {
                    return Err(RoveError::new(
                        "a test's name is plain text, without {slots}.",
                        name_token.span,
                    )
                    .with_fix("rove test finds tests by their names, so each name is written out in full."));
                }
                let body = self.block("test")?;
                return Ok(Stmt { kind: StmtKind::Test { name, body }, span: start.span });
            }
            TokenKind::Name(word) if word == "expect" && self.starts_expect() => {
                self.advance();
                let condition = self.expression()?;
                self.end_of_statement()?;
                return Ok(Stmt { kind: StmtKind::Expect { condition }, span: start.span });
            }
            TokenKind::Name(word) => self.words_from_other_languages(word)?,
            _ => {}
        }

        // `<setup>:` names the code under it; `<setup>` on its own runs it.
        if self.is_sym("<") && self.peek_ahead(1).is_name() && self.peek_ahead(2).is_name() {
            return Err(RoveError::new(
                "a section's name is one word, like <load_settings>.",
                self.peek_ahead(2).span,
            )
            .with_fix("join the words with _, like <my_section>."));
        }
        if let Some(name) = self.section_name()? {
            if self.is_sym(":") {
                let body = self.block("section")?;
                return Ok(Stmt { kind: StmtKind::Section { name, body }, span: start.span });
            }
            self.end_of_statement()?;
            let call = section_call(name, Vec::new());
            return Ok(Stmt { span: call.span, kind: StmtKind::Expr(call) });
        }

        let expr = self.expression()?;

        let assign = match &self.peek().kind {
            TokenKind::Symbol(s) => AssignOp::from_symbol(s),
            _ => None,
        };
        if let Some(op) = assign {
            let op_token = self.advance();
            if !matches!(expr.kind, ExprKind::Name(_) | ExprKind::Index { .. } | ExprKind::Field { .. }) {
                return Err(RoveError::new(
                    "I can only store a value in a variable, a list item or a field.",
                    op_token.span,
                ));
            }
            let value = self.expression()?;
            self.end_of_statement()?;
            return Ok(Stmt { kind: StmtKind::Assign { target: expr, op, value }, span: op_token.span });
        }

        // `retrun x` reads as the name "retrun" followed by stray tokens.
        // If the name looks like a keyword, say so instead of "I didn't expect x".
        if let ExprKind::Name(word) = &expr.kind {
            if !self.peek().ends_statement() {
                if let Some(keyword) = did_you_mean(word, KEYWORDS) {
                    return Err(RoveError::new(
                        format!("I don't know what \"{word}\" means at the start of this line."),
                        expr.span,
                    )
                    .with_pointer(format!("did you mean \"{keyword}\"?")));
                }
            }
        }

        self.end_of_statement()?;
        Ok(Stmt { kind: StmtKind::Expr(expr), span: start.span })
    }

    /// Catch a few words people bring along from Python or JavaScript.
    fn words_from_other_languages(&self, word: &str) -> ParseResult<()> {
        let next = self.peek_ahead(1);
        let (message, example) = match word {
            "elif" if !next.is_symbol("=") => {
                ("Rove writes elif as two words: else if.", "else if age > 12:")
            }
            "def" | "function" | "func" if next.is_name() => {
                ("Rove makes functions with fn.", "fn area(width, height):")
            }
            "const" if next.is_name() => ("Rove uses let for a value that never changes.", "let total = 10"),
            "import" | "require" | "include" if next.is_name() => {
                ("Rove brings in a library with use.", "use math")
            }
            _ => return Ok(()),
        };
        Err(self.error_here(message).with_fix(format!("like this: {example}")))
    }

    fn end_of_statement(&mut self) -> ParseResult<()> {
        match self.peek().kind {
            TokenKind::Newline => {
                self.advance();
                Ok(())
            }
            TokenKind::Dedent | TokenKind::End => Ok(()),
            _ => Err(self
                .error_here(format!("I didn't expect {} here.", self.peek().describe()))
                .with_fix("each statement goes on its own line.")),
        }
    }

    /// The `:` and the indented lines under an `if`, `for`, `fn` and so on.
    fn block(&mut self, what: &str) -> ParseResult<Vec<Stmt>> {
        if self.is_sym("=") {
            return Err(self.error_here("a single = stores a value. To compare two values, use ==."));
        }
        self.expect_sym(":", &format!("at the end of the {what} line"))?;
        if !matches!(self.peek().kind, TokenKind::Newline) {
            return Err(self.error_here(format!(
                "the code inside this {what} should start on the next line, indented."
            )));
        }
        self.advance();
        if !matches!(self.peek().kind, TokenKind::Indent) {
            return Err(self
                .error_here(format!("I expected indented lines after this {what}."))
                .with_fix("indent the lines that belong to it by 4 spaces."));
        }
        self.advance();

        let mut body = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::End) {
            body.push(self.statement()?);
        }
        if matches!(self.peek().kind, TokenKind::Dedent) {
            self.advance();
        }
        Ok(body)
    }

    fn let_statement(&mut self) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let can_change = keyword.is_keyword("var");
        let word = if can_change { "var" } else { "let" };
        let name = self.expect_name(&format!("after {word}"))?;
        self.expect_sym("=", &format!("after the name, like: {word} {} = 5", name.text))?;
        let value = self.expression()?;
        self.end_of_statement()?;
        Ok(Stmt { kind: StmtKind::Let { name, value, can_change }, span: keyword.span })
    }

    fn if_statement(&mut self) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let condition = self.expression()?;
        let body = self.block("if")?;
        let else_body = if self.is_kw("else") {
            self.advance();
            if self.is_kw("if") {
                Some(vec![self.if_statement()?])
            } else {
                Some(self.block("else")?)
            }
        } else {
            None
        };
        Ok(Stmt { kind: StmtKind::If { condition, body, else_body }, span: keyword.span })
    }

    fn for_statement(&mut self) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let name = self.expect_name("after for")?;
        if !self.is_kw("in") {
            return Err(self.error_here(format!(
                "I expected \"in\" after the loop name, like: for {} in items:",
                name.text
            )));
        }
        self.advance();
        let items = self.expression()?;
        let body = self.block("for")?;
        Ok(Stmt { kind: StmtKind::For { name, items, body }, span: keyword.span })
    }

    fn while_statement(&mut self) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let condition = self.expression()?;
        let body = self.block("while")?;
        Ok(Stmt { kind: StmtKind::While { condition, body }, span: keyword.span })
    }

    /// `type Player:` then one field per line: `name`, `name: kind`,
    /// `name = default` or `name: kind = default`.
    fn type_statement(&mut self) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let name = self.expect_name("after type, like: type Player:")?;
        if !name.text.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Err(RoveError::new(
                format!("a type's name starts with a capital letter, like {}.", capitalized(&name.text)),
                name.span,
            ));
        }
        self.expect_sym(":", "at the end of the type line")?;
        if !matches!(self.peek().kind, TokenKind::Newline) {
            return Err(self.error_here("a type's fields go on the lines under it, indented."));
        }
        self.advance();
        if !matches!(self.peek().kind, TokenKind::Indent) {
            return Err(self
                .error_here("I expected fields under this type, like:  name: text")
                .with_fix("indent each field by 4 spaces."));
        }
        self.advance();
        let mut fields: Vec<FieldDecl> = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::End) {
            let field = self.expect_name("for a field, like:  name: text")?;
            if fields.iter().any(|f| f.name.text == field.text) {
                return Err(RoveError::new(
                    format!("the field \"{}\" is listed twice.", field.text),
                    field.span,
                ));
            }
            let kind = if self.take_sym(":").is_some() {
                Some(self.expect_name("for the kind of value, like: number")?)
            } else {
                None
            };
            let default = if self.take_sym("=").is_some() { Some(self.expression()?) } else { None };
            self.end_of_statement()?;
            fields.push(FieldDecl { name: field, kind, default });
        }
        if matches!(self.peek().kind, TokenKind::Dedent) {
            self.advance();
        }
        Ok(Stmt { kind: StmtKind::Type(TypeDecl { name, fields }), span: keyword.span })
    }

    /// `match value:` then one case per line: `pattern => what to do`, or
    /// `pattern =>` with the code indented under it.
    fn match_statement(&mut self) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let subject = self.expression()?;
        self.expect_sym(":", "at the end of the match line")?;
        if !matches!(self.peek().kind, TokenKind::Newline) {
            return Err(self.error_here("the cases of a match go on the lines under it, indented."));
        }
        self.advance();
        if !matches!(self.peek().kind, TokenKind::Indent) {
            return Err(self
                .error_here("I expected cases under this match, like:  \"sun\" => print(\"Go outside\")")
                .with_fix("indent each case by 4 spaces."));
        }
        self.advance();
        let mut arms = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::End) {
            arms.push(self.match_arm()?);
        }
        if matches!(self.peek().kind, TokenKind::Dedent) {
            self.advance();
        }
        Ok(Stmt { kind: StmtKind::Match { subject, arms }, span: keyword.span })
    }

    fn match_arm(&mut self) -> ParseResult<MatchArm> {
        let pattern = self.pattern()?;
        let guard = if self.is_kw("if") {
            self.advance();
            Some(self.expression()?)
        } else {
            None
        };
        if self.is_sym(":") {
            return Err(self
                .error_here("a case in a match uses =>, not :.")
                .with_fix("like this:  \"sun\" => print(\"Go outside\")"));
        }
        self.expect_sym("=>", "after the case, like:  \"sun\" => print(\"Go outside\")")?;
        let body = if matches!(self.peek().kind, TokenKind::Newline) {
            self.advance();
            if !matches!(self.peek().kind, TokenKind::Indent) {
                return Err(self
                    .error_here("I expected what to do for this case, after => or indented under it.")
                    .with_fix("like this:  \"sun\" => print(\"Go outside\")"));
            }
            self.advance();
            let mut body = Vec::new();
            while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::End) {
                body.push(self.statement()?);
            }
            if matches!(self.peek().kind, TokenKind::Dedent) {
                self.advance();
            }
            body
        } else {
            vec![self.statement()?]
        };
        Ok(MatchArm { pattern, guard, body })
    }

    /// A pattern, with `|` between choices.
    fn pattern(&mut self) -> ParseResult<Pattern> {
        let first = self.one_pattern()?;
        if !self.is_sym("|") {
            return Ok(first);
        }
        let span = first.span;
        let mut options = vec![first];
        while self.take_sym("|").is_some() {
            options.push(self.one_pattern()?);
        }
        if let Some(name) = options.iter().flat_map(Pattern::names).next() {
            return Err(RoveError::new(
                format!("a name like {} can't be one of several choices joined with |.", name.text),
                name.span,
            )
            .with_fix("give the name its own case, or use _ for \"anything\"."));
        }
        Ok(Pattern { kind: PatternKind::Either(options), span })
    }

    fn one_pattern(&mut self) -> ParseResult<Pattern> {
        let start = self.peek().clone();
        let span = start.span;
        match &start.kind {
            TokenKind::Name(n) if n == "_" => {
                self.advance();
                Ok(Pattern { kind: PatternKind::Anything, span })
            }
            TokenKind::Name(_)
                if self.peek_ahead(1).is_symbol("(")
                    || (self.peek_ahead(1).is_symbol(".") && self.peek_ahead(3).is_symbol("(")) =>
            {
                let first = self.expect_name("")?;
                let (module, type_name) = if self.take_sym(".").is_some() {
                    (Some(first), self.expect_name("")?)
                } else {
                    (None, first)
                };
                self.advance(); // (
                let mut fields: Vec<(Name, Pattern)> = Vec::new();
                // ok(...) and err(...) hold one value, which can be any
                // pattern: ok([a, b]), err(ok(x)), ok(1...5).
                let result = module.is_none() && matches!(type_name.text.as_str(), "ok" | "err");
                let field_like = self.peek().is_name()
                    && (self.peek_ahead(1).is_symbol(":")
                        || self.peek_ahead(1).is_symbol(",")
                        || self.peek_ahead(1).is_symbol(")"));
                if result && !field_like {
                    let inner = self.pattern()?;
                    self.expect_sym(")", "to close the ( )")?;
                    let value = Name { text: "value".into(), span: inner.span };
                    return Ok(Pattern {
                        kind: PatternKind::Record { module, type_name, fields: vec![(value, inner)] },
                        span,
                    });
                }
                while !self.is_sym(")") {
                    let field = self.expect_name("for a field, like: Player(name: n)")?;
                    let pattern = if self.take_sym(":").is_some() {
                        self.pattern()?
                    } else {
                        // `Player(name)` is short for `Player(name: name)`.
                        Pattern { kind: PatternKind::Bind(field.clone()), span: field.span }
                    };
                    if fields.iter().any(|(f, _)| f.text == field.text) {
                        return Err(RoveError::new(format!("{} is listed twice.", field.text), field.span));
                    }
                    fields.push((field, pattern));
                    if self.take_sym(",").is_none() {
                        break;
                    }
                }
                self.expect_sym(")", "to close the type's fields")?;
                Ok(Pattern { kind: PatternKind::Record { module, type_name, fields }, span })
            }
            TokenKind::Name(_) if !self.peek_ahead(1).is_symbol(".") => {
                let name = self.expect_name("")?;
                Ok(Pattern { kind: PatternKind::Bind(name), span })
            }
            TokenKind::Symbol("[") => {
                self.advance();
                let mut items = Vec::new();
                let mut rest = None;
                while !self.is_sym("]") {
                    if self.take_sym("...").is_some() {
                        rest = Some(if self.peek().is_name() { Some(self.expect_name("")?) } else { None });
                        if !self.is_sym("]") {
                            return Err(self
                                .error_here("... (the rest of the list) has to come last, just before ]."));
                        }
                        break;
                    }
                    items.push(self.pattern()?);
                    if self.take_sym(",").is_none() {
                        break;
                    }
                }
                self.expect_sym("]", "to close the list pattern")?;
                Ok(Pattern { kind: PatternKind::List { items, rest }, span })
            }
            _ => {
                let value = self.expression()?;
                let literal = |e: &Expr| {
                    matches!(
                        &e.kind,
                        ExprKind::Whole(_)
                            | ExprKind::Decimal(_)
                            | ExprKind::Text(_)
                            | ExprKind::Bool(_)
                            | ExprKind::Nothing
                    ) || matches!(&e.kind, ExprKind::Unary { op: UnaryOp::Negative, operand }
                        if matches!(operand.kind, ExprKind::Whole(_) | ExprKind::Decimal(_)))
                };
                match value.kind {
                    ExprKind::Range { start, end } if literal(&start) && literal(&end) => {
                        Ok(Pattern { kind: PatternKind::Range(*start, *end), span })
                    }
                    _ if literal(&value) => Ok(Pattern { kind: PatternKind::Value(value), span }),
                    _ => Err(RoveError::new(
                        "a case can be a value written out (like 3, \"sun\" or true), a range like 1...5, a list like [a, b], a name, or _.",
                        value.span,
                    )
                    .with_fix("to compare with something worked out, use a name and if:  n if n == limit => ...")),
                }
            }
        }
    }

    /// `using sort <method: quick>` for the rest of the file, or with a
    /// trailing `:` and a block for just those lines.
    fn using_statement(&mut self) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let example = format!("using sort {TAG_OPEN}method: quick{TAG_CLOSE}");
        let feature = self.expect_name(&format!("after using, like: {example}"))?;
        if self.peek().is_symbol(".") {
            let member = match &self.peek_ahead(1).kind {
                TokenKind::Name(n) => format!("{}.{n}", feature.text),
                _ => feature.text.clone(),
            };
            return Err(self
                .error_here(format!("using doesn't work on functions from a library, like {member}, yet."))
                .with_fix("put the settings tag on each call instead, like: robot_sim.follow(bot, route) <tuning: fast>"));
        }
        if !self.looks_like_tag_start() {
            return Err(self.error_here(format!(
                "I expected a settings tag after using {}, like: {example}",
                feature.text
            )));
        }
        let settings = self.settings_tag()?;
        if self.is_kw("in") {
            self.advance();
            let Some(section) = self.section_name()? else {
                return Err(self.error_here("after in, I expected a section's name, like <reports>."));
            };
            self.end_of_statement()?;
            return Ok(Stmt {
                kind: StmtKind::Using { feature, settings, body: None, section: Some(section) },
                span: keyword.span,
            });
        }
        let body = if self.is_sym(":") {
            Some(self.block("using")?)
        } else {
            self.end_of_statement()?;
            None
        };
        Ok(Stmt { kind: StmtKind::Using { feature, settings, body, section: None }, span: keyword.span })
    }

    /// `use c "header.h"`, `use c <link: m>` or both: C, not a Rove library.
    /// `use cpp "header.hpp"` is the same for C++.
    fn at_use_c(&self) -> bool {
        let after = self.peek_ahead(2);
        matches!(&self.peek_ahead(1).kind, TokenKind::Name(n) if n == "c" || n == "cpp")
            && (matches!(after.kind, TokenKind::Text(_)) || after.is_symbol(TAG_OPEN))
    }

    /// `c fn name(value: type, ...) -> type`, or `cpp fn` for C++.
    fn c_function(&mut self) -> ParseResult<Stmt> {
        let start = self.advance(); // c or cpp
        let cpp = start.kind == TokenKind::Name("cpp".into());
        self.advance(); // fn
        let name = if cpp { self.cpp_name()? } else { self.expect_name("after c fn")? };
        self.expect_sym("(", "after the C function's name")?;
        let mut params: Vec<(Name, Name)> = Vec::new();
        while !self.is_sym(")") {
            let param = self.expect_name("for a value the C function takes")?;
            if !self.is_sym(":") {
                return Err(self
                    .error_here(format!(
                        "a C function's values need their C types, like {}: int.",
                        param.text
                    ))
                    .with_fix(format!("the C types Rove knows: {}", C_TYPES[..10].join(", "))));
            }
            self.advance();
            let ty = self.c_type()?;
            if ty.text == "void" {
                return Err(RoveError::new(
                    "void only goes after ->, for a function that gives nothing back.",
                    ty.span,
                ));
            }
            params.push((param, ty));
            if self.take_sym(",").is_none() {
                break;
            }
        }
        self.expect_sym(")", "to close the C function's values")?;
        let returns = if self.take_sym("->").is_some() {
            let ty = self.c_type()?;
            (ty.text != "void").then_some(ty)
        } else {
            None
        };
        let rove_name = if matches!(&self.peek().kind, TokenKind::Name(n) if n == "as") {
            self.advance();
            Some(self.expect_name("after as, for the name to call it by in Rove")?)
        } else {
            None
        };
        self.end_of_statement()?;
        Ok(Stmt {
            kind: StmtKind::CFunction(CFunction { name, rove_name, params, returns, cpp }),
            span: start.span,
        })
    }

    /// A C++ name after `cpp fn`: `area`, `geo::area` (in a namespace),
    /// `Motor.spin` (a method), or `Motor.new` and `Motor.delete`.
    fn cpp_name(&mut self) -> ParseResult<Name> {
        let first = self.expect_name("after cpp fn")?;
        let mut text = first.text.clone();
        let mut method = false;
        loop {
            if !method && self.is_sym(":") && self.peek_ahead(1).is_symbol(":") {
                self.advance();
                self.advance();
                text.push_str("::");
                text.push_str(&self.expect_name("after ::, for the next part of the C++ name")?.text);
            } else if !method && self.is_sym(".") {
                self.advance();
                // `delete` and `new` are C++ words, and names in Rove.
                text.push('.');
                text.push_str(&self.expect_name("after the class name and ., for a method")?.text);
                method = true;
            } else {
                break;
            }
        }
        let len = text.chars().count();
        Ok(Name { text, span: Span::new(first.span.line, first.span.col, len) })
    }

    fn c_type(&mut self) -> ParseResult<Name> {
        let ty = self.expect_name("for a C type, like int")?;
        if !C_TYPES.contains(&ty.text.as_str()) {
            let mut err = RoveError::new(format!("Rove doesn't know the C type \"{}\".", ty.text), ty.span)
                .with_fix(format!("the C types Rove knows: {}", C_TYPES.join(", ")));
            if let Some(guess) = did_you_mean(&ty.text, C_TYPES) {
                err = err.with_pointer(format!("did you mean \"{guess}\"?"));
            }
            return Err(err);
        }
        Ok(ty)
    }

    /// After `expect`: does a value follow (so it's `expect x == 1`), or
    /// is `expect` an ordinary name here (like `expect = 3`)?
    fn starts_expect(&self) -> bool {
        let next = self.peek_ahead(1);
        match &next.kind {
            TokenKind::Newline | TokenKind::End | TokenKind::Dedent | TokenKind::Indent => false,
            TokenKind::Symbol(s) if *s == "-" || *s == "(" || *s == "{" => true,
            // `expect [1, 2] == xs` checks a list; `expect[0]` reads an item
            // of a list called expect. The space tells them apart.
            TokenKind::Symbol(s) if *s == "[" => {
                let word = self.peek().span;
                next.span.line != word.line || next.span.col > word.col + word.len
            }
            TokenKind::Symbol(_) => false,
            _ => true,
        }
    }

    /// `<name>`, a section's name, if that comes next. The name is kept
    /// with its brackets, like "<keep_passing>", which no ordinary name can be.
    fn section_name(&mut self) -> ParseResult<Option<Name>> {
        if !(self.is_sym("<") && self.peek_ahead(1).is_name() && self.peek_ahead(2).is_symbol(">")) {
            return Ok(None);
        }
        let open = self.advance();
        let inner = self.expect_name("")?;
        self.advance(); // >
        let text = format!("<{}>", inner.text);
        Ok(Some(Name { span: Span::new(open.span.line, open.span.col, text.chars().count()), text }))
    }

    /// `fn name(params) <settings>:` with a block, or `fn name(params) = expression`.
    fn function(&mut self) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let name = self.expect_name("after fn")?;
        let params = self.parameters()?;
        if self.is_sym("->") {
            return Err(self
                .error_here("Rove works out what a function gives back, so it doesn't need a return type.")
                .with_fix(format!("leave it out, like: fn {}(...):", name.text)));
        }
        let settings = if self.is_sym(TAG_OPEN) { self.setting_decls()? } else { Vec::new() };

        let (body, one_line) = if let Some(equals) = self.take_sym("=") {
            let value = self.expression()?;
            self.end_of_statement()?;
            (vec![Stmt { kind: StmtKind::Return { value: Some(value) }, span: equals.span }], true)
        } else {
            (self.block("fn")?, false)
        };

        let function = Function { name, params, settings, body, one_line };
        Ok(Stmt { kind: StmtKind::Function(function), span: keyword.span })
    }

    fn parameters(&mut self) -> ParseResult<Vec<Param>> {
        self.expect_sym("(", "after the function name")?;
        self.outside_tag(|p| {
            let mut params: Vec<Param> = Vec::new();
            while !p.is_sym(")") {
                let name = p.expect_name("for a parameter")?;
                if p.is_sym(":") {
                    return Err(p
                        .error_here("Rove works out what kind of value each parameter holds, so it doesn't need a type here.")
                        .with_fix("leave the type out, like: fn area(width, height):"));
                }
                if params.iter().any(|existing| existing.name.text == name.text) {
                    return Err(RoveError::new(
                        format!("the parameter \"{}\" is listed twice.", name.text),
                        name.span,
                    ));
                }
                let default = if p.take_sym("=").is_some() { Some(p.expression()?) } else { None };
                if default.is_none() {
                    if let Some(before) = params.iter().find(|existing| existing.default.is_some()) {
                        return Err(RoveError::new(
                            format!(
                                "\"{}\" needs a default too, because \"{}\" before it has one.",
                                name.text, before.name.text
                            ),
                            name.span,
                        )
                        .with_fix("put the parameters without defaults first, like fn f(a, b = 1)"));
                    }
                }
                params.push(Param { name, default });
                if p.take_sym(",").is_none() {
                    break;
                }
            }
            p.expect_sym(")", "to close the list of parameters")?;
            Ok(params)
        })
    }

    /// The settings a function offers, like `<style: friendly | formal = friendly>`,
    /// `<port: number = 8000>` or `<host: text = "localhost">`.
    fn setting_decls(&mut self) -> ParseResult<Vec<SettingDecl>> {
        self.advance(); // the opening bracket
        let mut declared: Vec<SettingDecl> = Vec::new();
        loop {
            let name =
                self.expect_name(&format!("for a setting name, like {TAG_OPEN}style: ...{TAG_CLOSE}"))?;
            if declared.iter().any(|d| d.name.text == name.text) {
                return Err(RoveError::new(
                    format!("the setting \"{}\" is listed twice.", name.text),
                    name.span,
                ));
            }
            self.expect_sym(":", &format!("after the setting name {}", name.text))?;
            // `number` or `text` on its own is a kind of value; followed by
            // `|` it's the first of some choice words.
            let kind_word = self.peek().is_name_of("number") || self.peek().is_name_of("text");
            let kind = if kind_word && !self.peek_ahead(1).is_symbol("|") {
                self.value_setting(&name)?
            } else {
                self.choice_setting()?
            };
            declared.push(SettingDecl { name, kind });
            if self.take_sym(",").is_none() {
                break;
            }
        }
        self.expect_sym(TAG_CLOSE, "to close the settings tag")?;
        Ok(declared)
    }

    /// `number = 8000` or `text = "localhost"`, after a setting's name.
    fn value_setting(&mut self, name: &Name) -> ParseResult<DeclaredKind> {
        let number = self.peek().is_name_of("number");
        self.advance();
        if self.take_sym("=").is_none() {
            let example = if number { "30" } else { "\"hello\"" };
            let kind = if number { "number" } else { "text" };
            return Err(self
                .error_here(format!("the setting {} needs a default, so it always has a value.", name.text))
                .with_fix(format!("like {TAG_OPEN}{}: {kind} = {example}{TAG_CLOSE}", name.text)));
        }
        let default = self.unary()?;
        let is_number = |e: &Expr| matches!(e.kind, ExprKind::Whole(_) | ExprKind::Decimal(_));
        match default.kind {
            ExprKind::Text(text) if !number => Ok(DeclaredKind::Text { default: text }),
            _ if !number => Err(RoveError::new(
                format!("the default for {} needs to be text in quotes.", name.text),
                default.span,
            )
            .with_fix(format!("like {TAG_OPEN}{}: text = \"hello\"{TAG_CLOSE}", name.text))),
            ExprKind::Unary { op: UnaryOp::Negative, ref operand } if is_number(operand) => {
                Ok(DeclaredKind::Number { default })
            }
            _ if is_number(&default) => Ok(DeclaredKind::Number { default }),
            _ => Err(RoveError::new(
                format!("the default for {} needs to be a number written out, like 30.", name.text),
                default.span,
            )),
        }
    }

    /// `friendly | formal = friendly`, after a setting's name.
    fn choice_setting(&mut self) -> ParseResult<DeclaredKind> {
        let mut choices = vec![self.choice_word()?];
        while self.take_sym("|").is_some() {
            let choice = self.choice_word()?;
            if choices.iter().any(|c| c.text == choice.text) {
                return Err(RoveError::new(
                    format!("the choice \"{}\" is listed twice.", choice.text),
                    choice.span,
                ));
            }
            choices.push(choice);
        }
        let default = if self.take_sym("=").is_some() {
            let default = self.choice_word()?;
            if !choices.iter().any(|c| c.text == default.text) {
                let names: Vec<&str> = choices.iter().map(|c| c.text.as_str()).collect();
                let mut err = RoveError::new(
                    format!(
                        "the default \"{}\" isn't one of the choices ({}).",
                        default.text,
                        names.join(", ")
                    ),
                    default.span,
                );
                if let Some(guess) = did_you_mean(&default.text, names) {
                    err = err.with_pointer(format!("did you mean \"{guess}\"?"));
                }
                return Err(err);
            }
            default
        } else {
            choices[0].clone()
        };
        Ok(DeclaredKind::Choice { choices, default })
    }

    fn choice_word(&mut self) -> ParseResult<Name> {
        if self.peek().is_name() {
            return self.expect_name("");
        }
        Err(self.error_here(format!(
            "I expected a choice word here, like friendly, but found {}.",
            self.peek().describe()
        )))
    }

    // ---- Expressions ----

    fn expression(&mut self) -> ParseResult<Expr> {
        self.deeper(|p| p.compared_pipelines())
    }

    /// Read something nested one level deeper, unless that's too deep.
    fn deeper(&mut self, read: impl FnOnce(&mut Parser) -> ParseResult<Expr>) -> ParseResult<Expr> {
        if self.depth >= MAX_DEPTH {
            return Err(self
                .error_here(format!("this is nested too deeply (more than {MAX_DEPTH} levels)."))
                .with_fix("give the inner parts names with let, one per line"));
        }
        self.depth += 1;
        let result = read(self);
        self.depth -= 1;
        result
    }

    /// Count one more part of a chain like `1 + 2 + 3`.
    fn chain_part(&self, parts: &mut usize) -> ParseResult<()> {
        *parts += 1;
        if *parts > MAX_CHAIN {
            return Err(self
                .error_here(format!("this has more than {MAX_CHAIN} parts in one chain."))
                .with_fix("add it up in steps, or keep the values in a list and use sum()"));
        }
        Ok(())
    }

    /// `xs |> sort() == [1, 2]` compares the pipeline's result, the way it
    /// reads. Without a pipeline the comparison was already read further down.
    fn compared_pipelines(&mut self) -> ParseResult<Expr> {
        let mut left = self.pipeline()?;
        while self.in_tag == 0 && !self.at_settings_tag() {
            let Some(op) = self.binary_op(&["==", "!=", "<=", ">=", "<", ">"]) else { break };
            let op_token = self.advance();
            let right = self.pipeline()?;
            left = binary(op, op_token.span, left, right);
        }
        Ok(left)
    }

    /// `a |> f(b)` means `f(a, b)`.
    fn pipeline(&mut self) -> ParseResult<Expr> {
        let mut left = self.or_expr()?;
        while self.is_sym("|>") {
            let arrow = self.advance();
            if let Some(name) = self.section_name()? {
                // `data |> <keep_passing>`: the section gets the data as `it`.
                left = section_call(name, vec![left]);
                continue;
            }
            let mut right = self.postfix()?;
            if put_first_argument(&mut right, left).is_err() {
                return Err(RoveError::new(
                    "after |> I expected a function call, like sort() or take(3).",
                    arrow.span,
                ));
            }
            left = right;
        }
        Ok(left)
    }

    fn or_expr(&mut self) -> ParseResult<Expr> {
        let mut left = self.and_expr()?;
        let mut parts = 1;
        while self.is_kw("or") {
            self.chain_part(&mut parts)?;
            let op = self.advance();
            let right = self.and_expr()?;
            left = binary(BinaryOp::Or, op.span, left, right);
        }
        Ok(left)
    }

    fn and_expr(&mut self) -> ParseResult<Expr> {
        let mut left = self.not_expr()?;
        let mut parts = 1;
        while self.is_kw("and") {
            self.chain_part(&mut parts)?;
            let op = self.advance();
            let right = self.not_expr()?;
            left = binary(BinaryOp::And, op.span, left, right);
        }
        Ok(left)
    }

    fn not_expr(&mut self) -> ParseResult<Expr> {
        if self.is_kw("not") {
            let op = self.advance();
            let operand = self.deeper(|p| p.not_expr())?;
            return Ok(Expr {
                kind: ExprKind::Unary { op: UnaryOp::Not, operand: Box::new(operand) },
                span: op.span,
            });
        }
        self.comparison()
    }

    fn comparison(&mut self) -> ParseResult<Expr> {
        let mut left = self.range()?;
        while let Some(op) = self.binary_op(&["==", "!=", "<=", ">=", "<", ">"]) {
            // Inside a tag, the closing bracket ends the tag.
            if self.in_tag > 0 && (self.is_sym(TAG_CLOSE) || self.is_sym(TAG_OPEN)) {
                break;
            }
            // `x <digits: 1>` is a tag, not "x is less than ...".
            if self.at_settings_tag() {
                break;
            }
            let op_token = self.advance();
            let right = self.range()?;
            left = binary(op, op_token.span, left, right);
        }
        Ok(left)
    }

    fn range(&mut self) -> ParseResult<Expr> {
        let start = self.additive()?;
        if let Some(dots) = self.take_sym("...") {
            let end = self.additive()?;
            return Ok(Expr {
                kind: ExprKind::Range { start: Box::new(start), end: Box::new(end) },
                span: dots.span,
            });
        }
        Ok(start)
    }

    fn additive(&mut self) -> ParseResult<Expr> {
        let mut left = self.term()?;
        let mut parts = 1;
        while let Some(op) = self.binary_op(&["+", "-"]) {
            self.chain_part(&mut parts)?;
            let op_token = self.advance();
            let right = self.term()?;
            left = binary(op, op_token.span, left, right);
        }
        Ok(left)
    }

    fn term(&mut self) -> ParseResult<Expr> {
        let mut left = self.unary()?;
        let mut parts = 1;
        while let Some(op) = self.binary_op(&["*", "/", "%"]) {
            self.chain_part(&mut parts)?;
            let op_token = self.advance();
            let right = self.unary()?;
            left = binary(op, op_token.span, left, right);
        }
        Ok(left)
    }

    /// If the next token is one of `symbols`, the operator it stands for.
    fn binary_op(&self, symbols: &[&str]) -> Option<BinaryOp> {
        symbols.iter().find(|s| self.is_sym(s)).and_then(|s| BinaryOp::from_symbol(s))
    }

    fn unary(&mut self) -> ParseResult<Expr> {
        if let Some(minus) = self.take_sym("-") {
            let operand = self.deeper(|p| p.unary())?;
            return Ok(Expr {
                kind: ExprKind::Unary { op: UnaryOp::Negative, operand: Box::new(operand) },
                span: minus.span,
            });
        }
        self.postfix()
    }

    /// Whatever follows a value: calls, indexing, `.name` and settings tags.
    fn postfix(&mut self) -> ParseResult<Expr> {
        let mut node = self.primary()?;
        loop {
            let span = node.span;
            let is_call = matches!(node.kind, ExprKind::Call { .. });
            // After a call, `<name: value` can only be a tag, so a missing
            // `>` gets a message about the tag.
            if (is_call && self.looks_like_tag_start()) || (!self.in_text_slot && self.at_settings_tag()) {
                let tag_span = self.peek().span;
                let settings = self.settings_tag()?;
                node = Expr { kind: ExprKind::Tagged { expr: Box::new(node), settings }, span: tag_span };
            } else if self.is_sym("(") {
                let args = self.call_args()?;
                node = Expr { kind: ExprKind::Call { func: Box::new(node), args }, span };
            } else if let Some(bracket) = self.take_sym("[") {
                let index = self.outside_tag(|p| p.expression())?;
                if self.is_sym(":") {
                    return Err(self
                        .error_here("Rove takes part of a list or text with .slice(from, to), not with [ : ].")
                        .with_fix("like: name.slice(1, 3) gives the items at positions 1 and 2."));
                }
                self.expect_sym("]", "to close the [")?;
                node = Expr {
                    kind: ExprKind::Index { target: Box::new(node), index: Box::new(index) },
                    span: bracket.span,
                };
            } else if self.take_sym(".").is_some() {
                if self.is_sym(".") {
                    return Err(self
                        .error_here("Rove makes a range with three dots, and it includes both ends.")
                        .with_fix("like: for i in 0...2 counts 0, 1 and 2."));
                }
                let name = self.expect_name("after the dot")?;
                let span = name.span;
                node = Expr { kind: ExprKind::Field { target: Box::new(node), name }, span };
            } else if let Some(mark) = self.take_sym("?") {
                node = Expr { kind: ExprKind::Try(Box::new(node)), span: mark.span };
            } else {
                return Ok(node);
            }
        }
    }

    /// The values in a call's brackets. Each can be given a name, like
    /// `Player(name: "Zed")`.
    fn call_args(&mut self) -> ParseResult<Vec<Expr>> {
        self.advance(); // (
        self.outside_tag(|p| {
            let mut items: Vec<Expr> = Vec::new();
            while !p.is_sym(")") {
                if p.peek().is_name() && p.peek_ahead(1).is_symbol(":") {
                    let name = p.expect_name("")?;
                    p.advance(); // :
                    if items
                        .iter()
                        .any(|e| matches!(&e.kind, ExprKind::Named { name: n, .. } if n.text == name.text))
                    {
                        return Err(RoveError::new(format!("{} is given twice.", name.text), name.span));
                    }
                    let value = p.expression()?;
                    let span = name.span;
                    items.push(Expr { kind: ExprKind::Named { name, value: Box::new(value) }, span });
                } else {
                    let value = p.expression()?;
                    if items.iter().any(|e| matches!(e.kind, ExprKind::Named { .. })) {
                        return Err(RoveError::new(
                            "a value without a name can't come after one with a name.",
                            value.span,
                        )
                        .with_fix("put the values without names first, or give this one its name too."));
                    }
                    items.push(value);
                }
                if p.take_sym(",").is_none() {
                    break;
                }
            }
            p.expect_sym(")", "to close the call")?;
            Ok(items)
        })
    }

    /// Items between brackets, separated by commas. A trailing comma is fine.
    fn comma_list(&mut self, close: &str, where_text: &str) -> ParseResult<Vec<Expr>> {
        self.advance(); // the opening bracket
        self.outside_tag(|p| {
            let mut items = Vec::new();
            while !p.is_sym(close) {
                items.push(p.expression()?);
                if p.take_sym(",").is_none() {
                    break;
                }
            }
            p.expect_sym(close, where_text)?;
            Ok(items)
        })
    }

    /// `{key: value, ...}`, a dictionary.
    fn dict(&mut self, span: Span) -> ParseResult<Expr> {
        self.advance(); // {
        self.outside_tag(|p| {
            let mut entries = Vec::new();
            while !p.is_sym("}") {
                let key = p.expression()?;
                if !p.is_sym(":") {
                    return Err(p
                        .error_here("in a dictionary, each key needs a : and then its value.")
                        .with_fix("like this: {\"Mia\": 91, \"Zed\": 78}"));
                }
                p.advance();
                let value = p.expression()?;
                entries.push((key, value));
                if p.take_sym(",").is_none() {
                    break;
                }
            }
            p.expect_sym("}", "to close the dictionary")?;
            Ok(Expr { kind: ExprKind::Dict(entries), span })
        })
    }

    /// Is the next thing a settings tag like `<order: high_first>`?
    ///
    /// `<` also means "less than", so we look a few tokens ahead: a tag is
    /// the opening bracket, a name, a colon, then the start of a value. In
    /// `if a < b:` the colon is followed by the end of the line instead.
    /// A tag also has to close on the same line.
    fn at_settings_tag(&self) -> bool {
        self.looks_like_tag_start() && self.tag_closes_on_this_line()
    }

    /// The start of a tag: the opening bracket, `name:`, and a value.
    fn looks_like_tag_start(&self) -> bool {
        if !self.is_sym(TAG_OPEN) || !self.peek_ahead(1).is_name() || !self.peek_ahead(2).is_symbol(":") {
            return false;
        }
        match &self.peek_ahead(3).kind {
            TokenKind::Name(_) | TokenKind::Whole(_) | TokenKind::Decimal(_) | TokenKind::Text(_) => true,
            TokenKind::Keyword(word) => matches!(*word, "true" | "false" | "nothing" | "fn" | "not"),
            TokenKind::Symbol(symbol) => matches!(*symbol, "-" | "(" | "["),
            _ => false,
        }
    }

    /// A tag always closes on the line it opens on. In `if x < y: print(x)`
    /// nothing closes the `<`, so it must mean "less than".
    fn tag_closes_on_this_line(&self) -> bool {
        let mut depth = 0usize;
        for token in &self.tokens[self.pos + 1..] {
            if matches!(
                token.kind,
                TokenKind::Newline | TokenKind::End | TokenKind::Indent | TokenKind::Dedent
            ) {
                return false;
            }
            if token.is_symbol("(") || token.is_symbol("[") {
                depth += 1;
            } else if token.is_symbol(")") || token.is_symbol("]") {
                depth = depth.saturating_sub(1);
            } else if depth == 0 && token.is_symbol(TAG_CLOSE) {
                return true;
            }
        }
        false
    }

    /// `<name: value, name: value>`
    fn settings_tag(&mut self) -> ParseResult<Vec<Setting>> {
        self.advance(); // the opening bracket
        self.in_tag += 1;
        let mut settings: Vec<Setting> = Vec::new();
        loop {
            let name = self.expect_name("for a setting name")?;
            if settings.iter().any(|s| s.name.text == name.text) {
                return Err(RoveError::new(
                    format!("the setting \"{}\" is given twice in this tag.", name.text),
                    name.span,
                )
                .with_fix("keep just one of them."));
            }
            self.expect_sym(":", &format!("after the setting name {}", name.text))?;

            // A lone word like `high_first` is a choice, not a variable.
            let token = self.peek().clone();
            let word = match &token.kind {
                TokenKind::Name(word) => Some(word.clone()),
                TokenKind::Keyword("nothing") => Some("nothing".to_string()),
                _ => None,
            };
            let next = self.peek_ahead(1);
            let value = match word {
                Some(word) if next.is_symbol(",") || next.is_symbol(TAG_CLOSE) => {
                    self.advance();
                    Expr { kind: ExprKind::Word(word), span: token.span }
                }
                _ => self.or_expr()?,
            };

            settings.push(Setting { name, value });
            if self.take_sym(",").is_none() {
                break;
            }
        }
        self.in_tag -= 1;
        self.expect_sym(TAG_CLOSE, "to close the settings tag")?;
        Ok(settings)
    }

    fn primary(&mut self) -> ParseResult<Expr> {
        let token = self.peek().clone();
        let span = token.span;
        if self.is_sym("<") && self.peek_ahead(1).is_name() && self.peek_ahead(2).is_symbol(">") {
            return Err(self
                .error_here("a section isn't a value, so it can't go here.")
                .with_fix("run it on its own line, like <setup>, or hand it data: items |> <step>"));
        }
        let kind = match &token.kind {
            TokenKind::Whole(n) => ExprKind::Whole(*n),
            TokenKind::Decimal(n) => ExprKind::Decimal(*n),
            TokenKind::Text(raw) => {
                self.advance();
                return self.text(raw, span);
            }
            TokenKind::Keyword("true") => ExprKind::Bool(true),
            TokenKind::Keyword("false") => ExprKind::Bool(false),
            TokenKind::Keyword("nothing") => ExprKind::Nothing,
            TokenKind::Keyword("fn") => {
                self.advance();
                let params = self.parameters()?;
                self.expect_sym("=", "after the parameters, like fn(x) = x * 2")?;
                let body = self.expression()?;
                return Ok(Expr { kind: ExprKind::Lambda { params, body: Box::new(body) }, span });
            }
            TokenKind::Name(name) => ExprKind::Name(name.clone()),
            TokenKind::Symbol("(") => {
                self.advance();
                let inner = self.outside_tag(|p| p.expression())?;
                self.expect_sym(")", "to close the (")?;
                return Ok(inner);
            }
            TokenKind::Symbol("[") => {
                let items = self.comma_list("]", "to close the list")?;
                return Ok(Expr { kind: ExprKind::List(items), span });
            }
            TokenKind::Symbol("{") => return self.dict(span),
            _ => {
                // `count++` reads as `count +` and a stray `+`; `count--` reads
                // as `count - -` and nothing after it.
                let at = |i: usize| self.pos.checked_sub(i).map(|i| &self.tokens[i]);
                let pairs = [(at(1), Some(&token), self.peek_ahead(1)), (at(2), at(1), &token)];
                for (first, second, after) in pairs {
                    if let (Some(first), Some(second)) = (first, second) {
                        for sign in ["+", "-"] {
                            if first.is_symbol(sign)
                                && second.is_symbol(sign)
                                && first.span.line == second.span.line
                                && first.span.col + 1 == second.span.col
                                && after.ends_statement()
                            {
                                let word = if sign == "+" { "add 1 to" } else { "take 1 from" };
                                return Err(RoveError::new(
                                    format!("Rove doesn't have {sign}{sign}. To {word} a variable, use {sign}= 1."),
                                    Span::new(first.span.line, first.span.col, 2),
                                )
                                .with_fix(format!("like: count {sign}= 1")));
                            }
                        }
                    }
                }
                return Err(
                    self.error_here(format!("I expected a value here, but found {}.", token.describe()))
                )
            }
        };
        self.advance();
        Ok(Expr { kind, span })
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
