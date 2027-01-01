//! Reading statements: let, var, if, for, while, fn, type, match, use,
//! test and the rest, and the indented blocks under them.

use super::*;

impl Parser {
    /// The next statement, added to `body` with any function it made.
    pub(super) fn statement_into(&mut self, body: &mut Vec<Stmt>) -> ParseResult<()> {
        let stmt = self.statement()?;
        body.push(stmt);
        body.extend(self.stand_in.take());
        Ok(())
    }

    pub(super) fn statement(&mut self) -> ParseResult<Stmt> {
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
            TokenKind::Name(word) if word == "dict" && self.peek_ahead(1).is_name() && self.peek_ahead(2).is_symbol(":") => {
                return self.type_statement(true);
            }
            TokenKind::Keyword(word) => match *word {
                "let" | "var" => return self.let_statement(),
                "fn" if self.peek_ahead(1).is_name() => return self.function(false),
                "if" => return self.if_statement(),
                "for" => return self.for_statement(),
                "while" => return self.while_statement(),
                "match" => return self.match_statement(),
                "type" => return self.type_statement(false),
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
            // Like `c`, `server` is only special right before fn.
            TokenKind::Name(word) if word == "server" && self.peek_ahead(1).is_keyword("fn") => {
                self.advance();
                let mut stmt = self.function(true)?;
                stmt.span = start.span;
                return Ok(stmt);
            }
            // `test`, `expect`, `needs` and `promises` are only special at the start of a line,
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
                let params = if self.is_kw("for") { self.any_values()? } else { Vec::new() };
                let body = self.block("test")?;
                return Ok(Stmt { kind: StmtKind::Test { name, params, body }, span: start.span });
            }
            TokenKind::Name(word)
                if (word == "needs" || word == "promises") && self.starts_expect() =>
            {
                let needs = word == "needs";
                self.advance();
                let condition = self.expression()?;
                self.end_of_statement()?;
                let kind = StmtKind::Promise { needs, function: String::new(), condition };
                return Ok(Stmt { kind, span: start.span });
            }
            TokenKind::Name(word) if word == "expect" && self.starts_expect() => {
                self.advance();
                let condition = self.expression()?;
                self.end_of_statement()?;
                return Ok(Stmt { kind: StmtKind::Expect { condition }, span: start.span });
            }
            // The same goes for `pretend`, right before a name.
            TokenKind::Name(word) if word == "pretend" && self.peek_ahead(1).is_name() => {
                return self.pretend_statement();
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
    pub(super) fn words_from_other_languages(&self, word: &str) -> ParseResult<()> {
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

    pub(super) fn end_of_statement(&mut self) -> ParseResult<()> {
        match self.peek().kind {
            TokenKind::Newline => {
                self.advance();
                Ok(())
            }
            TokenKind::Dedent | TokenKind::End => Ok(()),
            _ => {
                let mut err = self.error_here(format!("I didn't expect {} here.", self.peek().describe()));
                let together = self.is_sym(",");
                err.fix.get_or_insert_with(|| {
                    if together {
                        "for several values together, make a list: [a, b]".into()
                    } else {
                        "each statement goes on its own line.".into()
                    }
                });
                Err(err)
            }
        }
    }

    /// The `:` and the indented lines under an `if`, `for`, `fn` and so on.
    pub(super) fn block(&mut self, what: &str) -> ParseResult<Vec<Stmt>> {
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
            self.statement_into(&mut body)?;
        }
        if matches!(self.peek().kind, TokenKind::Dedent) {
            self.advance();
        }
        Ok(body)
    }

    /// `for any a, b: number` after a test's name.
    fn any_values(&mut self) -> ParseResult<Vec<Param>> {
        const LIKE: &str = "like: test \"order doesn't matter\" for any a, b:";
        self.advance();
        if !matches!(&self.peek().kind, TokenKind::Name(word) if word == "any") {
            return Err(self.error_here("I expected any after for.").with_fix(LIKE));
        }
        self.advance();
        let mut params: Vec<Param> = Vec::new();
        loop {
            let name = self.expect_name("for a value")?;
            if params.iter().any(|existing| existing.name.text == name.text) {
                return Err(RoveError::new(format!("the value \"{}\" is listed twice.", name.text), name.span));
            }
            // The last `:` starts the test itself.
            let has_kind = self.is_sym(":") && !matches!(self.peek_ahead(1).kind, TokenKind::Newline);
            let (kind, maybe) = if has_kind {
                self.advance();
                self.kind_said()?
            } else {
                (None, false)
            };
            params.push(Param { name, kind, maybe, default: None });
            if self.take_sym(",").is_none() {
                break;
            }
        }
        if let Some(fifth) = params.get(4) {
            return Err(RoveError::new("a test takes at most 4 values.", fifth.name.span)
                .with_fix("rove test can't make up more than that at once. Write two tests, or leave some out."));
        }
        Ok(params)
    }

    pub(super) fn let_statement(&mut self) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let can_change = keyword.is_keyword("var");
        let word = if can_change { "var" } else { "let" };
        let name = self.expect_name(&format!("after {word}"))?;
        let (kind, maybe) = if self.take_sym(":").is_some() { self.kind_said()? } else { (None, false) };
        self.expect_sym("=", &format!("after the name, like: {word} {} = 5", name.text))?;
        let value = self.default_for(&kind)?;
        self.end_of_statement()?;
        Ok(Stmt { kind: StmtKind::Let { name, value, can_change, kind, maybe }, span: keyword.span })
    }

    pub(super) fn if_statement(&mut self) -> ParseResult<Stmt> {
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

    pub(super) fn for_statement(&mut self) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let name = self.expect_name("after for")?;
        if !self.is_kw("in") {
            let message = format!("I expected \"in\" after the loop name, like: for {} in items:", name.text);
            let mut err = self.error_here(message);
            if self.is_sym(",") {
                err = err.with_fix(
                    "a loop has one name. For a dictionary, write for key in ages: and then ages[key].\n\
                     For positions in a list, write for i in 0...items.length - 1:",
                );
            }
            return Err(err);
        }
        self.advance();
        let items = self.expression()?;
        let body = self.block("for")?;
        Ok(Stmt { kind: StmtKind::For { name, items, body }, span: keyword.span })
    }

    pub(super) fn while_statement(&mut self) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let condition = self.expression()?;
        let body = self.block("while")?;
        Ok(Stmt { kind: StmtKind::While { condition, body }, span: keyword.span })
    }

