//! Checking expressions: names, operators, fields, indexing, lists,
//! dictionaries, text with { } in it, and functions with no name.

use super::*;

impl Checker {
    pub(super) fn expr(&mut self, expr: &Expr) -> CheckResult<Ty> {
        Ok(match &expr.kind {
            ExprKind::Whole(_) | ExprKind::Decimal(_) => Ty::Number,
            ExprKind::Text(_) => Ty::Text,
            ExprKind::TextWithSlots(parts) => {
                for part in parts {
                    if let TextPart::Slot { expr, format } = part {
                        let ty = self.expr(expr)?;
                        let declared: Vec<SettingInfo> =
                            FORMAT_SETTINGS.iter().map(SettingInfo::from_builtin).collect();
                        self.check_tag("text formatting", &declared, format)?;
                        self.using_means_the_same(None, &declared, format, expr.span)?;
                        let for_numbers = format.iter().find(|s| ["digits", "commas"].contains(&s.name.text.as_str()));
                        if let (true, Some(setting)) = (ty.is_known() && ty != Ty::Number, for_numbers) {
                            return Err(error(
                                format!("<{}: ...> only works on numbers, but this is {ty}.", setting.name.text),
                                expr.span,
                            ));
                        }
                    }
                }
                Ty::Text
            }
            ExprKind::Bool(_) => Ty::Bool,
            ExprKind::Nothing => Ty::Nothing,
            ExprKind::Name(name) => self.name(name, expr.span)?,
            ExprKind::Word(word) => {
                return Err(error(format!("\"{word}\" only makes sense as a setting's choice."), expr.span))
            }
            ExprKind::List(items) => {
                for item in items {
                    let ty = self.expr(item)?;
                    self.parts_at.insert(key(item.span), ty);
                }
                Ty::List
            }
            ExprKind::Dict(pairs) => {
                let mut written: Vec<String> = Vec::new();
                for (key, value) in pairs {
                    if matches!(key.kind, ExprKind::Text(_) | ExprKind::Whole(_) | ExprKind::Bool(_)) {
                        let shown = rove_reader::show::show_expr(key);
                        if written.contains(&shown) {
                            return Err(error(format!("the key {shown} is written twice in this dictionary."), key.span)
                                .with_fix("keep one of them: a key holds only one value."));
                        }
                        written.push(shown);
                    }
                    let key_ty = self.expr(key)?;
                    self.dict_key_type(key_ty, key.span)?;
                    let ty = self.expr(value)?;
                    self.parts_at.insert(crate::key(value.span), ty);
                }
                Ty::Dict
            }
            ExprKind::Unary { op, operand } => {
                let ty = self.expr(operand)?;
                match op {
                    UnaryOp::Not => Ty::Bool,
                    UnaryOp::Negative if self.has_operator(ty, BinaryOp::Subtract) => Ty::Unknown,
                    UnaryOp::Negative => {
                        if ty.is_known() && ty != Ty::Number {
                            return Err(error(format!("I can't make {ty} negative."), expr.span));
                        }
                        self.arithmetic(ty.is_known())
                    }
                }
            }
            ExprKind::IfValue { condition, yes, no } => {
                self.expr(condition)?;
                let yes_ty = self.expr(yes)?;
                let no_ty = self.expr(no)?;
                self.parts_at.insert(key(yes.span), yes_ty);
                self.parts_at.insert(key(no.span), no_ty);
                yes_ty.join(no_ty)
            }
            ExprKind::Binary { op, left, right } => {
                let left_ty = self.expr(left)?;
                let right_ty = self.expr(right)?;
                if matches!(op, BinaryOp::Equal | BinaryOp::NotEqual) {
                    for (held, other) in [(left, right), (right, left)] {
                        if let Some((kind, name)) = self.lists_words(held) {
                            self.known_words(Some(&kind), &name, other)?;
                        }
                    }
                    self.never_equal(*op, (left, left_ty), (right, right_ty), expr.span);
                }
                self.binary_types(*op, left_ty, right_ty, expr.span, right)?
            }
            ExprKind::Range { start, end } => {
                for side in [start, end] {
                    let ty = self.expr(side)?;
                    if ty.is_known() && ty != Ty::Number {
                        return Err(error(format!("a range like 1...5 needs whole numbers, but got {ty}."), expr.span));
                    }
                    if let ExprKind::Decimal(n) = side.kind {
                        if n.fract() != 0.0 {
                            return Err(error(format!("a range like 1...5 needs whole numbers, but got {n}."), side.span));
                        }
                    }
                }
                if let (Some(from), Some(to)) = (written_whole(start), written_whole(end)) {
                    if from > to {
                        return Err(error(
                            "a range counts up, and this one starts above its end, so it has no numbers in it.",
                            expr.span,
                        )
                        .with_fix("to count down, sort the range high first:\n    sort(1...5) <order: high_first>"));
                    }
                }
                Ty::List
            }
            ExprKind::Call { func, args } => self.call(expr, func, args, None)?,
            ExprKind::Tagged { expr: inner, settings } => match &inner.kind {
                ExprKind::Call { func, args } => self.call(inner, func, args, Some((settings, expr.span)))?,
                _ => {
                    return Err(error("a settings tag needs to come right after a function call.", expr.span).with_fix(
                        "put it on a call, like sort(x) <order: high_first>,\nor on a value inside text, like \"{x <digits: 1>}\".",
                    ))
                }
            },
            ExprKind::Index { target, index } => {
                let target_ty = self.expr(target)?;
                let index_ty = self.expr(index)?;
                self.index_types(target_ty, index_ty, expr.span)?;
                match self.part_said(target, index)? {
                    Some(part) => self.held_ty(&part),
                    None if target_ty == Ty::Text => Ty::Text,
                    None => Ty::Unknown,
                }
            }
            ExprKind::Field { target, name } => self.field(target, name)?,
            ExprKind::Try(inner) => {
                let ty = self.expr(inner)?;
                if ty.is_known() && ty != Ty::Nothing {
                    return Err(error(
                        format!("? passes an err(...) or nothing up to the caller, but this is always {ty}, so ? does nothing here."),
                        expr.span,
                    ));
                }
                self.said_when_ok(inner).map_or(Ty::Unknown, |said| self.held_ty(&said.field("this")))
            }
            ExprKind::Named { name, .. } => {
                return Err(error(
                    format!("only the values of a call can be given by name, like Player({}: ...).", name.text),
                    name.span,
                ))
            }
            ExprKind::Lambda { params, body } => {
                let saved = (self.in_function, self.loop_depth);
                self.in_function = true;
                self.loop_depth = 0;
                self.scopes.push();
                let result = self.params(params, &HashSet::new()).and_then(|_| self.expr(body));
                self.scopes.pop();
                (self.in_function, self.loop_depth) = saved;
                result?;
                Ty::Function
            }
        })
    }

