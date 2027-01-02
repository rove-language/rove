//! Turning expressions into C: values, operators, text with { } in it,
//! lists, dictionaries, fields and indexing.

use super::*;

pub(super) const LONG_LIST: usize = 200;

/// Nothing but numbers, text and the like, so it can be made anywhere.
fn written_out(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Whole(_) | ExprKind::Decimal(_) | ExprKind::Text(_) | ExprKind::Bool(_) | ExprKind::Nothing => true,
        ExprKind::List(items) => items.iter().all(written_out),
        ExprKind::Dict(pairs) => pairs.iter().all(|(key, value)| written_out(key) && written_out(value)),
        _ => false,
    }
}

/// How the code for a choice's place in the list begins when an `if` picks
/// it: a plain C number, where everything else is an RV.
const PICKED: &str = "(int)";

impl<'a> Gen<'a> {
    /// Work out several expressions left to right, then use them. Simple
    /// ones are used directly; the rest go through temporaries so C can't
    /// reorder them.
    pub(super) fn in_order(&mut self, parts: Vec<CExpr>, finish: impl FnOnce(&[String]) -> String) -> CExpr {
        // C may work out a call's arguments in any order. That only matters
        // when something with side effects sits next to anything that isn't
        // a constant.
        let complex = parts.iter().filter(|p| !p.simple).count();
        let others = parts.iter().filter(|p| !p.constant).count();
        if complex == 0 || others <= 1 {
            let codes: Vec<String> = parts.into_iter().map(|p| p.code).collect();
            return CExpr::complex(finish(&codes));
        }
        let mut setup = String::new();
        let mut names = Vec::new();
        for part in parts {
            if part.constant {
                names.push(part.code);
            } else {
                let t = self.fresh("_t");
                let kind = if part.code.starts_with(PICKED) { "int" } else { "RV" };
                setup.push_str(&format!("{kind} {t} = {}; ", part.code));
                names.push(t);
            }
        }
        CExpr::complex(format!("({{ {setup}{}; }})", finish(&names)))
    }

    /// A list or dictionary written out. For a `let`, each part that may
    /// be held elsewhere is copied; the parts written out right here are
    /// new, so they're kept as they are.
    pub(super) fn container(&mut self, expr: &Expr, for_let: bool) -> CExpr {
        match &expr.kind {
            ExprKind::List(items) => {
                if items.is_empty() {
                    return CExpr::complex("rv_list_of(0, NULL)");
                }
                let parts: Vec<CExpr> = items.iter().map(|item| self.part(item, for_let)).collect();
                let n = parts.len();
                if n >= LONG_LIST && items.iter().all(written_out) {
                    return self.long_list(parts);
                }
                self.in_order(parts, |codes| format!("rv_list_of({n}, (RV[]){{{}}})", codes.join(", ")))
            }
            ExprKind::Dict(pairs) => {
                let w = self.rw(expr.span);
                if pairs.is_empty() {
                    return CExpr::complex(format!("rv_dict_of(0, NULL, {w})"));
                }
                // Keys and values side by side: key, value, key, value...
                let parts: Vec<CExpr> = pairs
                    .iter()
                    .flat_map(|(key, value)| [self.expr(key), self.part(value, for_let)])
                    .collect();
                let n = pairs.len();
                self.in_order(parts, |codes| format!("rv_dict_of({n}, (RV[]){{{}}}, {w})", codes.join(", ")))
            }
            _ => unreachable!("only lists and dictionaries are containers"),
        }
    }

    /// A long table of data gets functions of its own, each adding some of
    /// it: C compilers slow right down on one very long function.
    fn long_list(&mut self, parts: Vec<CExpr>) -> CExpr {
        let list = self.fresh("_t");
        let mut calls = String::new();
        for some in parts.chunks(LONG_LIST / 8) {
            let name = self.fresh("list_");
            let lines: String = some.iter().map(|part| format!("    rv_list_push(to, {});\n", part.code)).collect();
            self.prototypes.push(format!("static void {name}(RvList *to);"));
            self.functions.push(format!("static RV_LONG_TOP RV_SLOW void {name}(RvList *to) {{\n{lines}}}\n"));
            calls.push_str(&format!("{name}({list}); "));
        }
        CExpr::complex(format!("({{ RvList *{list} = rv_list_new({}); {calls}rv_list_value({list}); }})", parts.len()))
    }

    pub(super) fn part(&mut self, item: &Expr, for_let: bool) -> CExpr {
        if !for_let {
            return self.expr(item);
        }
        if matches!(item.kind, ExprKind::List(_) | ExprKind::Dict(_)) {
            return self.container(item, true);
        }
        let value = self.expr(item);
        match lock_for(item, self.checked.operators) {
            "rv_lock" => value, // a number or text: the list's own lock is enough
            lock => CExpr::complex(format!("{lock}({})", value.code)),
        }
    }

