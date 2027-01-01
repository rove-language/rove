//! Reading expressions, from the loosest operators (like `or` and `|>`)
//! down to single values, calls, indexing and settings tags.

use super::*;

impl Parser {
    pub(super) fn expression(&mut self) -> ParseResult<Expr> {
        if self.is_kw("if") {
            return self.deeper(|p| p.if_value());
        }
        let value = self.deeper(|p| p.or_else())?;
        if self.is_kw("if") {
            return Err(self
                .error_here("an if that gives a value starts with the question.")
                .with_fix("like this: if ready: \"yes\" else: \"no\""));
        }
        Ok(value)
    }

    /// `if ready: "yes" else: "no"`, where a value goes. It always has an
    /// else, so there's always a value.
    fn if_value(&mut self) -> ParseResult<Expr> {
        let word = self.advance(); // if
        // The question ends at the `:`, so a `>` in it means "greater than",
        // in a settings tag too.
        let condition = self.outside_tag(|p| p.expression())?;
        self.expect_sym(":", "after the question, like if ready: \"yes\" else: \"no\"")?;
        let yes = self.expression()?;
        if !self.is_kw("else") {
            return Err(self
                .error_here("an if that gives a value needs an else, so there's a value either way.")
                .with_fix("like this: if ready: \"yes\" else: \"no\""));
        }
        self.advance(); // else
        let no = if self.is_kw("if") {
            self.deeper(|p| p.if_value())?
        } else {
            self.expect_sym(":", "after else")?;
            self.expression()?
        };
        Ok(Expr {
            kind: ExprKind::IfValue { condition: Box::new(condition), yes: Box::new(yes), no: Box::new(no) },
            span: word.span,
        })
    }

    /// `read(x) or else 0`: what it came to, or the other value if it
    /// failed (`err`) or is nothing.
    pub(super) fn or_else(&mut self) -> ParseResult<Expr> {
        let mut left = self.compared_pipelines()?;
        let mut parts = 1;
        while self.at_or_else() {
            self.chain_part(&mut parts)?;
            let op = self.advance(); // or
            self.advance(); // else
            let right = self.compared_pipelines()?;
            left = binary(BinaryOp::OrElse, op.span, left, right);
        }
        Ok(left)
    }

    fn at_or_else(&self) -> bool {
        self.is_kw("or") && matches!(self.peek_ahead(1).kind, TokenKind::Keyword("else"))
    }

