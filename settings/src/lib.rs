//! The settings resolver: works out the full settings for every call.
//!
//! A setting can be written in three places, and the closest one wins:
//!
//! 1. a tag on the call itself: `sort(x) <method: quick>`
//! 2. a `using` line with a block: everything indented under it
//! 3. a `using` line without a block: the rest of the block it's in, which
//!    for a line at the top of the file means the rest of the file
//!
//! Anything not written anywhere keeps the function's default. When
//! several `using` lines cover the same call, the innermost wins, and
//! between two at the same level, the later one.
//!
//! This all happens before the program runs, so the translator knows the
//! exact settings at every call and a tag costs nothing at run time.
//!
//! The same rules cover values inside `{ }` in text: `using text <digits: 2>`
//! sets how numbers are shown, and a tag in the slot itself wins over it.

use std::collections::HashMap;

use rove_checker::{key, Callee, Checked, Key, SettingInfo};
use rove_library::FORMAT_SETTINGS;
use rove_reader::ast::*;

/// The settings for every call and every `{slot}` in a program.
#[derive(Debug, Default, Clone)]
pub struct Resolved {
    /// Keyed like [`Checked::calls`]: the position of the function's name.
    pub calls: HashMap<Key, Vec<Chosen>>,
    /// Keyed by the position of the value inside the `{ }`.
    pub slots: HashMap<Key, Vec<Chosen>>,
}

/// One setting, as it will be used.
#[derive(Debug, Clone, PartialEq)]
pub struct Chosen {
    pub name: String,
    pub value: Value,
    pub from: From,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A choice word like `high_first`, or a bare function name for a
    /// function setting like `<by: student_average>`.
    Word(String),
    /// Any other value, to be worked out where the call is.
    Expr(Expr),
    /// The function's default, as Rove code (`None` means "no value").
    Default(Option<String>),
}

/// Where a setting's value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    Tag,
    /// A `using` line, and the line it's on.
    Using(usize),
    Default,
}

impl Chosen {
    /// The choice word, for choice settings.
    pub fn word(&self) -> Option<&str> {
        match &self.value {
            Value::Word(word) => Some(word),
            Value::Expr(Expr { kind: ExprKind::Text(text), .. }) => Some(text),
            Value::Default(default) => default.as_deref(),
            Value::Expr(_) => None,
        }
    }

    /// The `if` that picks a choice word, if there is one.
    pub fn picks(&self) -> Option<&Expr> {
        match &self.value {
            Value::Expr(expr @ Expr { kind: ExprKind::IfValue { .. }, .. }) => Some(expr),
            _ => None,
        }
    }
}

/// The choice word this is, in a setting with choices.
pub fn choice_word(value: &Expr) -> &str {
    match &value.kind {
        ExprKind::Word(word) | ExprKind::Text(word) | ExprKind::Name(word) => word,
        _ => unreachable!("the checker makes sure choice settings are words"),
    }
}

impl Resolved {
    pub fn call(&self, k: Key) -> &[Chosen] {
        self.calls.get(&k).map_or(&[], Vec::as_slice)
    }

    pub fn slot(&self, k: Key) -> &[Chosen] {
        self.slots.get(&k).map_or(&[], Vec::as_slice)
    }
}

/// Work out the settings for every call. The program must have passed the
/// checker, which `checked` comes from.
pub fn resolve(program: &Program, checked: &Checked) -> Resolved {
    let mut resolver = Resolver { checked, active: Vec::new(), out: Resolved::default() };
    resolver.block(&program.statements);
    resolver.out
}

/// A `using` line that's in effect.
struct Active<'a> {
    /// `None` for `using text`.
    target: Option<Callee>,
    settings: &'a [Setting],
    line: usize,
}

struct Resolver<'a> {
    checked: &'a Checked,
    /// Innermost and latest last.
    active: Vec<Active<'a>>,
    out: Resolved,
}

impl<'a> Resolver<'a> {
    fn block(&mut self, statements: &'a [Stmt]) {
        let depth = self.active.len();
        for stmt in statements {
            self.statement(stmt);
        }
        self.active.truncate(depth);
    }

