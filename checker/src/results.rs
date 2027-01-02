//! Failures nobody looks at.
//!
//! A function that gives back `err(...)` is saying "this didn't work". When
//! the line that called it throws that answer away, the program carries on
//! as if it had worked, and can print "saved!" when nothing was saved. So
//! throwing away the result of a call that can fail is a mistake.
//!
//! A function can fail when one of its `return` lines gives back an
//! `err(...)`, or the result of another function that can fail, or when it
//! passes one up with `?`. Values the checker can't follow (a function kept
//! in a list, say) are looked at while the program runs instead: see
//! [`Checked::result_unseen`] and `rv_heard` in the runtime.

use super::*;

/// Mark every function in the program that can give back an `err(...)`.
/// One function can fail because another does, so look until nothing
/// new is found.
pub(super) fn find_failing(statements: &[Stmt], info: &mut Checked) {
    let mut functions = Vec::new();
    all_functions(statements, &mut functions);
    loop {
        let mut found = Vec::new();
        for function in &functions {
            let k = key(function.name.span);
            if info.functions.get(&k).is_some_and(|f| !f.can_fail)
                && gives_failure(&function.body, info, &mut HashSet::new())
            {
                found.push(k);
            }
        }
        if found.is_empty() {
            return;
        }
        for k in found {
            info.functions.get_mut(&k).expect("just found").can_fail = true;
        }
    }
}

pub(super) fn all_functions<'a>(statements: &'a [Stmt], out: &mut Vec<&'a Function>) {
    for stmt in statements {
        if let StmtKind::Function(function) = &stmt.kind {
            out.push(function);
        }
        for block in rove_reader::lower::blocks(stmt) {
            all_functions(block, out);
        }
    }
}

/// Can running these lines make their function give back an `err(...)`?
/// `held`: names holding the result of a call that can fail.
fn gives_failure(statements: &[Stmt], info: &Checked, held: &mut HashSet<String>) -> bool {
    for stmt in statements {
        match &stmt.kind {
            // A function inside this one has returns of its own.
            StmtKind::Function(_) => continue,
            StmtKind::Let { name, value, .. } if can_fail(value, info) => {
                held.insert(name.text.clone());
            }
            StmtKind::Return { value: Some(value) } => {
                let value = before_promises(value);
                let holds = matches!(&value.kind, ExprKind::Name(name) if held.contains(name));
                if holds || can_fail(value, info) {
                    return true;
                }
            }
            _ => {}
        }
        if expressions(stmt).iter().any(|e| passes_up(e, info, held))
            || rove_reader::lower::blocks(stmt).iter().any(|b| gives_failure(b, info, held))
        {
            return true;
        }
    }
    false
}

/// A function with a `promises` line gives its value to the function that
/// checks them, which hands back what it got (see the reader's
/// promises.rs). This is the value itself.
pub(super) fn before_promises(value: &Expr) -> &Expr {
    match &value.kind {
        ExprKind::Call { func, args } if matches!(&func.kind, ExprKind::Name(name) if name.contains('\'')) => {
            args.first().unwrap_or(value)
        }
        _ => value,
    }
}

/// Is this a call that can give back an `err(...)`?
pub(super) fn can_fail(expr: &Expr, info: &Checked) -> bool {
    match &expr.kind {
        ExprKind::Tagged { expr, .. } => can_fail(expr, info),
        ExprKind::IfValue { yes, no, .. } => can_fail(yes, info) || can_fail(no, info),
        ExprKind::Binary { op: BinaryOp::OrElse, right, .. } => can_fail(right, info),
        ExprKind::Call { .. } => match info.calls.get(&key(expr.span)) {
            Some(Callee::Builtin(b)) => module_of(b).is_none() && matches!(b.name, "err" | "attempt"),
            Some(Callee::From { .. }) => true,
            Some(Callee::User(k)) => info.functions.get(k).is_some_and(|f| f.can_fail),
            Some(Callee::Module { unit, name }) => {
                info.imported.get(&(*unit, name.clone())).is_some_and(|f| f.can_fail)
            }
            _ => false,
        },
        _ => false,
    }
}

/// Is there a `?` in here that can pass an `err(...)` up to the caller?
fn passes_up(expr: &Expr, info: &Checked, held: &HashSet<String>) -> bool {
    if let ExprKind::Try(inner) = &expr.kind {
        if can_fail(inner, info) || matches!(&inner.kind, ExprKind::Name(name) if held.contains(name)) {
            return true;
        }
    }
    parts(expr).iter().any(|e| passes_up(e, info, held))
}

/// Does this function start tasks itself, or in a function without a name?
/// Then it waits for them before it ends.
pub fn starts_tasks(statements: &[Stmt]) -> bool {
    fn spawns(expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Call { func, .. } if matches!(&func.kind, ExprKind::Name(name) if name == "spawn") => true,
            ExprKind::Lambda { body, .. } => spawns(body),
            _ => parts(expr).into_iter().any(spawns),
        }
    }
    statements.iter().any(|stmt| match &stmt.kind {
        StmtKind::Function(_) | StmtKind::Test { .. } => false,
        _ => {
            expressions(stmt).into_iter().any(spawns)
                || rove_reader::lower::blocks(stmt).into_iter().any(|b| starts_tasks(b))
        }
    })
}

