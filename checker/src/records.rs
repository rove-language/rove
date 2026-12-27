//! Checking the types a program makes with `type`, and the records made
//! from them: their fields, defaults and settings.

use super::*;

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
        self.info.types.values().any(|t| t.field(name).is_some())
            || self.imports.values().any(|i| match i {
                Import::Rove(m) => m.types.values().any(|t| t.field(name).is_some()),
                Import::Builtin(_) => false,
            })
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
    pub(super) fn kind_ty(&self, kind: Option<&str>) -> Ty {
        match kind {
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
            if let Some(kind) = &field.kind {
                let known = FIELD_KINDS.contains(&kind.text.as_str())
                    || matches!(self.scopes.find(&kind.text), Some(Entry { type_key: Some(_), .. }));
                if !known {
                    let mut options: Vec<String> = FIELD_KINDS.iter().map(|k| k.to_string()).collect();
                    options.extend(self.scopes.type_names());
                    let err = error(format!("I don't know the kind \"{}\".", kind.text), kind.span);
                    return Err(match did_you_mean(&kind.text, options.iter().map(String::as_str)) {
                        Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
                        None => {
                            err.with_fix(format!("a field can hold: {}, or a type", FIELD_KINDS.join(", ")))
                        }
                    });
                }
            }
            if let Some(default) = &field.default {
                let ty = self.expr(default)?;
                let want = self.kind_ty(field.kind.as_ref().map(|k| k.text.as_str()));
                if kind_clash(want, ty) {
                    return Err(error(
                        format!("{} should be {want}, but its default is {ty}.", field.name.text),
                        default.span,
                    ));
                }
            }
            let ty = self.kind_ty(field.kind.as_ref().map(|k| k.text.as_str()));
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
            let want = self.kind_ty(info.fields[index].kind.as_deref());
            let ty = arg_types[i];
            if kind_clash(want, ty) {
                return Err(error(
                    format!(
                        "{}'s {} should be {want}, but this is {ty}.",
                        info.name, info.fields[index].name
                    ),
                    span,
                ));
            }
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

    /// Parameters can change, and a default can use the ones before it.
    pub(super) fn params(&mut self, params: &[Param]) -> CheckResult<()> {
        for param in params {
            if let Some(default) = &param.default {
                self.expr(default)?;
            }
            self.define(&param.name, Entry::value(MadeWith::Var, Ty::Unknown))?;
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
                Ok(())
            }
            ExprKind::Field { target: record, name } => {
                if let ExprKind::Name(module) = &record.kind {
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