    /// Read something nested one level deeper, unless that's too deep.
    pub(super) fn deeper(
        &mut self,
        read: impl FnOnce(&mut Parser) -> ParseResult<Expr>,
    ) -> ParseResult<Expr> {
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
    pub(super) fn chain_part(&self, parts: &mut usize) -> ParseResult<()> {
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
    pub(super) fn compared_pipelines(&mut self) -> ParseResult<Expr> {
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
    pub(super) fn pipeline(&mut self) -> ParseResult<Expr> {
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

    pub(super) fn or_expr(&mut self) -> ParseResult<Expr> {
        let mut left = self.and_expr()?;
        let mut parts = 1;
        while self.is_kw("or") && !self.at_or_else() {
            self.chain_part(&mut parts)?;
            let op = self.advance();
            let right = self.and_expr()?;
            left = binary(BinaryOp::Or, op.span, left, right);
        }
        Ok(left)
    }

    pub(super) fn and_expr(&mut self) -> ParseResult<Expr> {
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

    pub(super) fn not_expr(&mut self) -> ParseResult<Expr> {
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

    pub(super) fn comparison(&mut self) -> ParseResult<Expr> {
        let mut left = self.range()?;
        let mut before = None;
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
            // `a == b == c` would compare c with true or false. (The checker
            // says so for `1 < x < 10`, where the kinds don't fit.)
            let same = |op| matches!(op, BinaryOp::Equal | BinaryOp::NotEqual);
            if before.is_some_and(|before| same(before) || same(op)) {
                return Err(RoveError::new("I can only compare two values at a time.", op_token.span)
                    .with_fix("use and for the rest, like: a == b and b == c"));
            }
            before = Some(op);
            let right = self.range()?;
            left = binary(op, op_token.span, left, right);
        }
        Ok(left)
    }

    pub(super) fn range(&mut self) -> ParseResult<Expr> {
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

    pub(super) fn additive(&mut self) -> ParseResult<Expr> {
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

    pub(super) fn term(&mut self) -> ParseResult<Expr> {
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
    pub(super) fn binary_op(&self, symbols: &[&str]) -> Option<BinaryOp> {
        symbols.iter().find(|s| self.is_sym(s)).and_then(|s| BinaryOp::from_symbol(s))
    }

    pub(super) fn unary(&mut self) -> ParseResult<Expr> {
        if let Some(minus) = self.take_sym("-") {
            let operand = self.deeper(|p| p.unary())?;
            return Ok(Expr {
                kind: ExprKind::Unary { op: UnaryOp::Negative, operand: Box::new(operand) },
                span: minus.span,
            });
        }
        self.with_tasks()
    }

    /// A value, or `spawn` or `await` and the value it's about.
    fn with_tasks(&mut self) -> ParseResult<Expr> {
        match &self.peek().kind {
            TokenKind::Name(word) if word == "spawn" => self.deeper(|p| p.spawn()),
            TokenKind::Name(word) if word == "await" => self.deeper(|p| p.await_task()),
            _ => self.postfix(),
        }
    }

    /// `spawn fetch(url)`: kept as a call of the built-in `spawn` with a
    /// function that has no name and makes the call.
    fn spawn(&mut self) -> ParseResult<Expr> {
        let word = self.advance();
        self.task_word("spawn", "like: let page = spawn fetch(url)")?;
        let body = self.postfix()?;
        let call = match &body.kind {
            ExprKind::Tagged { expr, .. } => expr,
            _ => &body,
        };
        if !matches!(call.kind, ExprKind::Call { .. }) {
            if let ExprKind::Try(_) = call.kind {
                return Err(RoveError::new("a task has no answer yet, so ? can't look at it here.", body.span)
                    .with_fix("write the ? where you wait for the task, like: await page?"));
            }
            let fix = match &call.kind {
                ExprKind::Name(name) => format!("call it: spawn {name}()"),
                _ => "like: let page = spawn fetch(url)".to_string(),
            };
            return Err(RoveError::new("spawn starts a call, so there has to be one after it.", body.span).with_fix(fix));
        }
        let span = Span::new(word.span.line, word.span.col + 1, word.span.len - 1);
        let run = Expr { kind: ExprKind::Lambda { params: Vec::new(), body: Box::new(body) }, span };
        let func = Expr { kind: ExprKind::Name("spawn".into()), span: word.span };
        Ok(Expr { kind: ExprKind::Call { func: Box::new(func), args: vec![run] }, span: word.span })
    }

    /// `await task`, `await tasks`, `await all(tasks)` or `await first(tasks)`:
    /// a call of a built-in. In `await task?` the `?` is about what it gives
    /// back.
    fn await_task(&mut self) -> ParseResult<Expr> {
        let word = self.advance();
        self.task_word("await", "like: print(await page)")?;
        let how = match &self.peek().kind {
            TokenKind::Name(how) if (how == "first" || how == "all") && self.peek_ahead(1).is_symbol("(") => Some(how.clone()),
            _ => None,
        };
        let (name, task) = match how {
            Some(how) => {
                self.advance();
                let mut args = self.call_args()?;
                if args.len() != 1 || matches!(args[0].kind, ExprKind::Named { .. }) {
                    return Err(RoveError::new(format!("await {how} takes one list of tasks."), word.span)
                        .with_fix(format!("like: await {how}([a, b])")));
                }
                (if how == "first" { "await first" } else { "await" }, args.remove(0))
            }
            None => ("await", self.with_tasks()?),
        };
        let mut marks = Vec::new();
        let mut task = task;
        while let ExprKind::Try(inner) = task.kind {
            marks.push(task.span);
            task = *inner;
        }
        let func = Expr { kind: ExprKind::Name(name.into()), span: word.span };
        let mut node = Expr { kind: ExprKind::Call { func: Box::new(func), args: vec![task] }, span: word.span };
        while self.is_sym("?") {
            marks.push(self.advance().span);
        }
        for span in marks {
            node = Expr { kind: ExprKind::Try(Box::new(node)), span };
        }
        Ok(node)
    }

    /// `spawn` and `await` are followed by a value, on the same line.
    fn task_word(&mut self, word: &str, fix: &str) -> ParseResult<()> {
        let nothing = self.peek().ends_statement()
            || [")", "]", "}", ",", ":", "=", "."].iter().any(|s| self.peek().is_symbol(s));
        if !nothing {
            return Ok(());
        }
        let what = if word == "spawn" { "a call" } else { "a task" };
        Err(self.error_here(format!("{word} needs {what} after it.")).with_fix(fix.to_string()))
    }

    /// Whatever follows a value: calls, indexing, `.name` and settings tags.
    pub(super) fn postfix(&mut self) -> ParseResult<Expr> {
        let mut node = self.primary()?;
        loop {
            let span = node.span;
            let is_call = matches!(node.kind, ExprKind::Call { .. });
            // After a call, `<name: value` can only be a tag, so a missing
            // `>` gets a message about the tag.
            if (is_call && self.looks_like_tag_start() && !self.an_else_comes_first()) || (!self.in_text_slot && self.at_settings_tag()) {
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
                        .error_here(
                            "Rove takes part of a list or text with .slice(from, to), not with [ : ].",
                        )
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
                let name = self.name_after_dot()?;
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
    pub(super) fn call_args(&mut self) -> ParseResult<Vec<Expr>> {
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
    pub(super) fn comma_list(&mut self, close: &str, where_text: &str) -> ParseResult<Vec<Expr>> {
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
    pub(super) fn dict(&mut self, span: Span) -> ParseResult<Expr> {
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
    pub(super) fn at_settings_tag(&self) -> bool {
        self.looks_like_tag_start() && self.tag_closes_on_this_line() && !self.an_else_comes_first()
    }

    /// The start of a tag: the opening bracket, `name:`, and a value.
    pub(super) fn looks_like_tag_start(&self) -> bool {
        if !self.is_sym(TAG_OPEN) || !self.peek_ahead(1).is_name() || !self.peek_ahead(2).is_symbol(":") {
            return false;
        }
        match &self.peek_ahead(3).kind {
            TokenKind::Name(_) | TokenKind::Whole(_) | TokenKind::Decimal(_) | TokenKind::Text(_) => true,
            TokenKind::Keyword(word) => matches!(*word, "true" | "false" | "nothing" | "fn" | "not" | "if"),
            TokenKind::Symbol(symbol) => matches!(*symbol, "-" | "(" | "["),
            _ => false,
        }
    }

    /// A tag always closes on the line it opens on. In `if x < y: print(x)`
    /// nothing closes the `<`, so it must mean "less than".
    pub(super) fn tag_closes_on_this_line(&self) -> bool {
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

    /// In `if x < y: "low" else if z > 9: "high"` the `<` could start a tag
    /// that the `>` closes. An `else` whose `if` came before the `<` says it
    /// means "less than".
    fn an_else_comes_first(&self) -> bool {
        let mut depth = 0usize; // brackets
        let mut tags = 0usize; // tags inside this one
        let mut ifs = 0usize; // ifs inside this one
        for (i, token) in self.tokens.iter().enumerate().skip(self.pos + 1) {
            match &token.kind {
                TokenKind::Newline | TokenKind::End | TokenKind::Indent | TokenKind::Dedent => return false,
                TokenKind::Symbol("(" | "[") => depth += 1,
                TokenKind::Symbol(")" | "]") if depth == 0 => return false,
                TokenKind::Symbol(")" | "]") => depth -= 1,
                _ if depth > 0 => {}
                TokenKind::Symbol(TAG_OPEN) if self.tokens.get(i + 2).is_some_and(|t| t.is_symbol(":")) => tags += 1,
                TokenKind::Symbol(TAG_CLOSE) if tags == 0 => return false,
                TokenKind::Symbol(TAG_CLOSE) => tags -= 1,
                TokenKind::Keyword("if") => ifs += 1,
                TokenKind::Keyword("else") if self.tokens[i - 1].is_keyword("or") => {}
                TokenKind::Keyword("else") if ifs == 0 => return true,
                TokenKind::Keyword("else") => ifs -= 1,
                _ => {}
            }
        }
        false
    }

    /// `<name: value, name: value>`
    pub(super) fn settings_tag(&mut self) -> ParseResult<Vec<Setting>> {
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
                _ => self.expression()?,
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

    pub(super) fn primary(&mut self) -> ParseResult<Expr> {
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
                let params = self.parameters(false)?;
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
                );
            }
        };
        self.advance();
        Ok(Expr { kind, span })
    }
}
