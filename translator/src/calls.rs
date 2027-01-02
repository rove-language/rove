//! Turning calls into C: built-ins with their settings, the program's own
//! functions, actions on values, and C functions.

use super::*;
use super::expressions::LONG_LIST;

/// The `a` and `b` in `math.floor(a / b)` or `math.ceil(a / b)`, which are
/// exact for whole numbers however big they are.
pub(super) fn rounded_division<'e>(b: &rove_library::Builtin, args: &'e [Expr]) -> Option<(&'e Expr, &'e Expr)> {
    let rounds = matches!(b.name, "floor" | "ceil")
        && rove_library::catalog::module_of(b).is_some_and(|m| m.name == "math");
    match args {
        [Expr { kind: ExprKind::Binary { op: BinaryOp::Divide, left, right }, .. }] if rounds => Some((left, right)),
        _ => None,
    }
}

/// A call to a function that comes with Rove, which something may be
/// standing in for.
fn may_pretend(slot: Option<usize>, b: &rove_library::Builtin, values: &[String], w: &str, real: String) -> String {
    let Some(slot) = slot else { return real };
    let n = values.len();
    let argv = if n == 0 { "NULL".to_string() } else { format!("(RV[]){{{}}}", values.join(", ")) };
    format!("(rv_pretends({slot}) ? rv_stand_in({slot}, {n}, {argv}, '{}', {w}) : {real})", stand_ins::gives(b))
}

