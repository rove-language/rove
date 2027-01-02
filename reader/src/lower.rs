//! Named sections, turned into things the later stages already know.
//!
//! ```text
//! <setup>:                 a section: runs here, and again wherever
//!     load()               <setup> is written
//!
//! <keep_passing>:          a section that uses `it` is a step for a
//!     filter(it, f)        pipeline: data |> <keep_passing>
//! ```
//!
//! A section becomes a function named `<setup>` (no ordinary name has
//! brackets, so it can't clash), with `it` as its one parameter if it uses
//! `it`. Its last line, if it's a value, is what it gives back. A section
//! that doesn't use `it` also runs right where it is written.
//!
//! `using sort <method: radix> in <reports>` becomes a `using` line at the
//! top of that section.

use crate::ast::*;
use crate::error::{did_you_mean, RoveError};

/// Turn every section in `program` into a function, and what functions need
/// and promise into checks.
pub fn lower(program: &mut Program) -> Result<(), RoveError> {
    let mut sections = Vec::new();
    find_sections(&program.statements, &mut sections)?;
    let mut usings = Vec::new();
    take_section_usings(&mut program.statements, &mut usings);
    // Two lines setting the same thing for the same section can't both win.
    let mut set: Vec<(String, String, String, usize)> = Vec::new();
    for using in &usings {
        let StmtKind::Using { feature, settings, section: Some(section), .. } = &using.kind else { continue };
        for setting in settings {
            let k = (section.text.clone(), feature.text.clone(), setting.name.text.clone());
            if let Some((.., line)) = set.iter().find(|(a, b, c, _)| (a, b, c) == (&k.0, &k.1, &k.2)) {
                return Err(RoveError::new(
                    format!(
                        "{} for {} in {} is already set, on line {line}.",
                        setting.name.text, feature.text, section.text
                    ),
                    setting.name.span,
                )
                .with_fix("keep one of the two lines."));
            }
            set.push((k.0, k.1, k.2, setting.name.span.line));
        }
    }
    for using in usings.into_iter().rev() {
        let StmtKind::Using { section: Some(section), .. } = &using.kind else { unreachable!() };
        let section = section.clone();
        let Some(body) = section_body(&mut program.statements, &section.text) else {
            let names: Vec<&str> = sections.iter().map(|(n, _)| n.as_str()).collect();
            let err =
                RoveError::new(format!("I don't know a section called {}.", section.text), section.span);
            return Err(match did_you_mean(&section.text, names.iter().copied()) {
                Some(guess) => err.with_pointer(format!("did you mean {guess}?")),
                None => err.with_fix(format!(
                    "name a part of the program first, like:\n    {}:\n        ...",
                    section.text
                )),
            });
        };
        let StmtKind::Using { feature, settings, .. } = using.kind else { unreachable!() };
        body.insert(
            0,
            Stmt { kind: StmtKind::Using { feature, settings, body: None, section: None }, span: using.span },
        );
    }
    let mut steps = Vec::new();
    find_steps(&program.statements, &mut steps);
    check_steps_have_data(&program.statements, &steps)?;
    lower_block(&mut program.statements);
    crate::promises::lower(program)
}

/// The sections that use `it`: steps for a pipeline.
fn find_steps(statements: &[Stmt], out: &mut Vec<String>) {
    for stmt in statements {
        if let StmtKind::Section { name, body } = &stmt.kind {
            if body.iter().any(stmt_uses_it) {
                out.push(name.text.clone());
            }
        }
        for block in blocks(stmt) {
            find_steps(block, out);
        }
    }
}

/// `<double>` on its own line, when <double> works on `it`, has no data.
fn check_steps_have_data(statements: &[Stmt], steps: &[String]) -> Result<(), RoveError> {
    for stmt in statements {
        if let StmtKind::Expr(Expr { kind: ExprKind::Call { func, args }, span }) = &stmt.kind {
            if let ExprKind::Name(name) = &func.kind {
                if args.is_empty() && steps.contains(name) {
                    return Err(RoveError::new(
                        format!("{name} works on it, the data handed to it, so it's a step for a pipeline."),
                        *span,
                    )
                    .with_fix(format!("hand it some data, like:  items |> {name}")));
                }
            }
        }
        for block in blocks(stmt) {
            check_steps_have_data(block, steps)?;
        }
    }
    Ok(())
}