/// The expressions written straight in a statement, not in its blocks.
pub fn expressions(stmt: &Stmt) -> Vec<&Expr> {
    match &stmt.kind {
        StmtKind::Let { value, .. } => vec![value],
        StmtKind::Assign { target, value, .. } => vec![target, value],
        StmtKind::If { condition, .. } | StmtKind::While { condition, .. } | StmtKind::Expect { condition } => {
            vec![condition]
        }
        StmtKind::For { items, .. } => vec![items],
        StmtKind::Return { value } => value.iter().collect(),
        StmtKind::Match { subject, arms } => {
            std::iter::once(subject).chain(arms.iter().filter_map(|a| a.guard.as_ref())).collect()
        }
        StmtKind::Expr(expr) => vec![expr],
        _ => Vec::new(),
    }
}

/// The expressions inside an expression. A function with no name keeps
/// its `?` to itself, so what's inside one isn't listed.
pub fn parts(expr: &Expr) -> Vec<&Expr> {
    match &expr.kind {
        ExprKind::TextWithSlots(parts) => parts
            .iter()
            .filter_map(|p| match p {
                TextPart::Slot { expr, .. } => Some(expr),
                TextPart::Plain(_) => None,
            })
            .collect(),
        ExprKind::List(items) => items.iter().collect(),
        ExprKind::Dict(pairs) => pairs.iter().flat_map(|(k, v)| [k, v]).collect(),
        ExprKind::Unary { operand, .. } => vec![operand],
        ExprKind::Binary { left, right, .. } => vec![left, right],
        ExprKind::IfValue { condition, yes, no } => vec![condition, yes, no],
        ExprKind::Range { start, end } => vec![start, end],
        ExprKind::Call { func, args } => std::iter::once(&**func).chain(args).collect(),
        ExprKind::Index { target, index } => vec![target, index],
        ExprKind::Field { target, .. } => vec![target],
        ExprKind::Tagged { expr, settings } => {
            std::iter::once(&**expr).chain(settings.iter().map(|s| &s.value)).collect()
        }
        ExprKind::Named { value, .. } => vec![value],
        ExprKind::Try(inner) => vec![inner],
        _ => Vec::new(),
    }
}

/// Every line that throws away a result that can be an `err(...)`.
pub(super) fn thrown_away(statements: &[Stmt], info: &Checked, out: &mut Vec<RoveError>) {
    for stmt in statements {
        if let StmtKind::Expr(expr) = &stmt.kind {
            if can_fail(expr, info) {
                out.push(nobody_looks(expr, info));
            }
        }
        for block in rove_reader::lower::blocks(stmt) {
            thrown_away(block, info, out);
        }
    }
}

fn nobody_looks(expr: &Expr, info: &Checked) -> RoveError {
    let expr = match &expr.kind {
        ExprKind::Tagged { expr, .. } => expr,
        _ => expr,
    };
    let name = called(expr);
    // The part after the last dot is where the call is.
    let last = name.rsplit('.').next().unwrap_or(&name);
    let at = Span::new(expr.span.line, expr.span.col, last.chars().count());
    if let Some(Callee::Builtin(b)) = info.calls.get(&key(expr.span)) {
        if b.name == "err" {
            return error("err(...) on its own does nothing: no one gets to see this failure.", at)
                .with_fix("to say that the function failed, give it back:\n    return err(...)");
        }
    }
    if name.starts_with('<') {
        return error(
            format!("the last line of {name} can fail, but nothing looks at whether it worked."),
            at,
        )
        .with_fix("in that section, use match on it, with a case for err(why).\nTo ignore a failure on purpose, write: let _ = ...");
    }
    error(format!("{name} can fail, but nothing looks at whether it worked."), at).with_fix(format!(
        "say what happens each way:\n    match {name}(...):\n        ok(value) => ...\n        err(why) => ...\n\
         or pass a failure on with ?:  {name}(...)?\n\
         or ignore it on purpose:  let _ = {name}(...)"
    ))
}

/// The name a call is written with, like `save` or `files.read`.
pub(super) fn called(call: &Expr) -> String {
    match &call.kind {
        ExprKind::Tagged { expr, .. } => called(expr),
        ExprKind::Call { func, .. } => match &func.kind {
            ExprKind::Name(name) => name.clone(),
            ExprKind::Field { target, name } => match &target.kind {
                ExprKind::Name(module) => format!("{module}.{}", name.text),
                _ => name.text.clone(),
            },
            _ => "this".into(),
        },
        _ => "this".into(),
    }
}

/// A test that never checks anything passes whatever the code does.
pub(super) fn expects_something(body: &[Stmt]) -> bool {
    body.iter().any(|stmt| {
        matches!(stmt.kind, StmtKind::Expect { .. })
            || rove_reader::lower::blocks(stmt).iter().any(|b| expects_something(b))
    })
}

impl Checked {
    /// Is this a `map(...)`, whose list may hold an `err(...)` for each item?
    pub fn maps(&self, expr: &Expr) -> bool {
        let callee = self.calls.get(&key(expr.span));
        matches!(callee, Some(Callee::Builtin(b)) if module_of(b).is_none() && b.name == "map")
    }

    /// Could this line, a call on its own, throw away an `err(...)` that
    /// the checker couldn't know about? Then it's looked at while running.
    pub fn result_unseen(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Tagged { expr, .. } => self.result_unseen(expr),
            ExprKind::Call { func, .. } => match self.calls.get(&key(expr.span)) {
                Some(Callee::User(_) | Callee::Module { .. }) => true,
                Some(_) => false,
                None => match &func.kind {
                    ExprKind::Field { name, .. } => !LIST_METHODS
                        .iter()
                        .chain(TEXT_METHODS)
                        .chain(DICT_METHODS)
                        .any(|m| m.name == name.text),
                    _ => true,
                },
            },
            _ => false,
        }
    }
}