    pub(super) fn name(&mut self, name: &str, span: Span) -> CheckResult<Ty> {
        if let Some(entry) = self.scopes.find(name) {
            if entry.made_with == MadeWith::Module {
                return Err(error(
                    format!("{name} is a library. Use something from it, like {name}.something."),
                    span,
                ));
            }
            if entry.made_with == MadeWith::Settings {
                return Err(error(
                    "settings holds this function's settings. Use one of them, like settings.style.",
                    span,
                ));
            }
            if entry.made_with == MadeWith::Type {
                return Err(error(
                    match entry.type_key.and_then(|k| self.info.types.get(&k)) {
                        Some(info) if info.dict => return Err(self.dict_is_no_value(info, span)),
                        _ => format!("{name} is a type. To make one, call it, like {name}(...)."),
                    },
                    span,
                ));
            }
            if entry.made_with == MadeWith::CFn {
                return Err(error(
                    format!("{name} is a C function, so it can only be called, like {name}(...)."),
                    span,
                )
                .with_fix(format!(
                    "to pass it around, wrap it in a Rove function:\n    fn my_{name}(x) = {name}(x)"
                )));
            }
            if let Some(k) = entry.function {
                self.passed_around.insert(k);
                let ty = entry.ty;
                self.handed_over(name, &Callee::User(k), span);
                return Ok(ty);
            }
            return Ok(entry.ty);
        }
        if let Some(b) = builtin(name) {
            self.handed_over(name, &Callee::Builtin(b), span);
            return Ok(Ty::Function);
        }
        Err(self.unknown_name(name, span, false))
    }