/// Every section's name and line; the same name twice is a mistake.
fn find_sections(statements: &[Stmt], out: &mut Vec<(String, usize)>) -> Result<(), RoveError> {
    for stmt in statements {
        if let StmtKind::Section { name, .. } = &stmt.kind {
            if let Some((_, line)) = out.iter().find(|(n, _)| *n == name.text) {
                return Err(RoveError::new(
                    format!("there's already a section called {}, on line {line}.", name.text),
                    name.span,
                )
                .with_fix("give each section its own name."));
            }
            out.push((name.text.clone(), name.span.line));
        }
        for block in blocks(stmt) {
            find_sections(block, out)?;
        }
    }
    Ok(())
}

/// Take out every `using ... in <section>` line, anywhere.
fn take_section_usings(statements: &mut Vec<Stmt>, out: &mut Vec<Stmt>) {
    let mut i = 0;
    while i < statements.len() {
        if matches!(statements[i].kind, StmtKind::Using { section: Some(_), .. }) {
            out.push(statements.remove(i));
            continue;
        }
        for block in blocks_mut(&mut statements[i]) {
            take_section_usings(block, out);
        }
        i += 1;
    }
}

fn section_body<'a>(statements: &'a mut [Stmt], wanted: &str) -> Option<&'a mut Vec<Stmt>> {
    for stmt in statements {
        if matches!(&stmt.kind, StmtKind::Section { name, .. } if name.text == wanted) {
            let StmtKind::Section { body, .. } = &mut stmt.kind else { unreachable!() };
            return Some(body);
        }
        for block in blocks_mut(stmt) {
            if let Some(body) = section_body(block, wanted) {
                return Some(body);
            }
        }
    }
    None
}

fn lower_block(statements: &mut Vec<Stmt>) {
    let mut i = 0;
    while i < statements.len() {
        for block in blocks_mut(&mut statements[i]) {
            lower_block(block);
        }
        // `let _ = save(x)` throws a value away on purpose. It makes no
        // name, so there can be several: each gets one nobody can write.
        if let StmtKind::Let { name, .. } = &mut statements[i].kind {
            if name.text == "_" {
                name.text = format!("_:{}", name.span.line);
            }
        }
        if let StmtKind::Section { name, body } = &statements[i].kind {
            let (name, mut body, span) = (name.clone(), body.clone(), statements[i].span);
            let takes_it = body.iter().any(stmt_uses_it);
            // The last line, if it's a value, is what the section gives back.
            if let Some(last) = body.last_mut() {
                if let StmtKind::Expr(expr) = &last.kind {
                    last.kind = StmtKind::Return { value: Some(expr.clone()) };
                }
            }
            let params = if takes_it {
                vec![Param {
                    kind: None,
                    maybe: false,
                    // A place of its own, as what's made is told apart by it.
                    name: Name { text: "it".into(), span: crate::Span::new(name.span.line, name.span.col + 1, 1) },
                    default: Some(Expr { kind: ExprKind::Nothing, span: name.span }),
                }]
            } else {
                Vec::new()
            };
            let function =
                Function { name: name.clone(), params, settings: Vec::new(), body, one_line: false, server: false };
            statements[i] = Stmt { kind: StmtKind::Function(function), span };
            if !takes_it {
                let func = Expr { kind: ExprKind::Name(name.text.clone()), span: name.span };
                let call =
                    Expr { kind: ExprKind::Call { func: Box::new(func), args: Vec::new() }, span: name.span };
                statements.insert(i + 1, Stmt { kind: StmtKind::Expr(call), span: name.span });
                i += 1;
            }
        }
        i += 1;
    }
}

