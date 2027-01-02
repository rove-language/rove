//! Checking the types a program makes with `type`, and the records made
//! from them: their fields, defaults and settings.

use super::*;

/// What other languages call the kinds of value.
fn kind_from_other_languages(kind: &str) -> Option<&'static str> {
    Some(match kind.to_lowercase().as_str() {
        "int" | "integer" | "float" | "double" | "decimal" | "num" => "number",
        "str" | "string" | "char" => "text",
        "boolean" => "bool",
        "array" | "tuple" | "vec" | "set" => "list",
        "object" | "map" | "dictionary" | "hash" => "dict",
        "func" | "callable" | "fn" => "function",
        _ => return None,
    })
}

impl Checker {
    /// The type called `name` (or `module.name`).
    pub(super) fn type_named(&mut self, module: Option<&Name>, name: &Name) -> CheckResult<Callee> {
        if let Some(module) = module {
            if !self.is_module(&module.text) {
                return Err(error(
                    format!("there's no library called \"{}\" here.", module.text),
                    module.span,
                )
                .with_fix(format!("bring it in at the top of the file:  use {}", module.text)));
            }
            if let Import::Rove(i) = &self.imports[&module.text] {
                if let Some(info) = i.types.get(&name.text) {
                    let unit = i.unit;
                    self.info.imported_types.insert((unit, name.text.clone()), info.clone());
                    return Ok(Callee::ModuleType { unit, name: name.text.clone() });
                }
            }
            return Err(self.not_in_module(&module.text, name));
        }
        if let Some(Entry { type_key: Some(k), .. }) = self.scopes.find(&name.text) {
            return Ok(Callee::Type(k));
        }
        let names = self.scopes.type_names();
        let err = error(format!("I don't know a type called \"{}\".", name.text), name.span);
        Err(match did_you_mean(&name.text, names.iter().map(String::as_str)) {
            Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
            None => {
                err.with_fix(format!("make it first, like:\n    type {}:\n        name: text", name.text))
            }
        })
    }

    /// Does any type this file can see have a field called `name`?
    pub(super) fn any_type_has_field(&self, name: &str) -> bool {
        self.info.fields.contains(name)
    }

    pub(super) fn no_such_field(&self, info: &TypeInfo, field: &Name) -> RoveError {
        let names: Vec<&str> = info.fields.iter().map(|f| f.name.as_str()).collect();
        let err = error(format!("{} doesn't have a field called \"{}\".", info.name, field.text), field.span);
        match did_you_mean(&field.text, names.iter().copied()) {
            Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
            None => err.with_fix(format!("the fields of {} are: {}", info.name, names.join(", "))),
        }
    }

    /// The type a field of this kind holds, as far as the checker knows.
    /// `unit`: the library the kind comes from, if it does.
    pub(super) fn kind_ty(&self, kind: Option<&str>, unit: Option<usize>) -> Ty {
        match kind {
            Some(kind) if kind_words(kind).is_some() => Ty::Text,
            Some(kind) if list_of(kind).is_some() => Ty::List,
            Some(kind) if self.dict_called(kind, unit).is_some() => Ty::Dict,
            Some("number") => Ty::Number,
            Some("text") => Ty::Text,
            Some("bool") => Ty::Bool,
            Some("list") => Ty::List,
            Some("dict") => Ty::Dict,
            Some("function") => Ty::Function,
            Some(name) => match self.scopes.find(name) {
                Some(Entry { type_key: Some(k), .. }) => Ty::Record(k, leak(name)),
                _ => Ty::Unknown,
            },
            None => Ty::Unknown,
        }
    }

    /// The type a value read from here has, as far as the checker knows.
    pub(super) fn held_ty(&self, field: &FieldInfo) -> Ty {
        if field.or_nothing { Ty::Unknown } else { self.kind_ty(field.kind.as_deref(), field.unit) }
    }

    /// What `field` should be given, when a `got` can surely not go there.
    pub(super) fn wrong_kind(&self, field: &FieldInfo, got: Ty) -> Option<String> {
        let kind = field.kind.as_deref()?;
        if field.or_nothing && got == Ty::Nothing {
            return None;
        }
        // A record made from a library's type is unknown here.
        let whole = kind_words(kind).is_some() || list_of(kind).is_some();
        if let Some(info) = self.dict_called(kind, field.unit) {
            return kind_clash(Ty::Dict, got).then(|| described(&info.name));
        }
        if kind.contains('.') && !whole {
            return (got.is_known() && got != Ty::Nothing).then(|| described(kind));
        }
        let want = self.kind_ty(Some(kind), field.unit);
        kind_clash(want, got).then(|| want.to_string())
    }