    /// `map(rows, sort)` after a `using sort <...>`, which is for the calls
    /// written after it: map's own calls don't have those settings.
    fn handed_over(&mut self, name: &str, callee: &Callee, at: Span) {
        let Some(on) = self.usings_on.iter().rev().find(|on| on.line < at.line && on.callee.as_ref() == Some(callee)) else {
            return;
        };
        let message = format!("{name} doesn't have the settings of the using on line {} when it's handed over like this.", on.line);
        self.notes.push(crate::note(message, at, format!("hand over a function that calls it, like: fn(x) = {name}(x)")));
    }

    /// `called`: the name is used like a function, as in `name(...)`.
    pub(super) fn unknown_name(&self, name: &str, span: Span, called: bool) -> RoveError {
        let names = self.scopes.all_names();
        if name.starts_with('<') {
            let sections = names.iter().filter(|n| n.starts_with('<')).map(String::as_str);
            let err = error(format!("I don't know a section called {name} here."), span);
            return match did_you_mean(name, sections) {
                Some(guess) => err.with_pointer(format!("did you mean {guess}?")),
                None => err.with_fix(format!(
                    "name a part of the program first, like:\n    {name}:\n        ...\nA section can be used in the block it's in, and the blocks inside that."
                )),
            };
        }
        let err = error(format!("I don't know anything called \"{name}\"."), span);
        // A built-in library used without `use` first, like math.sqrt.
        if let Some(module) = rove_library::catalog::builtin_module(name) {
            return err.with_fix(format!("put `use {name}` at the top of the file, to use the {name} library ({}).", module.about));
        }
        if let Some(fix) = word_from_other_languages(name, called) {
            return err.with_fix(fix);
        }
        let options = names.iter().map(String::as_str).chain(rove_library::BUILTINS.iter().map(|b| b.name));
        match did_you_mean(name, options) {
            Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
            None if called => err.with_fix(format!("make the function first, like:\n    fn {name}(...):")),
            None => err.with_fix(format!("create it first, like: let {name} = ...")),
        }
    }

    pub(super) fn field(&mut self, target: &Expr, name: &Name) -> CheckResult<Ty> {
        if let ExprKind::Name(target_name) = &target.kind {
            if self.is_module(target_name) {
                return self.module_value(target_name, name);
            }
            if let Some(Entry { made_with: MadeWith::Settings, settings_of: Some(k), .. }) =
                self.scopes.find(target_name)
            {
                let function = &self.info.functions[&k];
                if let Some(setting) = function.settings.iter().find(|s| s.name == name.text) {
                    if !setting.choices().is_empty() {
                        let kind = setting.choices().join(" | ");
                        self.said_at.insert(key(name.span), Said { kind, unit: None, maybe: false });
                    }
                    // Choice words are read as text.
                    return Ok(match setting.kind {
                        Kind::Choice(_) | Kind::Text => Ty::Text,
                        Kind::Number | Kind::Count => Ty::Number,
                        Kind::Function => Ty::Function,
                    });
                }
                let names: Vec<&str> = function.settings.iter().map(|s| s.name.as_str()).collect();
                let mut err = error(
                    format!("{} doesn't have a setting called \"{}\".", function.name, name.text),
                    name.span,
                )
                .with_fix(format!(
                    "the settings {} has are: {}",
                    function.name,
                    names.join(", ")
                ));
                if let Some(guess) = did_you_mean(&name.text, names) {
                    err = err.with_pointer(format!("did you mean \"{guess}\"?"));
                }
                return Err(err);
            }
        }
        let ty = self.expr(target)?;
        if let Ty::Record(k, _) = ty {
            let info = self.info.types[&k].clone();
            return match info.field(&name.text) {
                Some(field) => {
                    if let Some(said) = said_by(field) {
                        self.said_at.insert(key(name.span), said.clone());
                    }
                    Ok(self.held_ty(field))
                }
                None => Err(self.no_such_field(&info, name)),
            };
        }
        if name.text == "length" && matches!(ty, Ty::List | Ty::Text | Ty::Dict | Ty::Unknown) {
            return Ok(Ty::Number);
        }
        if let Some(info) = self.dict_held(target) {
            let field = self.key_of(&info, &name.text, name.span)?;
            if let Some(said) = said_by(&field) {
                self.said_at.insert(key(name.span), said.clone());
            }
            return Ok(self.held_ty(&field));
        }
        // `row.total` is row["total"]. Any value the checker can't pin down
        // might be a dictionary, or made from a type with this field.
        if matches!(ty, Ty::Dict | Ty::Unknown) {
            if !is_mixed_up_length(&name.text) {
                self.keys_read.push(name.clone());
                return Ok(Ty::Unknown);
            }
        }
        let mut err = error(format!("{ty} doesn't have anything called \".{}\".", name.text), name.span);
        if ["len", "size", "count"].contains(&name.text.as_str()) {
            err = err.with_fix("lists, text and dictionaries have .length");
        } else if let Some(guess) = did_you_mean(&name.text, ["length"]) {
            return Err(err.with_pointer(format!("did you mean \".{guess}\"?")));
        }
        Err(err)
    }