    fn statement(&mut self, stmt: &'a Stmt) {
        match &stmt.kind {
            StmtKind::Let { value, .. } => self.expr(value),
            StmtKind::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            StmtKind::If { condition, body, else_body } => {
                self.expr(condition);
                self.block(body);
                if let Some(else_body) = else_body {
                    self.block(else_body);
                }
            }
            StmtKind::For { items, body, .. } => {
                self.expr(items);
                self.block(body);
            }
            StmtKind::While { condition, body } => {
                self.expr(condition);
                self.block(body);
            }
            StmtKind::Section { .. } => unreachable!("sections are lowered to functions first"),
            StmtKind::Test { body, .. } => self.block(body),
            StmtKind::Expect { condition } | StmtKind::Promise { condition, .. } => self.expr(condition),
            StmtKind::TryPromises { .. } | StmtKind::Pretend { .. } => {}
            StmtKind::Type(decl) => {
                for field in &decl.fields {
                    if let Some(default) = &field.default {
                        self.expr(default);
                    }
                }
            }
            StmtKind::Match { subject, arms } => {
                self.expr(subject);
                for arm in arms {
                    if let Some(guard) = &arm.guard {
                        self.expr(guard);
                    }
                    self.block(&arm.body);
                }
            }
            StmtKind::Function(function) => {
                for param in &function.params {
                    if let Some(default) = &param.default {
                        self.expr(default);
                    }
                }
                self.block(&function.body);
            }
            StmtKind::Return { value } => {
                if let Some(value) = value {
                    self.expr(value);
                }
            }
            StmtKind::Break | StmtKind::Continue | StmtKind::Use { .. } => {}
            StmtKind::UseC { .. } | StmtKind::CFunction(_) => {}
            StmtKind::Using { settings, body, .. } => {
                for setting in settings {
                    self.expr(&setting.value);
                }
                let target = self.checked.usings.get(&key(stmt.span)).cloned().flatten();
                let active = Active { target, settings, line: stmt.span.line };
                match body {
                    Some(body) => {
                        self.active.push(active);
                        self.block(body);
                        self.active.pop();
                    }
                    // Lasts until the end of the enclosing block; `block` trims it.
                    None => self.active.push(active),
                }
            }
            StmtKind::Expr(expr) => self.expr(expr),
        }
    }

    fn expr(&mut self, expr: &'a Expr) {
        match &expr.kind {
            ExprKind::Whole(_)
            | ExprKind::Decimal(_)
            | ExprKind::Text(_)
            | ExprKind::Bool(_)
            | ExprKind::Nothing
            | ExprKind::Name(_)
            | ExprKind::Word(_) => {}
            ExprKind::TextWithSlots(parts) => {
                for part in parts {
                    if let TextPart::Slot { expr, format } = part {
                        let taken = self.slot_value(expr, format);
                        for setting in format {
                            self.expr(&setting.value);
                        }
                        let declared: Vec<SettingInfo> =
                            FORMAT_SETTINGS.iter().map(SettingInfo::from_builtin).collect();
                        let mut chosen = self.choose(None, &declared, format);
                        // A setting the call took doesn't also format its
                        // result, and a `using text` line doesn't either.
                        for setting in &mut chosen {
                            if taken.contains(&setting.name) {
                                let default = declared.iter().find(|d| d.name == setting.name);
                                setting.value = Value::Default(default.and_then(|d| d.default.clone()));
                                setting.from = From::Default;
                            }
                        }
                        self.out.slots.insert(key(expr.span), chosen);
                    }
                }
            }
            ExprKind::List(items) => items.iter().for_each(|item| self.expr(item)),
            ExprKind::Dict(entries) => entries.iter().for_each(|(k, v)| {
                self.expr(k);
                self.expr(v);
            }),
            ExprKind::Unary { operand, .. } => self.expr(operand),
            ExprKind::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::IfValue { condition, yes, no } => {
                self.expr(condition);
                self.expr(yes);
                self.expr(no);
            }
            ExprKind::Range { start, end } => {
                self.expr(start);
                self.expr(end);
            }
            ExprKind::Call { func, args } => {
                self.call(expr, func, args, &[], &[]);
            }
            ExprKind::Tagged { expr: inner, settings } => {
                for setting in settings {
                    self.expr(&setting.value);
                }
                match &inner.kind {
                    ExprKind::Call { func, args } => {
                        self.call(inner, func, args, settings, &[]);
                    }
                    _ => self.expr(inner),
                }
            }
            ExprKind::Index { target, index } => {
                self.expr(target);
                self.expr(index);
            }
            ExprKind::Field { target, .. } | ExprKind::Try(target) => self.expr(target),
            ExprKind::Named { value, .. } => self.expr(value),
            ExprKind::Lambda { params, body } => {
                for param in params {
                    if let Some(default) = &param.default {
                        self.expr(default);
                    }
                }
                self.expr(body);
            }
        }
    }