    pub(super) fn expr(&mut self, expr: &Expr) -> CExpr {
        match &expr.kind {
            ExprKind::Whole(n) => CExpr::constant(format!("rv_whole({n}LL)")),
            ExprKind::Decimal(n) => CExpr::constant(format!("rv_decimal({})", c::double(*n))),
            ExprKind::Text(text) => CExpr::constant(self.literal(text)),
            ExprKind::Bool(b) => CExpr::constant(format!("rv_bool({})", u8::from(*b))),
            ExprKind::Nothing => CExpr::constant("rv_nothing()"),
            ExprKind::Name(name) | ExprKind::Word(name) => self.read_name(name, expr.span),
            ExprKind::TextWithSlots(parts) => self.text_with_slots(parts),
            ExprKind::List(_) | ExprKind::Dict(_) => self.container(expr, false),
            ExprKind::Try(inner) => {
                let value = self.expr(inner).code;
                let w = self.rw(expr.span);
                if self.contexts.len() == 1 {
                    // Outside any function, an err(...) stops the program.
                    return CExpr::complex(format!("rv_try_top({value}, {w})"));
                }
                let t = self.fresh("try_");
                // Handing back nothing has to keep the promises too.
                let kept = match self.contexts.last().unwrap().promises.clone() {
                    Some((name, params)) => {
                        let wait = if self.contexts.last().unwrap().tasks { "rv_tasks_end(_tasks); " } else { "" };
                        let checks = self.read_name(&name, expr.span).code;
                        let mut values = vec![t.clone()];
                        values.extend(params.iter().map(|p| self.read_name(p, expr.span).code));
                        format!(
                            "if ({t}.kind == RV_NOTHING) {{ {wait}rv_call_with({checks}, {}, (RV[]){{{}}}, NULL, {w}); }} ",
                            values.len(),
                            values.join(", ")
                        )
                    }
                    None => String::new(),
                };
                CExpr::complex(format!(
                    "({{ RV {t} = {value}; if (rv_passes_up({t})) {{ {kept}{} return {t}; }} rv_try_value({t}, {w}); }})",
                    self.leave()
                ))
            }
            ExprKind::Unary { op, operand } => {
                let operand = self.expr(operand);
                CExpr::complex(match op {
                    UnaryOp::Negative => format!("rv_neg({}, {})", operand.code, self.rw(expr.span)),
                    UnaryOp::Not => format!("rv_bool(!rv_truthy({}))", operand.code),
                })
            }
            ExprKind::Binary { op, left, right } => self.binary(*op, left, right, expr.span),
            ExprKind::IfValue { condition, yes, no } => {
                let condition = self.expr(condition).code;
                let yes = self.expr(yes).code;
                let no = self.expr(no).code;
                CExpr::complex(format!("(rv_truthy({condition}) ? {yes} : {no})"))
            }
            ExprKind::Range { start, end } => {
                let parts = vec![self.expr(start), self.expr(end)];
                let w = self.rw_len(expr.span, 3);
                self.in_order(parts, |c| format!("rv_range({}, {}, {w})", c[0], c[1]))
            }
            ExprKind::Call { func, args } => self.call(expr, func, args),
            ExprKind::Tagged { expr: inner, .. } => match &inner.kind {
                // The resolver already folded the tag into the call's settings.
                ExprKind::Call { func, args } => self.call(inner, func, args),
                _ => self.expr(inner),
            },
            ExprKind::Index { target, index } => {
                self.index(expr, target, index)
            }
            ExprKind::Field { target, name } => self.field(target, name),
            ExprKind::Named { value, .. } => self.expr(value),
            ExprKind::Lambda { params, body } => self.lambda(params, body, expr.span),
        }
    }