    pub(super) fn index_types(&self, target: Ty, index: Ty, span: Span) -> CheckResult<()> {
        if target == Ty::Dict {
            return self.dict_key_type(index, span);
        }
        if target.is_known() && !matches!(target, Ty::List | Ty::Text) {
            return Err(error(
                format!(
                    "only lists, text and dictionaries can be looked into with [ ], but this is {target}."
                ),
                span,
            ));
        }
        if target.is_known() && index.is_known() && index != Ty::Number {
            return Err(error(format!("a position in [ ] must be a whole number, not {index}."), span));
        }
        Ok(())
    }

    /// A dictionary's keys are text, numbers, true/false or nothing: values
    /// that can't change, so a key always finds its way back.
    pub(super) fn dict_key_type(&self, key: Ty, span: Span) -> CheckResult<()> {
        if matches!(key, Ty::List | Ty::Dict | Ty::Function | Ty::Record(..)) {
            return Err(error(format!("a dictionary's key can't be {key}."), span)
                .with_fix("use text or a number as the key, like {\"Mia\": 12}"));
        }
        Ok(())
    }

    /// Does this type say what the operator does to it, with `+ = plus`?
    fn has_operator(&self, ty: Ty, op: BinaryOp) -> bool {
        matches!(ty, Ty::Record(k, _) if self.info.types[&k].has_operator(op))
    }

    /// What arithmetic gives: a number, unless a value that isn't known
    /// could be one of a type with its own operators.
    fn arithmetic(&self, known: bool) -> Ty {
        if known || !self.info.operators { Ty::Number } else { Ty::Unknown }
    }

    /// `guess == 7` where guess is text: it's legal, and never true. Two
    /// values written out say what they mean, as in `expect 1 != "1"`.
    fn never_equal(&mut self, op: BinaryOp, left: (&Expr, Ty), right: (&Expr, Ty), at: Span) {
        let plain = |ty: Ty| matches!(ty, Ty::Number | Ty::Text | Ty::Bool | Ty::List | Ty::Dict);
        let written = |e: &Expr| {
            matches!(e.kind, ExprKind::Whole(_) | ExprKind::Decimal(_) | ExprKind::Text(_) | ExprKind::Bool(_) | ExprKind::List(_) | ExprKind::Dict(_))
        };
        if !plain(left.1) || !plain(right.1) || left.1 == right.1 || written(left.0) && written(right.0) {
            return;
        }
        let always = if op == BinaryOp::Equal { "false" } else { "true" };
        let words = |ty: Ty| ty == Ty::Number || ty == Ty::Text;
        let fix = if words(left.1) && words(right.1) {
            "turn text into a number first, like: number(age)"
        } else {
            "compare two values of the same kind."
        };
        let message = format!("this is always {always}, because it compares {} with {}.", left.1, right.1);
        self.notes.push(crate::note(message, at, fix.to_string()));
    }