impl<'a> Gen<'a> {
    pub(super) fn call(&mut self, call: &Expr, func: &Expr, args: &[Expr]) -> CExpr {
        let callee = match &func.kind {
            ExprKind::Name(_) | ExprKind::Field { .. } => self.checked.calls.get(&key(call.span)).cloned(),
            _ => None,
        };
        // Where to point if it fails: the function's name.
        let (name_span, shown) = match &func.kind {
            ExprKind::Name(name) => {
                (Span::new(func.span.line, func.span.col, name.chars().count()), name.clone())
            }
            ExprKind::Field { name, .. } => (name.span, name.text.clone()),
            _ => (func.span, String::new()),
        };
        let w = self.rw(name_span);

        match callee {
            Some(callee @ (Callee::Type(_) | Callee::ModuleType { .. })) => {
                let (c_type, info) = self.type_c_name(&callee);
                let n = info.fields.len();
                // Which field each value goes in.
                let slots = self.checked.slots(&callee, args);
                let parts: Vec<CExpr> = args.iter().map(|a| self.expr(a)).collect();
                let make = c_type.replacen("T_", "make_", 1);
                self.in_order(parts, |c| {
                    let mut argv = vec!["rv_unset()".to_string(); n.max(1)];
                    for (value, slot) in c.iter().zip(&slots) {
                        argv[*slot] = value.clone();
                    }
                    format!("{make}((RV[]){{{}}}, {w})", argv.join(", "))
                })
            }
            Some(Callee::From { kind, list }) => {
                let (c_type, _) = self.type_c_name(&kind);
                let parts = vec![self.expr(&args[0])];
                self.in_order(parts, |c| format!("rv_from_outside({}, &{c_type}, {list}, {w})", c[0]))
            }
            Some(Callee::Builtin(b)) => {
                // A function from a built-in library, like math.sqrt or file.read,
                // is `rv_<library>_<name>` in the runtime.
                if let Some(m) = rove_library::catalog::module_of(b) {
                    if let Some((left, right)) = rounded_division(b, args) {
                        let parts = vec![self.expr(left), self.expr(right)];
                        let at = self.rw_len(args[0].span, 1);
                        let name = b.name;
                        return self
                            .in_order(parts, |c| format!("rv_math_{name}_of({}, {}, {at}, {w})", c[0], c[1]));
                    }
                    let in_place = std::mem::take(&mut self.in_place);
                    let mut parts: Vec<CExpr> = args.iter().map(|a| self.expr(a)).collect();
                    let n = parts.len();
                    let function = format!("rv_{}_{}", m.name, b.name);
                    // Its settings, if it has any, come after the values: rv_files_list(path, deep, w).
                    let chosen = self.resolved.call(key(call.span)).to_vec();
                    parts.extend(self.settings_args(&chosen, b.settings, func.span));
                    let slot = stand_ins::of_builtin(&self.stand_ins, b);
                    return self.in_order(parts, |c| {
                        let mut values = c.to_vec();
                        if in_place {
                            values[0] = format!("rv_in_place({}, \"random.shuffle\", \"shuffled\", {w})", c[0]);
                        }
                        values.push(w.clone());
                        may_pretend(slot, b, &c[..n], &w, format!("{function}({})", values.join(", ")))
                    });
                }
                self.builtin_call(b.name, args, key(call.span), func.span, &w)
            }
            Some(Callee::C(k)) => {
                let info = self.checked.c_functions[&k].clone();
                let parts: Vec<CExpr> = args.iter().map(|a| self.expr(a)).collect();
                let wheres: Vec<String> = args.iter().map(|a| self.rw(a.span)).collect();
                let c_name = self.c_function_name(&info);
                let call_w = w.clone();
                // Freeing a pointer by hand: Rove then won't do it again.
                let gives_up = self
                    .checked
                    .c_functions
                    .values()
                    .any(|f| f.free.as_deref() == Some(info.rove_name.as_str()));
                let owned = info.free.as_ref().map(|free| format!("CF_{}{free}", self.tag));
                self.in_order(parts, |c| {
                    let converted: Vec<String> = c
                        .iter()
                        .zip(&info.params)
                        .zip(&wheres)
                        .enumerate()
                        .map(|(i, ((value, (param, c_type)), w))| {
                            let what = c::string(&format!("{param} in {}", info.rove_name));
                            if gives_up {
                                return format!("rv_c_give_up({value}, {what}, {w})");
                            }
                            if c_type == "text" && info.params.get(i + 1).is_some_and(|(name, _)| is_size(name)) {
                                return format!("rv_c_sized_text({value}, {what}, {w})");
                            }
                            format!("rv_c_{c_type}({value}, {what}, {w})")
                        })
                        .collect();
                    // What was printed so far is sent out before C runs, so
                    // it isn't lost if the C code crashes.
                    let call = format!("(fflush(stdout), {c_name}({}))", converted.join(", "));
                    let value = match info.returns.as_deref() {
                        None => format!("({call}, rv_nothing())"),
                        Some("double" | "float") => format!("rv_from_c_double({call})"),
                        Some("bool") => format!("rv_from_c_bool({call})"),
                        Some("text") => format!("rv_from_c_text({call})"),
                        Some("pointer") => match &owned {
                            Some(free) => format!("rv_from_c_owned({call}, {free})"),
                            None => format!("rv_from_c_pointer({call})"),
                        },
                        Some(_) => format!("rv_from_c_whole((int64_t){call})"),
                    };
                    // C++ may have thrown, which the bridge noted.
                    if info.cpp {
                        format!("rv_cpp_checked({value}, {}, {call_w})", c::string(&info.rove_name))
                    } else {
                        value
                    }
                })
            }
            Some(callee @ (Callee::User(_) | Callee::Module { .. })) => {
                let info = self.checked.function(&callee);
                // Functions at the top of a file are called straight away;
                // others through the value that holds them.
                let (direct, target) = match &callee {
                    Callee::Module { unit, name } => {
                        (Some(format!("fn_{}{}", self.tags[*unit], c::ident(name))), String::new())
                    }
                    _ => {
                        let decl = self.lookup(&shown).expect("the checker found this function");
                        let direct = match &self.bindings[&decl].storage {
                            Storage::TopFn { code, .. } => Some(code.clone()),
                            _ => None,
                        };
                        (direct, self.read_name(&shown, func.span).code)
                    }
                };
                let mut parts: Vec<CExpr> = args.iter().map(|a| self.expr(a)).collect();
                // What a function promises is about how things are once the
                // tasks it started are done.
                let context = self.contexts.last().unwrap();
                if context.tasks && context.promises.as_ref().is_some_and(|(checks, _)| *checks == shown) {
                    let given = &parts[0].code;
                    parts[0] = CExpr::complex(format!("({{ RV _given = {given}; rv_tasks_end(_tasks); _given; }})"));
                }
                // Values given by name go where the function has them; one
                // left out before another is filled in by the function.
                let slots = self.checked.slots(&callee, args);
                let n = slots.iter().map(|s| s + 1).max().unwrap_or(0);
                let plain = match &callee {
                    Callee::User(id) => self.plain.get(id).cloned(),
                    _ => None,
                };
                if let (Some(plain), Some(code)) = (plain, &direct) {
                    let name = functions::plain_name(code);
                    return self.in_order(parts, |c| {
                        let mut values = vec![String::new(); n];
                        for (value, slot) in c.iter().zip(&slots) {
                            values[*slot] = plain.params[*slot].plainly(value);
                        }
                        plain.gives.as_value(&format!("{name}({})", values.join(", ")))
                    });
                }
                // Settings are worked out after the values, as written.
                let given = parts.len();
                let chosen = self.resolved.call(key(call.span)).to_vec();
                for (setting, c) in info.settings.iter().zip(&chosen) {
                    parts.push(self.user_setting(setting, c, call.span));
                }
                let into_library = matches!(callee, Callee::Module { .. });
                let needs = info.needs;
                // Or only when it's about to refuse one of them: looking
                // costs less than telling it each time.
                let refused: Vec<String> = slots
                    .iter()
                    .filter(|slot| info.kinds[**slot].checks())
                    .map(|slot| {
                        let k = &info.kinds[*slot];
                        let kind = self.kind_from(k.kind.as_deref(), k.unit, k.or_nothing);
                        format!("!rv_fits_kind(_a[{slot}], (RvFieldKind){kind})")
                    })
                    .collect();
                let refused = refused.join(" || ");
                self.in_order(parts, |c| {
                    let (c, chosen) = c.split_at(given);
                    let settings = if chosen.is_empty() {
                        "NULL".to_string()
                    } else {
                        format!("(RV[]){{{}}}", chosen.join(", "))
                    };
                    let mut values = vec!["rv_unset()".to_string(); n];
                    for (value, slot) in c.iter().zip(&slots) {
                        values[*slot] = value.clone();
                    }
                    let values = values.join(", ");
                    let argv = if n == 0 { "NULL".to_string() } else { format!("(RV[]){{{values}}}") };
                    // A function that needs something is told where it was
                    // called, once its values are worked out.
                    let (before, argv, after) = if !needs && refused.is_empty() {
                        (String::new(), argv, "")
                    } else if !needs {
                        let told = format!("if (RV_RARELY({refused})) rv_called_from = {w};");
                        (format!("({{ RV _a[] = {{{values}}}; {told} "), "_a".to_string(), "; })")
                    } else if n == 0 {
                        (format!("(rv_called_from = {w}, "), argv, ")")
                    } else {
                        (format!("({{ RV _a[] = {{{values}}}; rv_called_from = {w}; "), "_a".to_string(), "; })")
                    };
                    let call = match &direct {
                        // A call into a library remembers where it was made,
                        // so a report from inside the library can say.
                        Some(code) if into_library => format!(
                            "({{ rv_library_call({w}); RV _r = {code}(NULL, {n}, {argv}, {settings}); rv_library_return(); _r; }})"
                        ),
                        Some(code) => format!("{code}(NULL, {n}, {argv}, {settings})"),
                        None => format!("rv_call_with({target}, {n}, {argv}, {settings}, {w})"),
                    };
                    format!("{before}{call}{after}")
                })
            }
            None => {
                if let ExprKind::Field { target, name } = &func.kind {
                    return self.method(target, name, args);
                }
                let mut parts = vec![self.expr(func)];
                parts.extend(args.iter().map(|a| self.expr(a)));
                let n = args.len();
                self.in_order(parts, |c| {
                    let argv =
                        if n == 0 { "NULL".to_string() } else { format!("(RV[]){{{}}}", c[1..].join(", ")) };
                    format!("rv_call({}, {n}, {argv}, {w})", c[0])
                })
            }
        }
    }

