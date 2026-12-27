//! What dictionaries and lists say they hold: `dict Message:` with a key on
//! each line, and `list of Message`.
//!
//! Such a dictionary is still a plain one, and may have more keys than its
//! `dict` lists. But every key on the list has to be there, and a key that
//! isn't on it can't be read with a dot.

use super::*;

impl Said {
    /// The same, as something called `name` that holds it.
    pub(super) fn field(&self, name: &str) -> FieldInfo {
        FieldInfo {
            name: name.to_string(),
            kind: Some(self.kind.clone()),
            has_default: false,
            or_nothing: self.maybe,
            unit: self.unit,
        }
    }
}

/// What a field or a parameter says, kept for as long as the checker runs.
pub(super) fn said_by(field: &FieldInfo) -> Option<&'static Said> {
    let kind = field.kind.clone()?;
    Some(said_for_good(Said { kind, unit: field.unit, maybe: field.or_nothing }))
}

pub(super) fn said_for_good(said: Said) -> &'static Said {
    Box::leak(Box::new(said))
}

impl Checker {
    /// What the `dict` called `kind` holds, if it is one.
    pub(super) fn dict_called(&self, kind: &str, unit: Option<usize>) -> Option<TypeInfo> {
        if list_of(kind).is_some() || kind_words(kind).is_some() {
            return None;
        }
        let info = match kind.split_once('.') {
            Some((module, name)) => match unit {
                Some(unit) => self.info.dicts.get(&(unit, name.to_string())),
                None => match self.imports.get(module) {
                    Some(Import::Rove(offers)) => offers.types.get(name),
                    _ => None,
                },
            },
            None => self.scopes.peek(kind).and_then(|entry| self.info.types.get(&entry.type_key?)),
        };
        info.filter(|info| info.dict).cloned()
    }

    /// The same, for the dictionary that `expr` gives.
    pub(super) fn dict_held(&self, expr: &Expr) -> Option<TypeInfo> {
        let said = self.said_of(expr)?;
        self.dict_called(&said.kind, said.unit)
    }