/// The blocks directly inside a statement.
pub fn blocks(stmt: &Stmt) -> Vec<&Vec<Stmt>> {
    match &stmt.kind {
        StmtKind::If { body, else_body, .. } => std::iter::once(body).chain(else_body.as_ref()).collect(),
        StmtKind::For { body, .. }
        | StmtKind::While { body, .. }
        | StmtKind::Section { body, .. }
        | StmtKind::Test { body, .. } => vec![body],
        StmtKind::Function(f) => vec![&f.body],
        StmtKind::Using { body: Some(body), .. } => vec![body],
        StmtKind::Match { arms, .. } => arms.iter().map(|a| &a.body).collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn blocks_mut(stmt: &mut Stmt) -> Vec<&mut Vec<Stmt>> {
    match &mut stmt.kind {
        StmtKind::If { body, else_body, .. } => std::iter::once(body).chain(else_body.as_mut()).collect(),
        StmtKind::For { body, .. }
        | StmtKind::While { body, .. }
        | StmtKind::Section { body, .. }
        | StmtKind::Test { body, .. } => vec![body],
        StmtKind::Function(f) => vec![&mut f.body],
        StmtKind::Using { body: Some(body), .. } => vec![body],
        StmtKind::Match { arms, .. } => arms.iter_mut().map(|a| &mut a.body).collect(),
        _ => Vec::new(),
    }
}

/// Does this code read `it`? Code inside a function or section of its own
/// doesn't count: that `it` would be its own.
fn stmt_uses_it(stmt: &Stmt) -> bool {
    let in_blocks = || blocks(stmt).iter().any(|b| b.iter().any(stmt_uses_it));
    match &stmt.kind {
        StmtKind::Let { value, .. } => expr_uses_it(value),
        StmtKind::Assign { target, value, .. } => expr_uses_it(target) || expr_uses_it(value),
        StmtKind::If { condition, .. } | StmtKind::While { condition, .. } => {
            expr_uses_it(condition) || in_blocks()
        }
        StmtKind::For { items, .. } => expr_uses_it(items) || in_blocks(),
        StmtKind::Return { value } => value.as_ref().is_some_and(expr_uses_it),
        StmtKind::Using { settings, .. } => settings.iter().any(|s| expr_uses_it(&s.value)) || in_blocks(),
        StmtKind::Match { subject, arms } => {
            expr_uses_it(subject)
                || arms.iter().any(|a| a.guard.as_ref().is_some_and(expr_uses_it))
                || in_blocks()
        }
        StmtKind::Expr(expr)
        | StmtKind::Expect { condition: expr }
        | StmtKind::Promise { condition: expr, .. } => expr_uses_it(expr),
        StmtKind::Test { .. } => in_blocks(),
        StmtKind::Function(_) | StmtKind::Section { .. } => false,
        StmtKind::Type(_) | StmtKind::Use { .. } | StmtKind::Break | StmtKind::Continue => false,
        StmtKind::UseC { .. } | StmtKind::CFunction(_) | StmtKind::TryPromises { .. } | StmtKind::Pretend { .. } => false,
    }
}

fn expr_uses_it(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Name(name) => name == "it",
        ExprKind::TextWithSlots(parts) => parts.iter().any(|p| match p {
            TextPart::Slot { expr, format } => {
                expr_uses_it(expr) || format.iter().any(|s| expr_uses_it(&s.value))
            }
            TextPart::Plain(_) => false,
        }),
        ExprKind::List(items) => items.iter().any(expr_uses_it),
        ExprKind::Dict(entries) => entries.iter().any(|(k, v)| expr_uses_it(k) || expr_uses_it(v)),
        ExprKind::Unary { operand, .. } => expr_uses_it(operand),
        ExprKind::Binary { left, right, .. } => expr_uses_it(left) || expr_uses_it(right),
        ExprKind::IfValue { condition, yes, no } => {
            expr_uses_it(condition) || expr_uses_it(yes) || expr_uses_it(no)
        }
        ExprKind::Range { start, end } => expr_uses_it(start) || expr_uses_it(end),
        ExprKind::Call { func, args } => expr_uses_it(func) || args.iter().any(expr_uses_it),
        ExprKind::Index { target, index } => expr_uses_it(target) || expr_uses_it(index),
        ExprKind::Field { target, .. } | ExprKind::Try(target) => expr_uses_it(target),
        ExprKind::Tagged { expr, settings } => {
            expr_uses_it(expr) || settings.iter().any(|s| expr_uses_it(&s.value))
        }
        ExprKind::Named { value, .. } => expr_uses_it(value),
        ExprKind::Lambda { params, body } => {
            !params.iter().any(|p| p.name.text == "it") && expr_uses_it(body)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::show_program;

    fn lowered(source: &str) -> String {
        let mut program = crate::read(source).unwrap();
        lower(&mut program).unwrap();
        show_program(&program)
    }

    #[test]
    fn sections_inside_tests_are_lowered() {
        let shown = lowered("test \"t\":\n    <check>:\n        expect 1 == 1\n");
        assert_eq!(shown, "test \"t\":\n    fn <check>():\n        expect 1 == 1\n    <check>\n");
    }
}