    /// The value in a `{slot}`. When it is a call that takes one of the
    /// slot's settings itself, like `round` and `digits` in
    /// `{round(x) <digits: 2>}`, that setting belongs to the call, not to
    /// the text. Gives back the names of the settings the call took.
    fn slot_value(&mut self, value: &'a Expr, format: &'a [Setting]) -> Vec<String> {
        match &value.kind {
            ExprKind::Call { func, args } => self.call(value, func, args, &[], format),
            ExprKind::Tagged { expr: inner, settings } if matches!(inner.kind, ExprKind::Call { .. }) => {
                for setting in settings {
                    self.expr(&setting.value);
                }
                match &inner.kind {
                    ExprKind::Call { func, args } => self.call(inner, func, args, settings, format),
                    _ => Vec::new(),
                }
            }
            _ => {
                self.expr(value);
                Vec::new()
            }
        }
    }

    /// `slot` holds a slot's settings when the call is the value in a
    /// `{slot}`: each one the function takes is used as if it were in the
    /// call's own tag. Gives back the names of those.
    fn call(&mut self, call: &'a Expr, func: &'a Expr, args: &'a [Expr], tag: &'a [Setting], slot: &[Setting]) -> Vec<String> {
        self.expr(func);
        for arg in args {
            self.expr(arg);
        }
        // Your own functions and built-ins (`sort(x)`), or ones from a
        // library (`robot_sim.follow(path)`).
        if !matches!(func.kind, ExprKind::Name(_) | ExprKind::Field { .. }) {
            return Vec::new();
        }
        let k = key(call.span);
        let Some(callee) = self.checked.calls.get(&k) else { return Vec::new() };
        let declared = self.checked.settings_of(callee);
        if declared.is_empty() {
            return Vec::new();
        }
        let mut tag = tag.to_vec();
        let mut taken = Vec::new();
        for setting in slot {
            let name = &setting.name.text;
            if declared.iter().any(|d| &d.name == name) && !tag.iter().any(|s| &s.name.text == name) {
                tag.push(setting.clone());
                taken.push(name.clone());
            }
        }
        let chosen = self.choose(Some(callee), &declared, &tag);
        self.out.calls.insert(k, chosen);
        taken
    }

    /// The final value of each declared setting: the tag, else the
    /// innermost `using` for this target, else the default.
    fn choose(&self, target: Option<&Callee>, declared: &[SettingInfo], tag: &[Setting]) -> Vec<Chosen> {
        declared
            .iter()
            .map(|setting| {
                if let Some(written) = tag.iter().find(|s| s.name.text == setting.name) {
                    return Chosen {
                        name: setting.name.clone(),
                        value: value_of(&written.value),
                        from: From::Tag,
                    };
                }
                let from_using = self.active.iter().rev().find_map(|active| {
                    if active.target.as_ref() != target {
                        return None;
                    }
                    let written = active.settings.iter().find(|s| s.name.text == setting.name)?;
                    Some(Chosen {
                        name: setting.name.clone(),
                        value: value_of(&written.value),
                        from: From::Using(active.line),
                    })
                });
                from_using.unwrap_or_else(|| Chosen {
                    name: setting.name.clone(),
                    value: Value::Default(setting.default.clone()),
                    from: From::Default,
                })
            })
            .collect()
    }
}

fn value_of(expr: &Expr) -> Value {
    match &expr.kind {
        ExprKind::Word(word) => Value::Word(word.clone()),
        _ => Value::Expr(expr.clone()),
    }
}

#[cfg(test)]
mod tests;