    /// What a value says it holds. Asked after `expr` was looked at.
    pub(super) fn said_of(&self, expr: &Expr) -> Option<Said> {
        match &expr.kind {
            ExprKind::Name(name) => self.scopes.peek(name)?.said.cloned(),
            ExprKind::Field { name, .. } => self.said_at.get(&key(name.span)).cloned(),
            ExprKind::Index { target, index } => {
                let part = self.part_said(target, index).ok()??;
                said_by(&part).cloned()
            }
            ExprKind::Tagged { expr, .. } => self.said_of(expr),
            ExprKind::Try(inner) => self.said_when_ok(inner),
            ExprKind::IfValue { yes, no, .. } => {
                let (yes, no) = (self.said_of(yes)?, self.said_of(no)?);
                let maybe = yes.maybe || no.maybe;
                (yes.kind == no.kind && yes.unit == no.unit).then_some(Said { maybe, ..yes })
            }
            // What comes after `or else` is only used in place of nothing.
            ExprKind::Binary { op: BinaryOp::OrElse, left, right } => {
                let left = self.said_of(left)?;
                let fits = match &right.kind {
                    ExprKind::Call { func, .. } => matches!(&func.kind, ExprKind::Name(name) if name == "stop"),
                    _ => self.said_of(right).is_some_and(|right| right.kind == left.kind && !right.maybe),
                };
                fits.then_some(Said { maybe: false, ..left })
            }
            ExprKind::Call { args, .. } => {
                let Callee::Builtin(b) = self.info.calls.get(&key(expr.span))? else { return None };
                match b.returns {
                    Returns::SameList | Returns::SameKind => self.said_of(args.first()?),
                    Returns::List if module_of(b).is_none() && b.name == "filter" => self.said_of(args.first()?),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// What the value in the ok(...) that `expr` gives holds.
    pub(super) fn said_when_ok(&self, expr: &Expr) -> Option<Said> {
        let ExprKind::Call { func, .. } = &expr.kind else { return None };
        let (Some(Callee::From { list, .. }), ExprKind::Field { target, .. }) = (self.info.calls.get(&key(expr.span)), &func.kind) else {
            return None;
        };
        let kind = written_kind(target)?;
        Some(Said { kind: if *list { format!("list of {kind}") } else { kind }, unit: None, maybe: false })
    }

    /// What `Message.from(value)` or `chats.Message.list_from(value)` calls,
    /// if `func` is written like that.
    pub(super) fn kind_before_from(&mut self, func: &Expr) -> CheckResult<Option<Callee>> {
        let ExprKind::Field { target, name } = &func.kind else { return Ok(None) };
        let kind = match &target.kind {
            ExprKind::Name(kind) => match self.scopes.find(kind) {
                Some(Entry { type_key: Some(k), .. }) => Callee::Type(k),
                _ => return Ok(None),
            },
            ExprKind::Field { target: module, name: kind } => match &module.kind {
                ExprKind::Name(text)
                    if self.is_module(text)
                        && matches!(&self.imports[text], Import::Rove(i) if i.types.contains_key(&kind.text)) =>
                {
                    self.type_named(Some(&Name { text: text.clone(), span: module.span }), kind)?
                }
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        let info = self.info.type_info(&kind).expect("just found");
        if !["from", "list_from"].contains(&name.text.as_str()) {
            let make = if info.dict { String::new() } else { format!("to make one:  {}(...)\n", info.name) };
            return Err(error(format!("{} only has .from(...) and .list_from(...).", info.name), name.span)
                .with_fix(format!("{make}to check a value from outside:  {}.from(value)?", info.name)));
        }
        Ok(Some(Callee::From { kind: Box::new(kind), list: name.text == "list_from" }))
    }

    /// `Message.from(value)`: ok(message) when `value` holds what a Message
    /// has to, or err(why). The same for a list with `Message.list_from`.
    pub(super) fn from_outside(
        &mut self,
        call: &Expr,
        callee: Callee,
        func: &Expr,
        args: &[Expr],
        tag: Option<(&[Setting], Span)>,
    ) -> CheckResult<Ty> {
        let ExprKind::Field { name, .. } = &func.kind else { unreachable!("it has a dot") };
        let shown = self.info.name_of(&callee);
        if let Some((_, at)) = tag {
            return Err(error(format!("{shown} doesn't have any settings."), at).with_fix("remove this tag."));
        }
        if let [Expr { kind: ExprKind::Named { name, .. }, .. }] = args {
            return Err(error(format!("{shown} takes one value, without a name."), name.span));
        }
        if args.len() != 1 {
            return Err(error(format!("{shown} needs 1 value, but got {}.", args.len()), name.span)
                .with_fix(format!("give it what came from outside, like:  {shown}(json.parse(sent))")));
        }
        self.info.calls.insert(key(call.span), callee);
        Ok(Ty::Unknown)
    }

    /// What each thing in a list says it holds.
    pub(super) fn items_of(&self, list: &Expr) -> Option<Said> {
        let said = self.said_of(list)?;
        let kind = list_of(&said.kind)?.to_string();
        Some(Said { kind, unit: said.unit, maybe: false })
    }

    /// The same for `target[index]`: a thing in a list, or a key of a
    /// dictionary that says which it has.
    pub(super) fn part_said(&self, target: &Expr, index: &Expr) -> CheckResult<Option<FieldInfo>> {
        if let Some(item) = self.items_of(target) {
            return Ok(Some(item.field("this")));
        }
        match (&index.kind, self.dict_held(target)) {
            (ExprKind::Text(name), Some(info)) => self.key_of(&info, name, index.span).map(Some),
            _ => Ok(None),
        }
    }

    /// The key called `name` of a dictionary, which must be on its list.
    pub(super) fn key_of(&self, info: &TypeInfo, name: &str, span: Span) -> CheckResult<FieldInfo> {
        if let Some(field) = info.field(name) {
            return Ok(field.clone());
        }
        let err = error(format!("{} doesn't have a key called \"{name}\".", described(&info.name)), span);
        Err(match did_you_mean(name, info.fields.iter().map(|f| f.name.as_str())) {
            Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
            None => err.with_fix(format!("its keys are: {}\nTo read one that may be there too, use .get(\"{name}\")", keys_of(info))),
        })
    }

    pub(super) fn dict_is_no_value(&self, info: &TypeInfo, span: Span) -> RoveError {
        let keys: Vec<String> = info.fields.iter().map(|f| format!("\"{}\": ...", f.name)).collect();
        error(format!("{} says what a dictionary holds, so it isn't a value itself.", info.name), span)
            .with_fix(format!("write the dictionary out, like: {{{}}}", keys.join(", ")))
    }

    /// `value` has to be what `name: kind` says, where that's certain.
    pub(super) fn keeps_kind(&self, field: &FieldInfo, value: &Expr, ty: Ty) -> CheckResult<()> {
        match self.wrong_kind(field, ty) {
            Some(want) => Err(error(format!("{} should be {want}, but this is {ty}.", field.name), value.span)),
            None => self.given_to(field, value),
        }
    }

    /// A value given to something that says what it holds, as far as that's
    /// written out: one of its words, or a list or a dictionary with the
    /// right things in it. That it's the right kind of value is known.
    pub(super) fn given_to(&self, field: &FieldInfo, value: &Expr) -> CheckResult<()> {
        let Some(kind) = field.kind.as_deref() else { return Ok(()) };
        if let ExprKind::IfValue { yes, no, .. } = &value.kind {
            self.part_fits(field, yes)?;
            return self.part_fits(field, no);
        }
        if kind_words(kind).is_some() {
            return self.known_words(Some(kind), &field.name, value);
        }
        if let Some(of) = list_of(kind) {
            let item = Said { kind: of.to_string(), unit: field.unit, maybe: false }.field("each thing in this list");
            if let ExprKind::List(items) = &value.kind {
                return items.iter().try_for_each(|part| self.part_fits(&item, part));
            }
            return match (self.dict_called(of, field.unit), self.items_of(value)) {
                (Some(want), Some(got)) => match self.dict_called(&got.kind, got.unit) {
                    Some(got) => keys_fit(&want, &got, value.span),
                    None => Ok(()),
                },
                _ => Ok(()),
            };
        }
        let Some(want) = self.dict_called(kind, field.unit) else { return Ok(()) };
        if let ExprKind::Dict(pairs) = &value.kind {
            return self.written_dict(&want, pairs, value.span);
        }
        self.dict_held(value).map_or(Ok(()), |got| keys_fit(&want, &got, value.span))
    }

    /// A part that's written out: of a list, a dictionary, or one side of an
    /// `if` that's a value.
    fn part_fits(&self, field: &FieldInfo, part: &Expr) -> CheckResult<()> {
        let ty = self.parts_at.get(&key(part.span)).copied().unwrap_or(Ty::Unknown);
        self.keeps_kind(field, part, ty)
    }

    fn written_dict(&self, want: &TypeInfo, pairs: &[(Expr, Expr)], span: Span) -> CheckResult<()> {
        let mut has = Vec::new();
        for (key, value) in pairs {
            let ExprKind::Text(name) = &key.kind else { return Ok(()) };
            has.push((name.as_str(), key.span));
            if let Some(field) = want.field(name) {
                self.part_fits(field, value)?;
            }
        }
        let Some(lacks) = want.fields.iter().find(|f| !has.iter().any(|(name, _)| *name == f.name)) else {
            return Ok(());
        };
        // A key with a slip in it is most likely this one.
        let extra = has.iter().filter(|(name, _)| want.field(name).is_none());
        for (name, span) in extra {
            if did_you_mean(name, [lacks.name.as_str()]).is_some() {
                return Err(error(format!("{} doesn't have a key called \"{name}\".", described(&want.name)), *span)
                    .with_pointer(format!("did you mean \"{}\"?", lacks.name)));
            }
        }
        Err(error(format!("this dictionary has no \"{}\", so it isn't {}.", lacks.name, described(&want.name)), span)
            .with_fix(format!("{} has: {}", described(&want.name), keys_of(want))))
    }
}

/// A dictionary that says it's `got` goes where a `want` is needed.
fn keys_fit(want: &TypeInfo, got: &TypeInfo, span: Span) -> CheckResult<()> {
    match want.fields.iter().find(|f| got.field(&f.name).is_none()) {
        Some(lacks) => Err(error(
            format!("this is {}, not {}: it has no \"{}\".", described(&got.name), described(&want.name), lacks.name),
            span,
        )),
        None => Ok(()),
    }
}

/// `Message` or `chats.Message`, as a kind is written.
fn written_kind(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Name(name) => Some(name.clone()),
        ExprKind::Field { target, name } => Some(format!("{}.{}", written_kind(target)?, name.text)),
        _ => None,
    }
}

fn keys_of(info: &TypeInfo) -> String {
    info.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ")
}