    /// The type of `left op right`, or an error if it can't work.
    pub(super) fn binary_types(
        &self,
        op: BinaryOp,
        left: Ty,
        right: Ty,
        span: Span,
        right_expr: &Expr,
    ) -> CheckResult<Ty> {
        let fail = |message: String| Err(error(message, Span::new(span.line, span.col, op.symbol().len())));
        let both_known = left.is_known() && right.is_known();
        if self.has_operator(left, op) || self.has_operator(right, op) {
            return Ok(Ty::Unknown);
        }
        match op {
            BinaryOp::Add => {
                if !both_known {
                    return Ok(if left == right { left } else { Ty::Unknown });
                }
                if left == right && matches!(left, Ty::Number | Ty::Text | Ty::List | Ty::Dict) {
                    return Ok(left);
                }
                let message = format!("I can't add {left} and {right}.");
                if left == Ty::Text || right == Ty::Text {
                    return Err(error(message, Span::new(span.line, span.col, 1)).with_fix(
                        "put the value inside the text with curly braces, like \"Total: {total}\"",
                    ));
                }
                fail(message)
            }
            BinaryOp::Subtract | BinaryOp::Multiply | BinaryOp::Divide | BinaryOp::Remainder => {
                let bad = |ty: Ty| ty.is_known() && ty != Ty::Number;
                if bad(left) || bad(right) {
                    let words = match op {
                        BinaryOp::Subtract => "subtract",
                        BinaryOp::Multiply => "multiply",
                        BinaryOp::Divide => "divide",
                        _ => "find the remainder of",
                    };
                    let mut err = fail(format!("I can only {words} numbers, but got {left} and {right}."));
                    if left == Ty::Text || right == Ty::Text {
                        let fix = if op == BinaryOp::Multiply {
                            "turn text into a number with number(...), or repeat text with .repeat(3)."
                        } else {
                            "turn text into a number first, like: number(age)"
                        };
                        err = err.map_err(|e| e.with_fix(fix));
                    }
                    return err;
                }
                let zero = matches!(right_expr.kind, ExprKind::Whole(0))
                    || matches!(right_expr.kind, ExprKind::Decimal(n) if n == 0.0);
                if matches!(op, BinaryOp::Divide | BinaryOp::Remainder) && zero {
                    return fail("I can't divide by zero.".into());
                }
                Ok(self.arithmetic(both_known))
            }
            BinaryOp::Equal | BinaryOp::NotEqual => Ok(Ty::Bool),
            BinaryOp::Less | BinaryOp::LessOrEqual | BinaryOp::Greater | BinaryOp::GreaterOrEqual => {
                let comparable = |ty: Ty| matches!(ty, Ty::Number | Ty::Text | Ty::List | Ty::Unknown);
                if !comparable(left) || !comparable(right) || (both_known && left != right) {
                    let mut err = fail(format!("I can't compare {left} with {right} using {}.", op.symbol()));
                    if left == Ty::Bool {
                        err = err.map_err(|e| e.with_fix("compare two values at a time, like: 0 < x and x < 10"));
                    } else if matches!((left, right), (Ty::Text, Ty::Number) | (Ty::Number, Ty::Text)) {
                        err = err.map_err(|e| e.with_fix("turn text into a number first, like: number(age)"));
                    }
                    return err;
                }
                Ok(Ty::Bool)
            }
            BinaryOp::And | BinaryOp::Or => Ok(left.join(right)),
            BinaryOp::OrElse if left.is_known() && left != Ty::Nothing => fail(format!(
                "or else is for a value that can be an err(...) or nothing, but this is always {left}."
            ))
            .map_err(|e| {
                e.with_fix(if left == Ty::Number {
                    "the value is always there, so take the or else part out. number(...) stops when the text isn't a number: for that case, write attempt(fn() = number(t)) or else 0"
                } else {
                    "take the or else part out; the value is always there."
                })
            }),
            BinaryOp::OrElse => Ok(Ty::Unknown),
        }
    }
}

/// A whole number written out, like 5 or -3, exactly.
fn written_whole(e: &Expr) -> Option<i128> {
    match &e.kind {
        ExprKind::Whole(n) => Some(*n as i128),
        ExprKind::Unary { op: UnaryOp::Negative, operand } => written_whole(operand).map(|v| -v),
        _ => None,
    }
}

/// `.lenght` can only be a mistyped `.length`: it has the same letters.
fn is_mixed_up_length(name: &str) -> bool {
    let sorted = |word: &str| {
        let mut letters: Vec<char> = word.chars().collect();
        letters.sort_unstable();
        letters
    };
    name != "length" && sorted(name) == sorted("length")
}