    pub(super) fn binary(&mut self, op: BinaryOp, left: &Expr, right: &Expr, span: Span) -> CExpr {
        let w = self.rw_len(span, op.symbol().len());
        match op {
            BinaryOp::And | BinaryOp::Or => {
                let left = self.expr(left);
                let right = self.expr(right);
                let t = self.fresh("_t");
                let pick = if op == BinaryOp::And {
                    format!("rv_truthy({t}) ? {} : {t}", right.code)
                } else {
                    format!("rv_truthy({t}) ? {t} : {}", right.code)
                };
                CExpr::complex(format!("({{ RV {t} = {}; {pick}; }})", left.code))
            }
            BinaryOp::OrElse => {
                let left = self.expr(left);
                let right = self.expr(right);
                let t = self.fresh("_t");
                CExpr::complex(format!(
                    "({{ RV {t} = {}; rv_passes_up({t}) ? {} : rv_try_value({t}, {w}); }})",
                    left.code, right.code
                ))
            }
            _ => {
                let function = match op {
                    BinaryOp::Add => "rv_add",
                    BinaryOp::Subtract => "rv_sub",
                    BinaryOp::Multiply => "rv_mul",
                    BinaryOp::Divide => "rv_div",
                    BinaryOp::Remainder => "rv_rem",
                    BinaryOp::Equal => "rv_eq",
                    BinaryOp::NotEqual => "rv_not_eq",
                    BinaryOp::Less => "rv_less",
                    BinaryOp::LessOrEqual => "rv_less_eq",
                    BinaryOp::Greater => "rv_greater",
                    BinaryOp::GreaterOrEqual => "rv_greater_eq",
                    BinaryOp::And | BinaryOp::Or | BinaryOp::OrElse => unreachable!(),
                };
                let with_where = !matches!(op, BinaryOp::Equal | BinaryOp::NotEqual);
                let parts = vec![self.expr(left), self.expr(right)];
                self.in_order(parts, |c| {
                    if with_where {
                        format!("{function}({}, {}, {w})", c[0], c[1])
                    } else {
                        format!("{function}({}, {})", c[0], c[1])
                    }
                })
            }
        }
    }

    /// The library a name refers to, if it is one (and isn't hidden by a
    /// variable with the same name).
    pub(super) fn module_named(&self, name: &str) -> Option<Module> {
        if self.lookup(name).is_some() {
            return None;
        }
        if let Some(&unit) = self.uses.get(name) {
            return Some(Module::Rove(unit));
        }
        if self.builtin_uses.contains(&name.to_string()) {
            return rove_library::builtin_module(name).map(Module::Builtin);
        }
        None
    }

    pub(super) fn module_member(&mut self, module: Module, module_name: &str, name: &Name) -> CExpr {
        match module {
            Module::Builtin(m) => {
                if let Some(value) = m.constant(&name.text) {
                    return CExpr::constant(format!("rv_decimal({})", c::double(value)));
                }
                let f = m.function(&name.text).expect("the checker found it");
                let var = format!("B_{}{}_{}", self.tag, m.name, f.name);
                if !self.builtin_values.iter().any(|(v, _)| *v == var) {
                    let code = self.builtin_code(f, format!("rvb_{}_{}", m.name, f.name));
                    let init = format!(
                        "rv_builtin({code}, {}, {}, {}, {})",
                        c::string(&format!("{}.{}", m.name, f.name)),
                        c::string(&f.param_names()),
                        f.params.len(),
                        f.required_args()
                    );
                    self.builtin_values.push((var.clone(), init));
                }
                CExpr::constant(var)
            }
            Module::Rove(unit) => {
                let global = format!("g_{}{}", self.tags[unit], c::ident(&name.text));
                let shown = format!("{module_name}.{}", name.text);
                CExpr::simple(format!("rv_read({global}, {}, {})", c::string(&shown), self.rw(name.span)))
            }
        }
    }

    pub(super) fn field(&mut self, target: &Expr, name: &Name) -> CExpr {
        if let ExprKind::Name(target_name) = &target.kind {
            if let Some(module) = self.module_named(target_name) {
                return self.module_member(module, target_name, name);
            }
            if let Some(decl) = self.lookup(target_name) {
                if let Storage::Settings { owner, .. } = self.bindings[&decl].storage.clone() {
                    let index = self.checked.functions[&owner]
                        .settings
                        .iter()
                        .position(|s| s.name == name.text)
                        .expect("the checker makes sure the setting exists");
                    let binding = &self.bindings[&decl];
                    if binding.depth < self.depth() {
                        let place = format!("(*self->cells[{}])", self.capture_index(decl));
                        return CExpr::simple(format!("rv_list_at({place}, {index})"));
                    }
                    return CExpr::simple(format!("S[{index}]"));
                }
            }
        }
        let record = target;
        if name.text == "length" {
            let target = self.looked_into(record);
            return CExpr::complex(format!("rv_length({}, {})", target.code, self.rw(name.span)));
        }
        let target = self.expr(record);
        CExpr::complex(self.read_field(record, &target.code, name))
    }