    /// A text written out in `value`, for something that lists the words it
    /// takes, must be one of them. `name`: what it's called.
    pub(super) fn known_words(&self, kind: Option<&str>, name: &str, value: &Expr) -> CheckResult<()> {
        let Some(words) = kind.and_then(kind_words) else { return Ok(()) };
        match &value.kind {
            ExprKind::Text(word) if !words.contains(&word.as_str()) => {
                let err = error(format!("{name} is never \"{word}\"."), value.span)
                    .with_fix(format!("{name} can be: {}", words.join(", ")));
                Err(match did_you_mean(word, words) {
                    Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
                    None => err,
                })
            }
            ExprKind::IfValue { yes, no, .. } => {
                self.known_words(kind, name, yes)?;
                self.known_words(kind, name, no)
            }
            _ => Ok(()),
        }
    }

    /// The same, for the cases of a `match`.
    pub(super) fn known_words_in(&self, kind: Option<&str>, name: &str, pattern: &Pattern) -> CheckResult<()> {
        match &pattern.kind {
            PatternKind::Value(value) => self.known_words(kind, name, value),
            PatternKind::Either(options) => {
                options.iter().try_for_each(|option| self.known_words_in(kind, name, option))
            }
            _ => Ok(()),
        }
    }

    /// The kind of a value that lists the words it can be, and its name.
    /// Asked after `expr` was looked at.
    pub(super) fn lists_words(&self, expr: &Expr) -> Option<(String, String)> {
        let name = match &expr.kind {
            ExprKind::Name(name) => name,
            ExprKind::Field { name, .. } => &name.text,
            _ => return None,
        };
        let said = self.said_of(expr).filter(|said| kind_words(&said.kind).is_some())?;
        Some((said.kind, name.clone()))
    }

    /// The kind of value a field or a parameter says it holds must exist.
    pub(super) fn kind_exists(&mut self, kind: &Name, holder: &str) -> CheckResult<()> {
        if kind_words(&kind.text).is_some() {
            return Ok(());
        }
        if let Some(of) = list_of(&kind.text) {
            let len = of.chars().count();
            let span = Span::new(kind.span.line, (kind.span.col + kind.span.len).saturating_sub(len), len);
            return self.kind_exists(&Name { text: of.to_string(), span }, holder).map(|()| {
                if let Some(unit) = self.info.kind_units.get(&key(span)).copied() {
                    self.info.kind_units.insert(key(kind.span), unit);
                }
            });
        }
        if let Some((module, name)) = kind.text.split_once('.') {
            let part = |text: &str, after: usize| Name {
                text: text.to_string(),
                span: Span::new(kind.span.line, kind.span.col + after, text.chars().count()),
            };
            let (module, name) = (part(module, 0), part(name, module.chars().count() + 1));
            if let Callee::ModuleType { unit, .. } = self.type_named(Some(&module), &name)? {
                self.info.kind_units.insert(key(kind.span), unit);
            }
            return Ok(());
        }
        let known = VALUE_KINDS.contains(&kind.text.as_str())
            || matches!(self.scopes.find(&kind.text), Some(Entry { type_key: Some(_), .. }));
        if known {
            return Ok(());
        }
        let mut options: Vec<String> = VALUE_KINDS.iter().map(|k| k.to_string()).collect();
        options.extend(self.scopes.type_names());
        let err = error(format!("I don't know the kind \"{}\".", kind.text), kind.span);
        let guess = kind_from_other_languages(&kind.text).map(String::from);
        Err(match guess.or_else(|| did_you_mean(&kind.text, options.iter().map(String::as_str))) {
            Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
            None => err.with_fix(format!("a {holder} can hold: {}, or a type", VALUE_KINDS.join(", "))),
        })
    }

    /// The fields of a `type` line: their kinds must exist, and defaults
    /// are checked like any value.
    pub(super) fn type_statement(&mut self, decl: &TypeDecl) -> CheckResult<()> {
        // A default can use the fields above it, like `height = width`.
        self.scopes.push();
        let result = self.type_fields(decl);
        self.scopes.pop();
        result?;
        self.type_operators(decl)
    }

