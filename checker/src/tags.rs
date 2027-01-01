//! Checking a settings tag against the settings a function declares.
//!
//! This is what makes `sort(x) <order: hihg_first>` on line 50 an error
//! before line 1 runs.

use rove_reader::ast::{ExprKind, Setting};
use rove_reader::error::did_you_mean;
use rove_reader::{RoveError, Span};

use crate::info::{Kind, SettingInfo};
use crate::scope::MadeWith;
use crate::types::Ty;
use crate::{CheckResult, Checker};

impl Checker {
    pub(crate) fn check_tag(
        &mut self,
        owner: &str,
        declared: &[SettingInfo],
        settings: &[Setting],
    ) -> CheckResult<()> {
        for setting in settings {
            let name = &setting.name;
            let Some(info) = declared.iter().find(|d| d.name == name.text) else {
                return Err(unknown_setting(owner, declared, &name.text, name.span));
            };
            self.setting_value(owner, info, setting)?;
        }
        Ok(())
    }

    fn setting_value(&mut self, owner: &str, info: &SettingInfo, setting: &Setting) -> CheckResult<()> {
        let value = &setting.value;
        let name = &info.name;
        match &info.kind {
            Kind::Choice(_) if matches!(value.kind, ExprKind::Name(_)) => Err(needs_choice(info, value.span)),
            Kind::Choice(_) => self.choice_value(owner, info, value),
            Kind::Number => self.value_of_type(value, Ty::Number, || {
                format!("the {name} setting needs a number, like <{name}: 30>.")
            }),
            Kind::Count => {
                let needs = || {
                    format!("the {name} setting needs a whole number that is 0 or more, like <{name}: 2>.")
                };
                if let Some(n) = number_literal(value) {
                    if n < 0.0 || n.fract() != 0.0 {
                        return Err(RoveError::new(needs(), value.span));
                    }
                }
                self.value_of_type(value, Ty::Number, needs)
            }
            Kind::Text => self.value_of_type(value, Ty::Text, || {
                format!("the {name} setting needs text in quotes, like <{name}: \"hello\">.")
            }),
            Kind::Function => {
                let needs = || format!("the {name} setting needs a function, like <{name}: fn(x) = x * 2>.");
                if let ExprKind::Word(word) = &value.kind {
                    // A bare word here names a function, like <by: student_average>.
                    let ty = match self.scopes.find(word) {
                        Some(entry) if entry.made_with == MadeWith::Settings => Ty::Unknown,
                        Some(entry) => entry.ty,
                        None if rove_library::builtin(word).is_some() => Ty::Function,
                        None => return Err(self.unknown_name(word, value.span, false)),
                    };
                    if ty.is_known() && ty != Ty::Function {
                        return Err(RoveError::new(needs(), value.span));
                    }
                } else {
                    self.value_of_type(value, Ty::Function, needs)?;
                }
                self.takes_one_item(value, &format!("{owner} gives the {name} function one item at a time"))
            }
        }
    }

    /// One of the setting's words, or an `if` that picks one.
    fn choice_value(&mut self, owner: &str, info: &SettingInfo, value: &rove_reader::ast::Expr) -> CheckResult<()> {
        let Kind::Choice(choices) = &info.kind else { return Ok(()) };
        let name = &info.name;
        if let ExprKind::IfValue { condition, yes, no } = &value.kind {
            self.expr(condition)?;
            self.choice_value(owner, info, yes)?;
            return self.choice_value(owner, info, no);
        }
        let word = match &value.kind {
            ExprKind::Word(word) | ExprKind::Text(word) | ExprKind::Name(word) => word,
            _ => {
                return Err(needs_choice(info, value.span))
            }
        };
        if !choices.contains(word) {
            let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
            let span = Span::new(value.span.line, value.span.col, word.chars().count());
            let mut err = RoveError::new(
                format!("\"{word}\" isn't {article} {name} that {owner} knows."),
                span,
            )
            .with_fix(format!("choices for {name}: {}", list_choices(info)));
            if let Some(guess) = did_you_mean(word, choices.iter().map(String::as_str)) {
                err = err.with_pointer(format!("did you mean \"{guess}\"?"));
            }
            return Err(err);
        }
        Ok(())
    }

    fn value_of_type(
        &mut self,
        value: &rove_reader::ast::Expr,
        wanted: Ty,
        message: impl Fn() -> String,
    ) -> CheckResult<()> {
        // A lone name like `sep` in <with: sep> reads as a word; here it
        // means the value with that name.
        let ty = match &value.kind {
            ExprKind::Word(word) => self.name(word, value.span)?,
            _ => self.expr(value)?,
        };
        if ty.is_known() && ty != wanted {
            return Err(RoveError::new(message(), value.span));
        }
        Ok(())
    }
}

/// The number written, for a plain number like `2` or `-3`.
fn number_literal(value: &rove_reader::ast::Expr) -> Option<f64> {
    match &value.kind {
        ExprKind::Whole(n) => Some(*n as f64),
        ExprKind::Decimal(n) => Some(*n),
        ExprKind::Unary { op: rove_reader::ast::UnaryOp::Negative, operand } => {
            number_literal(operand).map(|n| -n)
        }
        _ => None,
    }
}

fn unknown_setting(owner: &str, declared: &[SettingInfo], name: &str, span: Span) -> RoveError {
    if declared.is_empty() {
        let mut fix = "remove this tag.".to_string();
        if ["digits", "width", "align", "commas"].contains(&name) {
            fix = format!(
                "to change how a value looks, put it inside text,\nlike \"{{{owner}(...) <{name}: ...>}}\""
            );
        }
        return RoveError::new(format!("{owner} doesn't have any settings."), span).with_fix(fix);
    }
    let names: Vec<&str> = declared.iter().map(|d| d.name.as_str()).collect();
    let mut err = RoveError::new(format!("{owner} doesn't have a setting called \"{name}\"."), span)
        .with_fix(format!("the settings {owner} has are: {}", names.join(", ")));
    if let Some(guess) = did_you_mean(name, names) {
        err = err.with_pointer(format!("did you mean \"{guess}\"?"));
    }
    err
}

/// `low_first (default), high_first`
fn list_choices(info: &SettingInfo) -> String {
    let shown: Vec<String> = info
        .choices()
        .iter()
        .map(|c| if info.default.as_deref() == Some(c) { format!("{c} (default)") } else { c.clone() })
        .collect();
    shown.join(", ")
}

fn needs_choice(info: &SettingInfo, span: Span) -> RoveError {
    let (name, Kind::Choice(choices)) = (&info.name, &info.kind) else { unreachable!("only for settings with choices") };
    RoveError::new(format!("the {name} setting needs one of its choice words, like <{name}: {}>.", choices[0]), span)
        .with_fix(format!("choices for {name}: {}", list_choices(info)))
}