    pub(super) fn text_with_slots(&mut self, parts: &[TextPart]) -> CExpr {
        let b = self.fresh("_b");
        let mut code = format!("({{ RvBuf {b}; rv_buf_init(&{b}); ");
        for part in parts {
            match part {
                TextPart::Plain(text) => {
                    code.push_str(&format!("rv_buf_add(&{b}, {}, {}); ", c::string(text), text.len()));
                }
                TextPart::Slot { expr, .. } => {
                    let value = self.expr(expr);
                    let chosen = self.resolved.slot(key(expr.span)).to_vec();
                    let defaults = chosen.iter().all(|c| matches!(c.value, Value::Default(_)));
                    if defaults {
                        code.push_str(&format!("rv_show_into(&{b}, {}, false); ", value.code));
                    } else {
                        let mut parts = vec![value];
                        parts.extend(self.settings_args(&chosen, FORMAT_SETTINGS, expr.span));
                        let w = self.rw(expr.span);
                        let using = numbers_only(&chosen);
                        let slot = self.in_order(parts, |c| format!("rv_buf_slot(&{b}, {}, {using}, {w})", c.join(", ")));
                        code.push_str(&format!("{}; ", slot.code));
                    }
                }
            }
        }
        code.push_str(&format!("rv_buf_done(&{b}); }})"));
        CExpr::complex(code)
    }

    /// An `if` that picks a choice word, with the code for each word.
    fn picked(&mut self, value: &Expr, code: &dyn Fn(&mut Self, &str) -> String) -> CExpr {
        match &value.kind {
            ExprKind::IfValue { condition, yes, no } => {
                let condition = self.expr(condition).code;
                let yes = self.picked(yes, code).code;
                let no = self.picked(no, code).code;
                CExpr::complex(format!("(rv_truthy({condition}) ? {yes} : {no})"))
            }
            _ => CExpr::constant(code(self, rove_settings::choice_word(value))),
        }
    }

    /// The C arguments for a list of settings: a number for each choice
    /// (its position in the list of choices), an RV for anything else.
    pub(super) fn settings_args(
        &mut self,
        chosen: &[Chosen],
        specs: &[SettingSpec],
        span: Span,
    ) -> Vec<CExpr> {
        specs
            .iter()
            .map(|spec| {
                let chosen = chosen.iter().find(|c| c.name == spec.name);
                match spec.kind {
                    SettingKind::Choice(choices) => {
                        let at = |word: &str| choices.iter().position(|c| *c == word).expect("the checker checks choices");
                        if let Some(picks) = chosen.and_then(Chosen::picks) {
                            let picked = self.picked(picks, &|_, word| at(word).to_string());
                            return CExpr::complex(format!("{PICKED}{}", picked.code));
                        }
                        let word = chosen.and_then(Chosen::word).or(spec.default).unwrap();
                        CExpr::constant(at(word).to_string())
                    }
                    _ => match chosen.map(|c| &c.value) {
                        Some(Value::Word(name)) => self.read_name(name, span),
                        Some(Value::Expr(expr)) => self.expr(expr),
                        Some(Value::Default(Some(_))) | None if spec.default.is_some() => {
                            CExpr::constant(self.default_value(spec, default_or(chosen, spec)))
                        }
                        _ => CExpr::constant("rv_nothing()"),
                    },
                }
            })
            .collect()
    }

    /// The value for one setting of a function written in Rove.
    pub(super) fn user_setting(&mut self, setting: &SettingInfo, chosen: &Chosen, span: Span) -> CExpr {
        match (&setting.kind, &chosen.value) {
            (Kind::Choice(_), _) if chosen.picks().is_some() => {
                self.picked(chosen.picks().unwrap(), &|gen, word| gen.literal(word))
            }
            (Kind::Choice(_), _) => {
                let word = chosen.word().expect("choice settings are words").to_string();
                CExpr::constant(self.literal(&word))
            }
            (_, Value::Word(name)) => self.read_name(name, span),
            (_, Value::Expr(expr)) => self.expr(expr),
            (_, Value::Default(None)) => CExpr::constant("rv_nothing()"),
            // Defaults are written out, like 8000, -1.5 or "localhost".
            (Kind::Text, Value::Default(Some(text))) => {
                let text = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(text);
                CExpr::constant(self.literal(text))
            }
            (_, Value::Default(Some(number))) => match number.parse::<i64>() {
                Ok(n) => CExpr::constant(format!("rv_whole({n}LL)")),
                Err(_) => CExpr::constant(format!("rv_decimal({})", c::double(number.parse().unwrap_or(0.0)))),
            },
        }
    }

    pub(super) fn default_value(&mut self, spec: &SettingSpec, default: &str) -> String {
        match spec.kind {
            SettingKind::Number => format!("rv_whole({default}LL)"),
            SettingKind::Text => self.literal(default.trim_matches('"')),
            _ => "rv_nothing()".to_string(),
        }
    }
}

/// The settings of a slot that only mean something for numbers and come
/// from a `using`, so that text and lists are shown as they are: 1 for
/// digits, 2 for commas.
pub(crate) fn numbers_only(chosen: &[Chosen]) -> u8 {
    let using = |name: &str| chosen.iter().any(|c| c.name == name && matches!(c.from, rove_settings::From::Using(_)));
    u8::from(using("digits")) + 2 * u8::from(using("commas"))
}