    pub(super) fn type_fields(&mut self, decl: &TypeDecl) -> CheckResult<()> {
        for field in &decl.fields {
            if decl.dict && field.name.text == "length" {
                return Err(error("a dictionary's .length is how many keys it has, so a key can't be called that here.", field.name.span)
                    .with_fix("leave this line out, and read and write that key as d[\"length\"]."));
            }
            if let Some(kind) = &field.kind {
                self.kind_exists(kind, "field")?;
            }
            let info = FieldInfo::of_field(field);
            if let Some(default) = &field.default {
                let ty = self.expr(default)?;
                if let Some(want) = self.wrong_kind(&info, ty) {
                    return Err(error(
                        format!("{} should be {want}, but its default is {ty}.", field.name.text),
                        default.span,
                    ));
                }
                self.given_to(&info, default)?;
            }
            let ty = self.held_ty(&info);
            self.define(&field.name, Entry::value(MadeWith::Var, ty))?;
        }
        Ok(())
    }

    /// `+ = plus` in a type: plus must be a function at the top of this
    /// file that can be called with two values.
    pub(super) fn type_operators(&mut self, decl: &TypeDecl) -> CheckResult<()> {
        for operator in &decl.operators {
            let name = &operator.function;
            let symbol = operator.op.symbol();
            let found = match self.scopes.find(&name.text) {
                Some(Entry { function: Some(k), made_with: MadeWith::Fn, .. }) => self.info.functions.get(&k),
                _ => None,
            };
            let Some(function) = found else {
                return Err(error(
                    format!("{symbol} needs a function from this file, but there's none called \"{}\".", name.text),
                    name.span,
                )
                .with_fix(format!("make it, like this:\n    fn {}(a, b):\n        ...", name.text)));
            };
            if function.params.len() < 2 || function.required > 2 {
                return Err(error(
                    format!("{symbol} calls {} with 2 values, but it takes {}.", name.text, function.params.len()),
                    name.span,
                ));
            }
        }
        Ok(())
    }

    /// `Player(name: "Zed")`: every field is given or has a default, no
    /// field is given twice, and values are the right kind when that's sure.
    pub(super) fn construct(
        &mut self,
        call: &Expr,
        callee: Callee,
        name_span: Span,
        args: &[Expr],
        arg_types: &[Ty],
        tag: Option<(&[Setting], Span)>,
    ) -> CheckResult<Ty> {
        let info = self.info.type_info(&callee).cloned().expect("known type");
        if info.dict {
            return Err(self.dict_is_no_value(&info, name_span));
        }
        if let Some((_, tag_span)) = tag {
            return Err(error(
                format!("making {} doesn't have any settings.", described(&info.name)),
                tag_span,
            )
            .with_fix("remove this tag."));
        }
        let mut given: Vec<Option<Span>> = vec![None; info.fields.len()];
        for (i, arg) in args.iter().enumerate() {
            let (index, span) = match &arg.kind {
                ExprKind::Named { name, .. } => match info.fields.iter().position(|f| f.name == name.text) {
                    Some(index) => (index, name.span),
                    None => return Err(self.no_such_field(&info, name)),
                },
                _ => {
                    if i >= info.fields.len() {
                        return Err(error(
                            format!(
                                "{} has {} field(s), but got {} values.",
                                info.name,
                                info.fields.len(),
                                args.len()
                            ),
                            arg.span,
                        ));
                    }
                    (i, arg.span)
                }
            };
            if given[index].is_some() {
                return Err(error(format!("{} is given twice.", info.fields[index].name), span));
            }
            given[index] = Some(span);
            let ty = arg_types[i];
            if let Some(want) = self.wrong_kind(&info.fields[index], ty) {
                return Err(error(
                    format!(
                        "{}'s {} should be {want}, but this is {ty}.",
                        info.name, info.fields[index].name
                    ),
                    span,
                ));
            }
            let field = &info.fields[index];
            self.given_to(field, without_name(&args[i]))?;
        }
        let missing: Vec<&str> = info
            .fields
            .iter()
            .zip(&given)
            .filter(|(f, g)| g.is_none() && !f.has_default)
            .map(|(f, _)| f.name.as_str())
            .collect();
        if !missing.is_empty() {
            let example: Vec<String> = missing.iter().map(|m| format!("{m}: ...")).collect();
            return Err(error(
                format!("making {} needs {}.", described(&info.name), missing.join(" and ")),
                name_span,
            )
            .with_fix(format!("like this: {}({})", info.name, example.join(", "))));
        }
        self.info.calls.insert(key(call.span), callee.clone());
        Ok(match callee {
            Callee::Type(k) => Ty::Record(k, leak(&info.name)),
            _ => Ty::Unknown,
        })
    }

