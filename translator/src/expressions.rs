//! Turning expressions into C: values, operators, text with { } in it,
//! lists, dictionaries, fields and indexing.

use super::*;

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
                setup.push_str(&format!("RV {t} = {}; ", part.code));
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
                CExpr::complex(format!(
                    "({{ RV {t} = {value}; if (rv_passes_up({t})) {{ {} return {t}; }} rv_try_value({t}, {w}); }})",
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
                let parts = vec![self.expr(target), self.expr(index)];
                let w = self.rw(expr.span);
                self.in_order(parts, |c| format!("rv_index({}, {}, {w})", c[0], c[1]))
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
                    let init = format!(
                        "rv_builtin(rvb_{}_{}, {}, {}, {}, {})",
                        m.name,
                        f.name,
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
        let target = self.expr(target);
        if name.text == "length" {
            return CExpr::complex(format!("rv_length({}, {})", target.code, self.rw(name.span)));
        }
        CExpr::complex(format!(
            "rv_field_get({}, {}, {})",
            target.code,
            c::string(&name.text),
            self.rw(name.span)
        ))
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
                        let settings = self.settings_args(&chosen, FORMAT_SETTINGS, expr.span);
                        code.push_str(&format!(
                            "rv_buf_slot(&{b}, {}, {}, {}, {}, {}, {}); ",
                            value.code,
                            settings[0],
                            settings[1],
                            settings[2],
                            settings[3],
                            self.rw(expr.span)
                        ));
                    }
                }
            }
        }
        code.push_str(&format!("rv_buf_done(&{b}); }})"));
        CExpr::complex(code)
    }

    /// The C arguments for a list of settings: a number for each choice
    /// (its position in the list of choices), an RV for anything else.
    pub(super) fn settings_args(
        &mut self,
        chosen: &[Chosen],
        specs: &[SettingSpec],
        span: Span,
    ) -> Vec<String> {
        specs
            .iter()
            .map(|spec| {
                let chosen = chosen.iter().find(|c| c.name == spec.name);
                match spec.kind {
                    SettingKind::Choice(choices) => {
                        let word = chosen.and_then(Chosen::word).or(spec.default).unwrap();
                        choices
                            .iter()
                            .position(|c| *c == word)
                            .expect("the checker checks choices")
                            .to_string()
                    }
                    _ => match chosen.map(|c| &c.value) {
                        Some(Value::Word(name)) => self.read_name(name, span).code,
                        Some(Value::Expr(expr)) => self.expr(expr).code,
                        Some(Value::Default(Some(_))) | None if spec.default.is_some() => {
                            self.default_value(spec, default_or(chosen, spec))
                        }
                        _ => "rv_nothing()".to_string(),
                    },
                }
            })
            .collect()
    }

    /// The value for one setting of a function written in Rove.
    pub(super) fn user_setting(&mut self, setting: &SettingInfo, chosen: &Chosen, span: Span) -> String {
        match (&setting.kind, &chosen.value) {
            (Kind::Choice(_), _) => {
                let word = chosen.word().expect("choice settings are words").to_string();
                self.literal(&word)
            }
            (_, Value::Word(name)) => self.read_name(name, span).code,
            (_, Value::Expr(expr)) => self.expr(expr).code,
            (_, Value::Default(None)) => "rv_nothing()".to_string(),
            // Defaults are written out, like 8000, -1.5 or "localhost".
            (Kind::Text, Value::Default(Some(text))) => {
                let text = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(text);
                self.literal(text)
            }
            (_, Value::Default(Some(number))) => match number.parse::<i64>() {
                Ok(n) => format!("rv_whole({n}LL)"),
                Err(_) => format!("rv_decimal({})", c::double(number.parse().unwrap_or(0.0))),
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
