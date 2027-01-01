//! Checking calls: built-ins, the program's own functions, actions on
//! lists, text and dictionaries, and the values and settings each gets.

use super::*;

/// Only the program's own functions and types take values by name.
fn no_names(args: &[Expr]) -> CheckResult<()> {
    let named = args.iter().find_map(|a| match &a.kind {
        ExprKind::Named { name, .. } => Some(name),
        _ => None,
    });
    match named {
        Some(name) => Err(error(
            format!(
                "only types and functions made with fn take values by name, so {} can't be named here.",
                name.text
            ),
            name.span,
        )
        .with_fix("give the values in order, without names.")),
        None => Ok(()),
    }
}

impl Checker {
    /// A call, with the settings tag after it if there is one.
    pub(super) fn call(
        &mut self,
        call: &Expr,
        func: &Expr,
        args: &[Expr],
        tag: Option<(&[Setting], Span)>,
    ) -> CheckResult<Ty> {
        let mut arg_types = Vec::with_capacity(args.len());
        for (i, arg) in args.iter().enumerate() {
            let by_item = i == 1 && matches!(arg.kind, ExprKind::Lambda { .. }) && matches!(&func.kind, ExprKind::Name(n) if n == "map" || n == "filter");
            self.items = if by_item { self.items_of(&args[0]) } else { None };
            let found = self.expr(without_name(arg));
            self.items = None;
            arg_types.push(found?);
        }

        // Making a value of a type, like Player(name: "Zed") or geo.Point(1, 2)
        let type_call = match &func.kind {
            ExprKind::Name(name) => match self.scopes.find(name) {
                Some(Entry { type_key: Some(k), .. }) => Some(Callee::Type(k)),
                _ => None,
            },
            ExprKind::Field { target, name } => match &target.kind {
                ExprKind::Name(module)
                    if self.is_module(module)
                        && matches!(&self.imports[module], Import::Rove(i) if i.types.contains_key(&name.text)) =>
                {
                    Some(self.type_named(Some(&Name { text: module.clone(), span: target.span }), name)?)
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(callee) = type_call {
            let name_span = match &func.kind {
                ExprKind::Field { name, .. } => name.span,
                _ => func.span,
            };
            return self.construct(call, callee, name_span, args, &arg_types, tag);
        }
        if let Some(callee) = self.kind_before_from(func)? {
            return self.from_outside(call, callee, func, args, tag);
        }
        // A function from a library, like math.sqrt(2) or robot_sim.follow(path)
        if let ExprKind::Field { target, name } = &func.kind {
            if let ExprKind::Name(module) = &target.kind {
                if self.is_module(module) {
                    let callee = self.module_function(module, name)?;
                    let display = format!("{module}.{}", name.text);
                    let name_span = Span::new(name.span.line, name.span.col, name.text.chars().count());
                    return self.finish_call(call, callee, &display, name_span, args, &arg_types, tag);
                }
            }
        }

        let own = match &func.kind {
            ExprKind::Name(name) => {
                let entry = self.scopes.find(name);
                matches!(entry, Some(Entry { function: Some(_), made_with: MadeWith::Fn, .. } | Entry { second_name: Some(_), .. }))
            }
            _ => false,
        };
        if !own {
            // A function that isn't there is the first thing to say.
            if let ExprKind::Name(name) = &func.kind {
                if self.scopes.find(name).is_none() && builtin(name).is_none() {
                    return Err(self.unknown_name(name, func.span, true));
                }
            }
            no_names(args)?;
        }

        // A method, like scores.add(5) or name.upper()
        if let ExprKind::Field { target, name } = &func.kind {
            let target_ty = self.expr(target)?;
            if CHANGING_METHODS.contains(&name.text.as_str())
                && matches!(target_ty, Ty::List | Ty::Dict | Ty::Unknown)
            {
                if let Some(locked) = self.locked(target) {
                    let what =
                        if name.text == "add" { "nothing can be added to it" } else { "it can't change" };
                    return Err(error(format!("\"{locked}\" was made with let, so {what}."), target.span)
                        .with_fix(format!(
                            "if it needs to change, make it with var instead of let:\n    var {locked} = ..."
                        )));
                }
            }
            // xs.add("a") to a list of number, like xs[0] = "a".
            if let ("add", [item], Some(said)) = (name.text.as_str(), args, self.items_of(target)) {
                self.keeps_kind(&said.field("this"), item, arg_types[0])?;
            }
            if let Some((_, tag_span)) = tag {
                return Err(error(format!(".{}() doesn't have any settings.", name.text), tag_span)
                    .with_fix("remove this tag."));
            }
            // A function kept in a field, like button.on_click(3)
            if let Ty::Record(k, _) = target_ty {
                let info = self.info.types[&k].clone();
                return match info.field(&name.text) {
                    Some(_) => Ok(Ty::Unknown),
                    None => Err(self.no_such_field(&info, name)),
                };
            }
            // It may be a function in a field, also when lists or text have an
            // action with the same name.
            if target_ty == Ty::Unknown && self.any_type_has_field(&name.text) {
                return Ok(Ty::Unknown);
            }
            return self.method(target_ty, name, args.len());
        }

        let ExprKind::Name(name) = &func.kind else {
            if let Some((_, tag_span)) = tag {
                return Err(error(
                    "I can only check a settings tag on a function called by its name.",
                    tag_span,
                )
                .with_fix("give the function a name with fn, then call it by that name."));
            }
            let ty = self.expr(func)?;
            if ty.is_known() && ty != Ty::Function {
                return Err(error(
                    format!("this is {ty}, not a function, so it can't be called."),
                    func.span,
                ));
            }
            return Ok(Ty::Unknown);
        };

        // A library's or settings' own name, like system(...): say what it is.
        if matches!(self.scopes.find(name), Some(Entry { made_with: MadeWith::Module | MadeWith::Settings, .. })) {
            return self.name(name, func.span);
        }
        let callee = match self.scopes.find(name) {
            Some(Entry { made_with: MadeWith::CFn, function: Some(k), .. }) => Callee::C(k),
            Some(Entry { function: Some(k), .. }) => Callee::User(k),
            Some(Entry { second_name: Some(k), .. }) => self.second_names[&k].clone(),
            Some(entry) => {
                if entry.ty.is_known() && entry.ty != Ty::Function {
                    return Err(error(
                        format!("\"{name}\" is {}, not a function, so it can't be called.", entry.ty),
                        func.span,
                    ));
                }
                if let Some((required, total)) = entry.arity {
                    if args.len() < required || args.len() > total {
                        return Err(wrong_count(name, required, total, args.len(), func.span));
                    }
                }
                if let Some((_, tag_span)) = tag {
                    return Err(error(
                        format!("I can't tell which function \"{name}\" holds before the program runs, so I can't check this tag."),
                        tag_span,
                    )
                    .with_fix("call the function by the name it was made with."));
                }
                return Ok(Ty::Unknown);
            }
            None => match builtin(name) {
                Some(b) => Callee::Builtin(b),
                None => return Err(self.unknown_name(name, func.span, true)),
            },
        };
        let name_span = Span::new(func.span.line, func.span.col, name.chars().count());
        self.finish_call(call, callee, name, name_span, args, &arg_types, tag)
    }

    /// `using join <with: word>` puts `word` in every call after it. A call
    /// where `word` is something newer would use that one.
    pub(super) fn using_means_the_same(
        &self,
        callee: Option<&Callee>,
        declared: &[SettingInfo],
        tag: &[Setting],
        at: Span,
    ) -> CheckResult<()> {
        for setting in declared {
            if matches!(setting.kind, Kind::Choice(_)) || tag.iter().any(|s| s.name.text == setting.name) {
                continue;
            }
            let from = self.usings_on.iter().rev().filter(|on| on.line < at.line && on.callee.as_ref() == callee);
            let Some((on, written)) =
                from.filter_map(|on| Some((on, on.settings.iter().find(|s| s.name.text == setting.name)?))).next()
            else {
                continue;
            };
            let mut inside = vec![&written.value];
            while let Some(expr) = inside.pop() {
                inside.extend(crate::results::parts(expr));
                let (ExprKind::Name(name) | ExprKind::Word(name)) = &expr.kind else { continue };
                if self.scopes.line_of(name).is_some_and(|line| line > on.line) {
                    return Err(error(
                        format!("the using on line {} gives this the setting {}: {name}, but \"{name}\" is something else here.", on.line, setting.name),
                        at,
                    )
                    .with_fix("give one of the two another name, or write the setting here too."));
                }
            }
        }
        Ok(())
    }

    /// The checks every call to a known function gets: the number of
    /// values, sure type mistakes, and its settings tag.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn finish_call(
        &mut self,
        call: &Expr,
        callee: Callee,
        name: &str,
        name_span: Span,
        args: &[Expr],
        arg_types: &[Ty],
        tag: Option<(&[Setting], Span)>,
    ) -> CheckResult<Ty> {
        if !matches!(callee, Callee::User(_) | Callee::Module { .. }) {
            no_names(args)?;
        }
        self.info.calls.insert(key(call.span), callee.clone());
        if !self.usings_on.is_empty() {
            let declared = self.info.settings_of(&callee);
            self.using_means_the_same(Some(&callee), &declared, tag.map_or(&[], |(settings, _)| settings), name_span)?;
        }
        let returns = match &callee {
            Callee::Type(_) | Callee::ModuleType { .. } | Callee::From { .. } => unreachable!("types are made in construct"),
            Callee::Builtin(b) => {
                let max = b.max_args().unwrap_or(usize::MAX);
                if args.len() < b.required_args() || args.len() > max {
                    return Err(error(
                        format!(
                            "{name} needs {} ({}), but got {}.",
                            values(&b.required_args().to_string(), b.required_args()),
                            b.param_names(),
                            args.len()
                        ),
                        name_span,
                    )
                    .with_fix(format!("see what it takes with: rove settings {name}")));
                }
                match module_of(b) {
                    Some(m) => module_arg_types(m.name, b.name, arg_types, args)?,
                    None => self.builtin_arg_types(b.name, arg_types, args, name_span)?,
                }
                match b.returns {
                    Returns::Nothing => Ty::Nothing,
                    Returns::Number => Ty::Number,
                    Returns::Text => Ty::Text,
                    Returns::Bool => Ty::Bool,
                    Returns::List | Returns::SameList => Ty::List,
                    Returns::Dict => Ty::Dict,
                    Returns::SameKind => match arg_types.first() {
                        Some(Ty::List) => Ty::List,
                        Some(Ty::Text) => Ty::Text,
                        _ => Ty::Unknown,
                    },
                    Returns::ItemOfFirst | Returns::Unknown => Ty::Unknown,
                }
            }
            Callee::C(k) => {
                if let Some((_, tag_span)) = tag {
                    return Err(error(
                        format!("{name} is a C function, so it doesn't have settings."),
                        tag_span,
                    )
                    .with_fix("remove this tag."));
                }
                let info = self.info.c_functions[k].clone();
                self.c_call_types(&info, name_span, args, arg_types)?
            }
            Callee::User(_) | Callee::Module { .. } => {
                let function = self.info.function(&callee);
                let total = function.params.len();
                let by_name = args.iter().any(|a| matches!(a.kind, ExprKind::Named { .. }));
                if args.len() > total || (args.len() < function.required && !by_name) {
                    let wanted = if function.required == total {
                        total.to_string()
                    } else {
                        format!("{} to {total}", function.required)
                    };
                    return Err(error(
                        format!(
                            "{name} needs {} ({}), but got {}.",
                            values(&wanted, total),
                            function.params.join(", "),
                            args.len()
                        ),
                        name_span,
                    ));
                }
                let slots = self.places_for(&callee, name, name_span, args)?;
                let function = self.info.function(&callee);
                for ((slot, arg), ty) in slots.iter().zip(args).zip(arg_types) {
                    let param = &function.kinds[*slot];
                    if let Some(want) = self.wrong_kind(param, *ty) {
                        return Err(error(format!("{name} needs {want} for {}, but this is {ty}.", param.name), without_name(arg).span));
                    }
                    self.given_to(param, without_name(arg))?;
                }
                self.given_let(&callee, name, args, arg_types);
                Ty::Unknown
            }
        };

        if let Some((settings, _)) = tag {
            let declared = self.info.settings_of(&callee);
            let by_item = matches!(&callee, Callee::Builtin(b) if module_of(b).is_none())
                && settings.iter().any(|s| matches!(s.value.kind, ExprKind::Lambda { .. }));
            self.items = args.first().filter(|_| by_item).and_then(|items| self.items_of(items));
            let checked = self.check_tag(name, &declared, settings);
            self.items = None;
            checked?;
        }
        Ok(returns)
    }

    /// Which of the function's values each of these is. Every name must be
    /// one it has, and everything without a default must be given.
    fn places_for(&self, callee: &Callee, name: &str, name_span: Span, args: &[Expr]) -> CheckResult<Vec<usize>> {
        let function = self.info.function(callee);
        let slots = self.info.slots(callee, args);
        for (i, (arg, slot)) in args.iter().zip(&slots).enumerate() {
            let ExprKind::Named { name: given, .. } = &arg.kind else { continue };
            if *slot == usize::MAX {
                let err = error(format!("{name} doesn't take anything called \"{}\".", given.text), given.span);
                return Err(match did_you_mean(&given.text, function.params.iter().map(String::as_str)) {
                    Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
                    None => err.with_fix(format!("it takes: {}", function.params.join(", "))),
                });
            }
            if slots[..i].contains(slot) {
                return Err(error(format!("{} is given twice.", given.text), given.span));
            }
        }
        let missing: Vec<&str> = function
            .kinds
            .iter()
            .enumerate()
            .filter(|(i, k)| !k.has_default && !slots.contains(i))
            .map(|(_, k)| k.name.as_str())
            .collect();
        if !missing.is_empty() {
            return Err(error(format!("{name} needs {} too.", missing.join(" and ")), name_span));
        }
        Ok(slots)
    }

    /// Catch the argument mistakes we can be sure of, like sum("hello").
    pub(super) fn builtin_arg_types(
        &mut self,
        name: &str,
        types: &[Ty],
        args: &[Expr],
        name_span: Span,
    ) -> CheckResult<()> {
        if let Some(arg) = args.first() {
            let no_order = if matches!(name, "sort" | "min" | "max") { self.no_order(arg) } else { None };
            if let Some(kind) = no_order {
                let message = match (name, kind) {
                    ("sort", Ty::Unknown) => {
                        "I can't sort this list, because it mixes kinds of values (like text and numbers).".to_string()
                    }
                    ("sort", _) => format!("I can't sort this list, because there's no order for {kind}."),
                    (_, Ty::Unknown) => {
                        format!("{name} can't compare the items in this list, because they are different kinds of values.")
                    }
                    _ => format!("{name} can't compare the items in this list, because there's no order for {kind}."),
                };
                return Err(error(message, Span::new(name_span.line, name_span.col, name.len())));
            }
        }
        let needs_list = ["sort", "average", "sum", "min", "max", "filter", "map", "join"];
        if let (Some(&first), Some(arg)) = (types.first(), args.first()) {
            if needs_list.contains(&name) && first.is_known() && first != Ty::List {
                return Err(error(format!("{name} needs a list, but got {first}."), arg.span));
            }
            if name == "take" && first.is_known() && !matches!(first, Ty::List | Ty::Text) {
                return Err(error(format!("take needs a list or text, but got {first}."), arg.span));
            }
            if name == "attempt" && first.is_known() && first != Ty::Function {
                return Err(error(format!("attempt needs a function to run, but got {first}."), arg.span)
                    .with_fix("put fn() = in front, so attempt is what runs it, like: attempt(fn() = number(t))"));
            }
            if name == "round" && first.is_known() && first != Ty::Number {
                return Err(error(format!("round needs a number, but got {first}."), arg.span));
            }
        }
        if let (Some(&second), Some(arg)) = (types.get(1), args.get(1)) {
            if matches!(name, "filter" | "map") {
                self.takes_one_item(arg, &format!("{name} gives the function one item at a time"))?;
            }
            if matches!(name, "filter" | "map") && second.is_known() && second != Ty::Function {
                return Err(error(
                    format!("{name} needs a function to run on each item, but got {second}."),
                    arg.span,
                )
                .with_fix(format!("like: {name}(items, fn(x) = x * 2)")));
            }
            if name == "take" && second.is_known() && second != Ty::Number {
                return Err(error(
                    format!("take needs a count that is 0 or more, but got {second}."),
                    arg.span,
                ));
            }
        }
        Ok(())
    }

    pub(super) fn method(&self, target: Ty, name: &Name, args: usize) -> CheckResult<Ty> {
        let methods: Vec<Method> = match target {
            Ty::List => LIST_METHODS.to_vec(),
            Ty::Text => TEXT_METHODS.to_vec(),
            Ty::Dict => DICT_METHODS.to_vec(),
            Ty::Unknown => LIST_METHODS.iter().chain(TEXT_METHODS).chain(DICT_METHODS).copied().collect(),
            _ => Vec::new(),
        };
        let Some(method) = methods.iter().find(|m| m.name == name.text) else {
            let mut err =
                error(format!("{target} doesn't have an action called \".{}()\".", name.text), name.span);
            if name.text == "length" {
                return Err(err.with_fix("length is a value, not an action: write .length, without ()"));
            }
            if name.text == "join" && matches!(target, Ty::Text) {
                return Err(err.with_fix("join is a built-in that takes the list: join(list) <with: \", \">, with the text that goes in between as with"));
            }
            // .filter(), .sum(), .sort(): built-ins you give the value to.
            if let Some(b) = rove_library::builtin(&name.text).filter(|b| !b.params.is_empty()) {
                return Err(err.with_fix(format!(
                    "{} isn't an action: it's a built-in, used like {}({})",
                    b.name,
                    b.name,
                    b.param_names()
                )));
            }
            let rove_name = method_from_other_languages(&name.text)
                .filter(|known| methods.iter().any(|m| m.name == *known))
                .map(str::to_string);
            if let Some(guess) =
                rove_name.or_else(|| did_you_mean(&name.text, methods.iter().map(|m| m.name)))
            {
                err = err.with_pointer(format!("did you mean \".{guess}()\"?"));
            } else if target == Ty::Dict {
                err = err.with_fix(format!("to call a function kept in a dictionary, write d[\"{}\"](...)", name.text));
            }
            return Err(err);
        };
        let can_stop_early = TO_THE_END.contains(&method.name);
        if args != method.args && !(can_stop_early && args + 1 == method.args) {
            let wanted = method.args.to_string();
            let wanted = if can_stop_early { format!("{} or {wanted}", method.args - 1) } else { wanted };
            return Err(error(
                format!(
                    ".{}() needs {}, but got {args}.",
                    name.text,
                    values(&wanted, method.args)
                ),
                name.span,
            ));
        }
        // On an unknown value, `.slice()` could be a list's or text's: the
        // result is only known when both would give back the same kind.
        let agree = methods.iter().filter(|m| m.name == name.text).all(|m| m.returns == method.returns);
        if !agree {
            return Ok(Ty::Unknown);
        }
        Ok(match method.returns {
            Returns::Nothing => Ty::Nothing,
            Returns::Text => Ty::Text,
            Returns::Bool => Ty::Bool,
            Returns::List => Ty::List,
            Returns::Dict => Ty::Dict,
            _ => Ty::Unknown,
        })
    }
}