    pub(super) fn method(&mut self, target: &Expr, name: &Name, args: &[Expr]) -> CExpr {
        let mut parts = vec![self.expr(target)];
        parts.extend(args.iter().map(|a| self.expr(a)));
        let w = self.rw(name.span);
        let method = name.text.clone();
        let known = rove_library::catalog::is_action(&method, args.len());
        self.in_order(parts, |c| match method.as_str() {
            // `xs.add(5)` is `rv_m_add(xs, 5, where)` in the runtime.
            _ if known => {
                let mut values = c.to_vec();
                values.push(w.clone());
                let to_the_end = if TO_THE_END.contains(&method.as_str()) && args.len() == 1 { "_from" } else { "" };
                format!("rv_m_{method}{to_the_end}({})", values.join(", "))
            }
            // A function kept in a field, like button.on_click(3)
            field => {
                let argv = if c.len() == 1 {
                    "NULL".to_string()
                } else {
                    format!("(RV[]){{{}}}", c[1..].join(", "))
                };
                let any = rove_library::catalog::is_action_name(field);
                let get = if any { "rv_action_field" } else { "rv_field_get" };
                format!(
                    "rv_call({get}({}, {}, {w}), {}, {argv}, {w})",
                    c[0],
                    c::string(field),
                    c.len() - 1
                )
            }
        })
    }