    /// What one parameter says it takes, and its default.
    fn param(&mut self, param: &Param, info: &FieldInfo) -> CheckResult<()> {
        if let Some(kind) = &param.kind {
            self.kind_exists(kind, "parameter")?;
        }
        let Some(default) = &param.default else { return Ok(()) };
        let ty = self.expr(default)?;
        match self.wrong_kind(info, ty) {
            Some(want) => Err(error(
                format!("{} should be {want}, but its default is {ty}.", param.name.text),
                default.span,
            )),
            None => self.given_to(info, default),
        }
    }

    /// Parameters can change, and a default can use the ones before it.
    /// `changed`: names the function gives a whole new value.
    pub(super) fn params(&mut self, params: &[Param], changed: &HashSet<String>) -> CheckResult<()> {
        for param in params {
            let info = FieldInfo::of_param(param);
            let said = self.param(param, &info);
            self.keep(said, ());
            let unit = param.kind.as_ref().and_then(|kind| self.info.kind_units.get(&key(kind.span)).copied());
            let info = FieldInfo { unit, ..info };
            let changes = changed.contains(&param.name.text);
            let item = self.items.take().filter(|_| info.kind.is_none());
            let info = match item {
                Some(item) => FieldInfo { kind: Some(item.kind), or_nothing: item.maybe, unit: item.unit, ..info },
                None => info,
            };
            let ty = if changes { Ty::Unknown } else { self.held_ty(&info) };
            let said = if changes { None } else { said_by(&info) };
            self.define(&param.name, Entry { said, ..Entry::value(MadeWith::Var, ty) })?;
        }
        Ok(())
    }