    /// `type Player:` then one field per line: `name`, `name: kind`,
    /// `name = default` or `name: kind = default`. `dict Message:` is written
    /// the same way, with a key on each line.
    pub(super) fn type_statement(&mut self, dict: bool) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let word = if dict { "dict" } else { "type" };
        let name = self.expect_name("after type, like: type Player:")?;
        if !name.text.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Err(RoveError::new(
                format!("a {word}'s name starts with a capital letter, like {}.", capitalized(&name.text)),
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
                .error_here(if dict {
                    "I expected keys under this line, like:  name: text"
                } else {
                    "I expected fields under this type, like:  name: text"
                })
                .with_fix(if dict { "indent each key by 4 spaces." } else { "indent each field by 4 spaces." }));
        }
        self.advance();
        let mut fields: Vec<FieldDecl> = Vec::new();
        let mut operators: Vec<OperatorDecl> = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::End) {
            if let Some(operator) = if dict { None } else { self.type_operator()? } {
                if operators.iter().any(|o| o.op == operator.op) {
                    return Err(RoveError::new(
                        format!("the operator {} is listed twice.", operator.op.symbol()),
                        operator.span,
                    ));
                }
                operators.push(operator);
                continue;
            }
            if !dict && self.is_kw("fn") {
                return Err(self
                    .error_here("a type only lists its fields, so a function can't go inside it.")
                    .with_fix("write it below the type, and give it the record: fn speak(dog):"));
            }
            let field = if dict { self.key_name()? } else { self.expect_name("for a field, like:  name: text")? };
            if fields.iter().any(|f| f.name.text == field.text) {
                return Err(RoveError::new(
                    format!("the {} \"{}\" is listed twice.", if dict { "key" } else { "field" }, field.text),
                    field.span,
                ));
            }
            let (kind, maybe) = if self.take_sym(":").is_some() { self.kind_said()? } else { (None, false) };
            if dict && self.is_sym("=") {
                return Err(self
                    .error_here(format!("every {} has its own {}, so there's no default for it here.", name.text, field.text))
                    .with_fix(format!("if it can hold nothing, say so:  {}: text or nothing", field.text)));
            }
            let default = if self.take_sym("=").is_some() { Some(self.default_for(&kind)?) } else { None };
            self.end_of_statement()?;
            fields.push(FieldDecl { name: field, kind, maybe, default });
        }
        if matches!(self.peek().kind, TokenKind::Dedent) {
            self.advance();
        }
        Ok(Stmt { kind: StmtKind::Type(TypeDecl { name, dict, fields, operators }), span: keyword.span })
    }

    /// A key of a `dict`. It can be a special word, like `type`, and one that
    /// isn't a plain name is written in quotes: `"content-type": text`.
    fn key_name(&mut self) -> ParseResult<Name> {
        match &self.peek().kind {
            TokenKind::Keyword(_) => self.name_after_dot(),
            TokenKind::Text(raw) if !raw.is_empty() && !raw.contains(['{', '\\', '"']) => {
                let name = Name { text: raw.clone(), span: self.peek().span };
                self.advance();
                Ok(name)
            }
            _ => self.expect_name("for a key, like:  name: text"),
        }
    }

    /// `+ = plus` among a type's fields: which function `+` calls.
    fn type_operator(&mut self) -> ParseResult<Option<OperatorDecl>> {
        for symbol in ["+", "-", "*", "/", "%"] {
            if self.is_sym(&format!("{symbol}=")) {
                return Err(self
                    .error_here(format!("a type's {symbol} needs a space before the =."))
                    .with_fix(format!("like this: {symbol} = my_function")));
            }
            if self.is_sym(symbol) {
                let span = self.advance().span;
                self.expect_sym("=", &format!("after {symbol}, like: {symbol} = my_function"))?;
                let function = self.expect_name(&format!("for the function that {symbol} calls"))?;
                self.end_of_statement()?;
                let op = BinaryOp::from_symbol(symbol).expect("an operator");
                return Ok(Some(OperatorDecl { op, span, function }));
            }
        }
        Ok(None)
    }

    /// `match value:` then one case per line: `pattern => what to do`, or
    /// `pattern =>` with the code indented under it.
    pub(super) fn match_statement(&mut self) -> ParseResult<Stmt> {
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

    pub(super) fn match_arm(&mut self) -> ParseResult<MatchArm> {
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
                self.statement_into(&mut body)?;
            }
            if matches!(self.peek().kind, TokenKind::Dedent) {
                self.advance();
            }
            body
        } else {
            let mut body = Vec::new();
            self.statement_into(&mut body)?;
            body
        };
        Ok(MatchArm { pattern, guard, body })
    }

    /// A pattern, with `|` between choices.
    pub(super) fn pattern(&mut self) -> ParseResult<Pattern> {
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

    pub(super) fn one_pattern(&mut self) -> ParseResult<Pattern> {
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
                // An `if` after the value is the case's own question.
                let value = if self.is_kw("if") { self.expression()? } else { self.deeper(|p| p.or_else())? };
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
    pub(super) fn using_statement(&mut self) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let example = format!("using sort {TAG_OPEN}method: quick{TAG_CLOSE}");
        let mut feature = self.expect_name(&format!("after using, like: {example}"))?;
        // `using math.round <digits: 2>`: a function from a library. The
        // name keeps the dot; the checker finds the library and function.
        if self.is_sym(".") {
            self.advance();
            let member = self.expect_name(&format!(
                "after the dot, for a function in {}, like: using time.date {TAG_OPEN}zone: \"UTC\"{TAG_CLOSE}",
                feature.text
            ))?;
            feature.text = format!("{}.{}", feature.text, member.text);
            feature.span.len = member.span.col + member.span.len - feature.span.col;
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
    pub(super) fn at_use_c(&self) -> bool {
        let after = self.peek_ahead(2);
        matches!(&self.peek_ahead(1).kind, TokenKind::Name(n) if n == "c" || n == "cpp")
            && (matches!(after.kind, TokenKind::Text(_)) || after.is_symbol(TAG_OPEN))
    }

    /// `c fn name(value: type, ...) -> type`, or `cpp fn` for C++.
    pub(super) fn c_function(&mut self) -> ParseResult<Stmt> {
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
        let free = if self.is_sym("<") { Some(self.free_tag()?) } else { None };
        let rove_name = if matches!(&self.peek().kind, TokenKind::Name(n) if n == "as") {
            self.advance();
            Some(self.expect_name("after as, for the name to call it by in Rove")?)
        } else {
            None
        };
        self.end_of_statement()?;
        Ok(Stmt {
            kind: StmtKind::CFunction(CFunction { name, rove_name, params, returns, cpp, free }),
            span: start.span,
        })
    }

    /// `<free: tally_free>` after a C function's `-> pointer`.
    fn free_tag(&mut self) -> ParseResult<Name> {
        let settings = self.settings_tag()?;
        for s in &settings {
            if s.name.text != "free" {
                return Err(RoveError::new(
                    format!("a c fn line doesn't have a setting called \"{}\".", s.name.text),
                    s.name.span,
                )
                .with_fix("the setting a c fn line has is: free"));
            }
        }
        match &settings[0].value.kind {
            ExprKind::Word(word) => Ok(Name { text: word.clone(), span: settings[0].value.span }),
            _ => Err(RoveError::new(
                "free needs the name of the c fn that takes the pointer back, like <free: tally_free>.",
                settings[0].value.span,
            )),
        }
    }

    /// A C++ name after `cpp fn`: `area`, `geo::area` (in a namespace),
    /// `Motor.spin` (a method), or `Motor.new` and `Motor.delete`.
    pub(super) fn cpp_name(&mut self) -> ParseResult<Name> {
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

    pub(super) fn c_type(&mut self) -> ParseResult<Name> {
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
    pub(super) fn starts_expect(&self) -> bool {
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
    pub(super) fn section_name(&mut self) -> ParseResult<Option<Name>> {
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
    /// `server`: the word server is in front of it.
    pub(super) fn function(&mut self, server: bool) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let name = self.expect_name("after fn")?;
        let params = self.parameters(true)?;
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

        let function = Function { name, params, settings, body, one_line, server };
        Ok(Stmt { kind: StmtKind::Function(function), span: keyword.span })
    }

    /// `pretend files.read(path):`, or `pretend time.now() = 0`: written like
    /// a function, and kept as one.
    fn pretend_statement(&mut self) -> ParseResult<Stmt> {
        let keyword = self.advance();
        let mut target = self.expect_name("after pretend")?;
        if self.take_sym(".").is_some() {
            let member = self.expect_name(&format!("after the dot, for a function in {}", target.text))?;
            target.text = format!("{}.{}", target.text, member.text);
            target.span.len = member.span.col + member.span.len - target.span.col;
        }
        let params = self.parameters(true)?;
        if self.is_sym(TAG_OPEN) {
            return Err(self
                .error_here("a pretend function has no settings.")
                .with_fix("leave the tag out: a call that has one works all the same."));
        }
        let (body, one_line) = if let Some(equals) = self.take_sym("=") {
            let value = self.expression()?;
            self.end_of_statement()?;
            (vec![Stmt { kind: StmtKind::Return { value: Some(value) }, span: equals.span }], true)
        } else {
            (self.block("pretend")?, false)
        };
        let stand_in = Name { text: format!("pretend {}", target.text), span: target.span };
        let takes = params.len();
        let function =
            Function { name: stand_in.clone(), params, settings: Vec::new(), body, one_line, server: false };
        self.stand_in = Some(Stmt { kind: StmtKind::Function(function), span: keyword.span });
        Ok(Stmt { kind: StmtKind::Pretend { target, stand_in, takes }, span: keyword.span })
    }

    /// The kind of value a field or a parameter holds, like `number`,
    /// `Player`, or `geo.Point` for a type from a library.
    fn kind_name(&mut self) -> ParseResult<Name> {
        let mut kind = self.expect_name("for the kind of value, like: number")?;
        // `list of Message`: `of` is only a word here.
        if kind.text == "list" && matches!(&self.peek().kind, TokenKind::Name(of) if of == "of") {
            self.advance();
            let of = self.kind_name()?;
            if list_of(&of.text).is_some() {
                return Err(RoveError::new("what is inside the lists of a list can't be said.", of.span)
                    .with_fix("leave that part out: list of list"));
            }
            let len = of.span.col + of.span.len - kind.span.col;
            return Ok(Name { text: format!("list of {}", of.text), span: Span::new(kind.span.line, kind.span.col, len) });
        }
        if self.take_sym(".").is_some() {
            let name = self.expect_name(&format!("after the dot, for a type in {}", kind.text))?;
            kind.text = format!("{}.{}", kind.text, name.text);
            kind.span.len = name.span.col + name.span.len - kind.span.col;
        }
        Ok(kind)
    }

    /// `writing | done | failed`: the words a field or a parameter takes. A
    /// word that isn't a plain name goes in quotes: `"text" | image`.
    fn kind_words(&mut self) -> ParseResult<Name> {
        let mut span = self.peek().span;
        let mut words: Vec<String> = Vec::new();
        loop {
            let token = self.advance();
            let word = kind_word(&token)?;
            if words.iter().any(|w| w.trim_matches('"') == word.trim_matches('"')) {
                return Err(RoveError::new(format!("the word {word} is listed twice."), token.span));
            }
            words.push(word);
            if token.span.line == span.line {
                span.len = token.span.col + token.span.len - span.col;
            }
            if self.take_sym("|").is_none() {
                return Ok(Name { text: words.join(" | "), span });
            }
        }
    }

    /// The default of a field or a parameter. One that lists its words can
    /// name one of them as it is, like a setting: `writing | done = writing`.
    fn default_for(&mut self, kind: &Option<Name>) -> ParseResult<Expr> {
        let ends = matches!(self.peek_ahead(1).kind, TokenKind::Symbol("," | ")") | TokenKind::Newline);
        if let (TokenKind::Name(word), true) = (self.peek().kind.clone(), ends) {
            if kind.as_ref().is_some_and(|k| kind_words(&k.text).is_some()) {
                let span = self.advance().span;
                return Ok(Expr { kind: ExprKind::Text(word), span });
            }
        }
        self.expression()
    }

    /// The same, and whether it says `or nothing` after it.
    fn kind_said(&mut self) -> ParseResult<(Option<Name>, bool)> {
        let lists_words = matches!(self.peek().kind, TokenKind::Text(_))
            || self.peek().is_name() && matches!(self.peek_ahead(1).kind, TokenKind::Symbol("|"));
        let kind = if lists_words { self.kind_words()? } else { self.kind_name()? };
        if self.is_sym("?") {
            return Err(self
                .error_here("a value that may be missing isn't written with a ? here.")
                .with_fix(format!("write it like this: {} or nothing", kind.text)));
        }
        if self.is_sym("[") || self.is_sym("<") {
            return Err(self
                .error_here(format!("{} can't say what kind of values are inside it this way.", kind.text))
                .with_fix(if kind.text == "Optional" {
                    "if it may be missing, write the kind and or nothing: text or nothing"
                } else {
                    "for a list, write it like this: list of number"
                }));
        }
        if !self.is_kw("or") {
            return Ok((Some(kind), false));
        }
        self.advance();
        if !self.is_kw("nothing") {
            return Err(self
                .error_here(format!("a value here can be one kind, or nothing, like: {} or nothing", kind.text))
                .with_fix("to take several kinds, leave the kind out."));
        }
        self.advance();
        Ok((Some(kind), true))
    }

    /// `kinds`: they can say what kind of value they take.
    pub(super) fn parameters(&mut self, kinds: bool) -> ParseResult<Vec<Param>> {
        self.expect_sym("(", "after the function name")?;
        self.outside_tag(|p| {
            let mut params: Vec<Param> = Vec::new();
            while !p.is_sym(")") {
                let name = p.expect_name("for a parameter")?;
                if params.iter().any(|existing| existing.name.text == name.text) {
                    return Err(RoveError::new(
                        format!("the parameter \"{}\" is listed twice.", name.text),
                        name.span,
                    ));
                }
                let (kind, maybe) = if p.is_sym(":") {
                    if !kinds {
                        return Err(p
                            .error_here("a function with no name doesn't say what kind of values it takes.")
                            .with_fix("leave the kind out, like: fn(x) = x * 2\nor give the function a name: fn double(x: number) = x * 2"));
                    }
                    p.advance();
                    p.kind_said()?
                } else {
                    (None, false)
                };
                let default = if p.take_sym("=").is_some() { Some(p.default_for(&kind)?) } else { None };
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
                params.push(Param { name, kind, maybe, default });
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
    pub(super) fn setting_decls(&mut self) -> ParseResult<Vec<SettingDecl>> {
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
    pub(super) fn value_setting(&mut self, name: &Name) -> ParseResult<DeclaredKind> {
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
    pub(super) fn choice_setting(&mut self) -> ParseResult<DeclaredKind> {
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

    pub(super) fn choice_word(&mut self) -> ParseResult<Name> {
        if self.peek().is_name() {
            return self.expect_name("");
        }
        Err(self.error_here(format!(
            "I expected a choice word here, like friendly, but found {}.",
            self.peek().describe()
        )))
    }
}

/// One of the words a field or a parameter takes, as it's written.
fn kind_word(token: &Token) -> ParseResult<String> {
    match &token.kind {
        TokenKind::Text(raw) if raw.is_empty() || raw.contains(['{', '\\', '|', '"']) => {
            Err(RoveError::new("a word listed here is plain text, like \"in progress\".", token.span))
        }
        TokenKind::Text(raw) => Ok(format!("\"{raw}\"")),
        // `text | number` and `Cat | Dog` look like kinds of values.
        TokenKind::Name(word) if VALUE_KINDS.contains(&word.as_str()) || word.starts_with(char::is_uppercase) => {
            Err(RoveError::new("what's listed here is words, not kinds of values.", token.span).with_fix(format!(
                "for the word itself, put it in quotes: \"{word}\"\nto take several kinds of values, leave the kind out."
            )))
        }
        TokenKind::Name(word) => Ok(word.clone()),
        _ => Err(RoveError::new(
            format!("I expected one of the words it takes here, but found {}.", token.describe()),
            token.span,
        )
        .with_fix("put a word that means something in Rove in quotes, like: \"or\"")),
    }
}