    pub(super) fn builtin_call(
        &mut self,
        name: &str,
        args: &[Expr],
        call: Key,
        span: Span,
        w: &str,
    ) -> CExpr {
        let b = rove_library::builtin(name).unwrap();
        let chosen = self.resolved.call(call).to_vec();
        let in_place = std::mem::take(&mut self.in_place);
        // min([a, b]) needs no list, only its items.
        if let ("min" | "max", [Expr { kind: ExprKind::List(items), .. }]) = (name, args) {
            if (1..LONG_LIST).contains(&items.len()) {
                let parts: Vec<CExpr> = items.iter().map(|item| self.part(item, false)).collect();
                let n = parts.len();
                return self.in_order(parts, |c| format!("rv_{name}_of({n}, (RV[]){{{}}}, {w})", c.join(", ")));
            }
        }
        let mut parts: Vec<CExpr> = args.iter().map(|a| self.expr(a)).collect();
        let n = parts.len();
        // Settings are worked out after the values, as written.
        parts.extend(self.settings_args(&chosen, b.settings, span));
        let slot = stand_ins::of_builtin(&self.stand_ins, b);
        self.in_order(parts, |c| {
            let (a, s) = c.split_at(n);
            match name {
                "print" => {
                    let argv = if n == 0 { "NULL".to_string() } else { format!("(RV[]){{{}}}", a.join(", ")) };
                    format!("rv_print({n}, {argv}, {}, {})", s[0], s[1])
                }
                "sort" if in_place => format!(
                    "rv_sort(rv_in_place({}, \"sort\", \"sorted\", {w}), {}, {}, {}, {}, {w})",
                    a[0], s[0], s[1], s[2], s[3]
                ),
                "sort" => format!("rv_sort({}, {}, {}, {}, {}, {w})", a[0], s[0], s[1], s[2], s[3]),
                "average" => format!("rv_average({}, {w})", a[0]),
                "sum" => format!("rv_sum({}, {w})", a[0]),
                "min" => format!("rv_min({}, {w})", a[0]),
                "max" => format!("rv_max({}, {w})", a[0]),
                "round" => format!("rv_round({}, {}, {w})", a[0], s[0]),
                "filter" => format!("rv_filter({}, {}, {w})", a[0], a[1]),
                "map" => format!("rv_map({}, {}, {w})", a[0], a[1]),
                "take" => format!("rv_take({}, {}, {}, {w})", a[0], a[1], s[0]),
                "join" => format!("rv_join({}, {}, {w})", a[0], s[0]),
                "text" => format!("rv_to_text({})", a[0]),
                "kind" => format!("rv_kind({})", a[0]),
                "number" => format!("rv_to_number({}, {w})", a[0]),
                "character" => format!("rv_character({}, {w})", a[0]),
                "ok" => format!("rv_ok({})", a[0]),
                "err" => format!("rv_err({})", a[0]),
                "attempt" => format!("rv_attempt({}, {}, {w})", a[0], s[0]),
                "spawn" => format!("rv_spawn({}, {w})", a[0]),
                "await" => format!("rv_await({}, {w})", a[0]),
                "await first" => format!("rv_await_first({}, {w})", a[0]),
                "stop" => format!("rv_stop_with({}, {w})", a[0]),
                "input" => {
                    let prompt = a.first().cloned().unwrap_or_else(|| "rv_nothing()".into());
                    may_pretend(slot, b, a, w, format!("rv_input({n}, {prompt})"))
                }
                other => unreachable!("no translation for the built-in {other}"),
            }
        })
    }

    // ---- Calling C ----

    pub(super) fn has_c_header(&self) -> bool {
        self.checked.c_uses.iter().any(|u| u.header.is_some() && !u.cpp)
    }

    /// The name C code calls a `c fn` by. With a header, that's its own
    /// name. Without one, Rove declares it from the `c fn` line under a name
    /// of its own, linked to the real one, so the declaration can't clash
    /// with one in the C headers Rove itself uses (like strlen's).
    pub(super) fn c_function_name(&self, info: &rove_checker::CFnInfo) -> String {
        let name = &info.name;
        if info.cpp {
            cpp::bridge_name(&self.tag, &info.rove_name)
        } else if self.has_c_header() {
            name.to_string()
        } else {
            format!("rv_c_fn_{name}")
        }
    }
}

/// Is this what a C function calls the size of the text before it?
fn is_size(name: &str) -> bool {
    ["size", "length", "len", "bytes"].iter().any(|word| name == *word || name.ends_with(&format!("_{word}")))
}