    pub(super) fn assign(&mut self, target: &Expr, op: AssignOp, value: &Expr) -> CheckResult<()> {
        let value_ty = self.expr(value)?;
        match &target.kind {
            ExprKind::Name(name) => {
                let Some(entry) = self.scopes.peek(name) else {
                    if builtin(name).is_some() {
                        return Err(error(
                            format!("\"{name}\" is a built-in function, so it can't change."),
                            target.span,
                        )
                        .with_fix(format!("pick a different name, like: var my_{name} = ...")));
                    }
                    return Err(error(format!("\"{name}\" doesn't exist yet."), target.span)
                        .with_fix(format!("create it first with: var {name} = ...")));
                };
                self.scopes.reach_if_top(name);
                match entry.made_with {
                    MadeWith::Var => {}
                    MadeWith::Let => {
                        return Err(error(
                            format!("\"{name}\" was made with let, so it can't change."),
                            target.span,
                        )
                        .with_fix(format!(
                            "if it needs to change, make it with var instead of let:\n    var {name} = ..."
                        )))
                    }
                    MadeWith::Fn => {
                        return Err(error(
                            format!("\"{name}\" is a function, so it can't change."),
                            target.span,
                        )
                        .with_fix("to keep a value that changes, make one with var."))
                    }
                    MadeWith::Module => {
                        return Err(error(
                            format!("\"{name}\" is a library, so it can't change."),
                            target.span,
                        ))
                    }
                    MadeWith::Type => {
                        return Err(error(format!("\"{name}\" is a type, so it can't change."), target.span))
                    }
                    MadeWith::CFn => {
                        return Err(error(format!("\"{name}\" is a C function, so it can't change."), target.span))
                    }
                    MadeWith::Settings => {
                        return Err(error("settings can't be changed inside the function.", target.span)
                            .with_fix(
                                "the caller picks them with a tag, like greet(\"Mia\") <style: formal>",
                            ))
                    }
                }
                if let Some(binary) = op_of(op) {
                    self.binary_types(binary, entry.ty, value_ty, target.span, value)?;
                } else if let Some(said) = entry.said.filter(|_| entry.keeps) {
                    self.keeps_kind(&said.field(name), value, value_ty)?;
                }
                Ok(())
            }
            ExprKind::Index { target: items, index } => {
                if let Some(name) = self.locked(items) {
                    return Err(error(
                        format!("\"{name}\" was made with let, so its items can't change."),
                        root_span(items),
                    )
                    .with_fix(format!(
                        "if it needs to change, make it with var instead of let:\n    var {name} = ..."
                    )));
                }
                let items_ty = self.expr(items)?;
                let index_ty = self.expr(index)?;
                self.index_types(items_ty, index_ty, target.span)?;
                if items_ty == Ty::Text {
                    return Err(error("text can't be changed one letter at a time.", target.span)
                        .with_fix("build new text instead, with + or {}"));
                }
                if let (AssignOp::Set, Some(said)) = (op, self.part_said(items, index)?) {
                    self.keeps_kind(&said, value, value_ty)?;
                }
                Ok(())
            }
            ExprKind::Field { target: record, name } => {
                if let ExprKind::Name(module) = &record.kind {
                    if matches!(self.scopes.find(module), Some(Entry { made_with: MadeWith::Settings, .. })) {
                        return Err(error("settings can't be changed inside the function.", target.span)
                            .with_fix(format!("keep it in a name of its own first:\n    var {0} = settings.{0}", name.text)));
                    }
                    if self.is_module(module) {
                        return Err(error(
                            format!("{module}.{} belongs to the {module} library, so it can't be changed here.", name.text),
                            target.span,
                        ));
                    }
                }
                if let Some(locked) = self.locked(record) {
                    return Err(error(
                        format!("\"{locked}\" was made with let, so its fields can't change."),
                        root_span(record),
                    )
                    .with_fix(format!(
                        "if it needs to change, make it with var instead of let:\n    var {locked} = ..."
                    )));
                }
                let field_ty = self.field(record, name)?;
                if let Some(binary) = op_of(op) {
                    self.binary_types(binary, field_ty, value_ty, target.span, value)?;
                } else if kind_clash(field_ty, value_ty) {
                    return Err(error(format!("{} should be {field_ty}, but this is {value_ty}.", name.text), value.span));
                } else if let Some(said) = self.said_of(target) {
                    self.given_to(&said.field(&name.text), value)?;
                }
                Ok(())
            }
            _ => Err(error(
                "I can only store a value in a name, a list position or a field, like x = 1, items[0] = 1 or p.score = 1.",
                target.span,
            )),
        }
    }

    /// The name of the `let` that `expr` is, or is an item inside of, like
    /// `xs` for `xs[0][1]`. A list made with let can't change.
    pub(super) fn locked(&self, expr: &Expr) -> Option<String> {
        match &expr.kind {
            ExprKind::Name(name) => {
                let entry = self.scopes.find(name)?;
                matches!(entry.made_with, MadeWith::Let).then(|| name.clone())
            }
            ExprKind::Index { target, .. } => self.locked(target),
            ExprKind::Field { target, .. } if !matches!(&target.kind, ExprKind::Name(m) if self.is_module(m)) => {
                self.locked(target)
            }
            _ => None,
        }
    }

    /// `sort(xs)` on its own line sorts xs in place, which a let list can't
    /// allow. (Used as a value, it gives back a sorted copy instead.)
    pub(super) fn sort_in_place(&self, expr: &Expr) -> CheckResult<()> {
        if let ExprKind::Tagged { expr, .. } = &expr.kind {
            return self.sort_in_place(expr);
        }
        let ExprKind::Call { args, .. } = &expr.kind else { return Ok(()) };
        // random.shuffle works the same way.
        let (shown, copy) = match self.info.calls.get(&key(expr.span)) {
            Some(Callee::Builtin(b)) if b.name == "sort" && module_of(b).is_none() => ("sort", "sorted"),
            Some(Callee::Builtin(b)) if b.name == "shuffle" => ("random.shuffle", "shuffled"),
            _ => return Ok(()),
        };
        let Some(name) = args.first().and_then(|a| self.locked(a)) else { return Ok(()) };
        Err(error(format!("\"{name}\" was made with let, so {shown} can't change it in place."), expr.span)
            .with_fix(format!(
                "make it with var, or keep the {copy} copy:\n    let {copy} = {shown}({name})"
            )))
    }
}
