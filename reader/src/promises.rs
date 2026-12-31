//! What functions need and promise, turned into checks.
//!
//! ```text
//! fn mean(marks):
//!     needs marks.length > 0          true when it's called, or it stops
//!     promises result != nothing       true of what it gives back
//!     return sum(marks) / marks.length
//! ```
//!
//! The promises move into a function of their own, next to this one and
//! named `mean's promises` (no ordinary name has a space, so it can't
//! clash). Every value `mean` gives back goes through it:
//!
//! ```text
//! fn mean(marks):
//!     needs marks.length > 0
//!     return mean's promises((sum(marks) / marks.length), marks)
//! fn mean's promises(given, marks):
//!     var result = given
//!     match given:
//!         err(_) => return given      an error isn't held to the promises
//!         ok(value) => result = value
//!         _ =>
//!     promises result != nothing
//!     return given
//! ```
//!
//! That way a promise can only talk about the parameters and `result`, not
//! about names made inside the function. `a and b` is checked as two
//! promises, so a report can say which one was broken.
//!
//! A test with values nobody chose becomes a function that takes them, named
//! `"order doesn't matter"`, quotes and all, which is tried the same way:
//!
//! ```text
//! test "order doesn't matter" for any a, b:
//!     expect bigger(a, b) == bigger(b, a)
//! ```

use crate::ast::*;
use crate::error::RoveError;
use crate::lower::{blocks, blocks_mut};
use crate::span::Span;

pub fn lower(program: &mut Program) -> Result<(), RoveError> {
    for stmt in &mut program.statements {
        let StmtKind::Test { name, params, body } = &mut stmt.kind else { continue };
        if !params.is_empty() {
            no_pretending(body)?;
            let name = Name { text: format!("\"{name}\""), span: stmt.span };
            let (params, body) = (std::mem::take(params), std::mem::take(body));
            stmt.kind = StmtKind::Function(Function {
                name,
                params,
                settings: Vec::new(),
                body,
                one_line: false,
                server: false,
            });
        }
    }
    only_in_functions(&program.statements)?;
    let mut tries = Vec::new();
    for stmt in &program.statements {
        let StmtKind::Function(f) = &stmt.kind else { continue };
        let rule = f.is_rule();
        if let (true, Some(promise)) =
            (rule, f.body.iter().find(|s| matches!(s.kind, StmtKind::Promise { needs: false, .. })))
        {
            return Err(RoveError::new("a test expects things, and a function promises them.", promise.span)
                .with_fix("write expect here."));
        }
        let first = f.body.iter().find(|s| is_promise(s)).map(|s| s.span).or(rule.then_some(stmt.span));
        if let Some(span) = first {
            tries.push(Stmt {
                kind: StmtKind::TryPromises {
                    function: f.name.clone(),
                    params: f.params.iter().map(|p| if rule { p.said() } else { p.name.text.clone() }).collect(),
                    promises: rule || f.body.iter().any(|s| matches!(s.kind, StmtKind::Promise { needs: false, .. })),
                },
                span,
            });
        }
    }
    lower_block(&mut program.statements)?;
    program.statements.append(&mut tries);
    Ok(())
}

/// Values nobody chose only go to code that works things out, so there's
/// nothing to stand in for.
fn no_pretending(body: &[Stmt]) -> Result<(), RoveError> {
    for stmt in body {
        if matches!(stmt.kind, StmtKind::Pretend { .. }) {
            return Err(RoveError::new("pretend doesn't work in a test for any values.", stmt.span)
                .with_fix("use it in a test with values of your own, without for any."));
        }
        for block in blocks(stmt) {
            no_pretending(block)?;
        }
    }
    Ok(())
}

fn is_promise(stmt: &Stmt) -> bool {
    matches!(stmt.kind, StmtKind::Promise { .. })
}

fn word(needs: bool) -> &'static str {
    if needs {
        "needs"
    } else {
        "promises"
    }
}

/// `needs` and `promises` come first in a function, and nowhere else.
fn only_in_functions(statements: &[Stmt]) -> Result<(), RoveError> {
    for stmt in statements {
        if let StmtKind::Promise { needs, .. } = &stmt.kind {
            return Err(RoveError::new(
                format!("{} goes at the top of a function, before its other lines.", word(*needs)),
                stmt.span,
            )
            .with_fix(
                "like this:\n    fn mean(marks):\n        needs marks.length > 0\n        return sum(marks) / marks.length",
            ));
        }
        if let StmtKind::Test { params, .. } = &stmt.kind {
            if !params.is_empty() {
                return Err(RoveError::new("a test for any values goes at the top level of the file.", stmt.span)
                    .with_fix("move it out of what it's in, to the left edge of the file."));
            }
        }
        for block in blocks(stmt) {
            // A section became a function too, but isn't called like one.
            let ordinary = matches!(&stmt.kind, StmtKind::Function(f) if !f.name.text.starts_with('<'));
            let skip = if ordinary { block.iter().take_while(|s| is_promise(s)).count() } else { 0 };
            only_in_functions(&block[skip..])?;
        }
    }
    Ok(())
}

fn lower_block(statements: &mut Vec<Stmt>) -> Result<(), RoveError> {
    let mut i = 0;
    while i < statements.len() {
        for block in blocks_mut(&mut statements[i]) {
            lower_block(block)?;
        }
        let span = statements[i].span;
        if let StmtKind::Function(f) = &mut statements[i].kind {
            if let Some(checks) = lower_function(f)? {
                statements.insert(i + 1, Stmt { kind: StmtKind::Function(checks), span });
                i += 1;
            }
        }
        i += 1;
    }
    Ok(())
}

/// Leaves the `needs` lines in the function, and gives back the function
/// that checks its promises, if it makes any.
fn lower_function(f: &mut Function) -> Result<Option<Function>, RoveError> {
    let count = f.body.iter().take_while(|s| is_promise(s)).count();
    if count == 0 {
        return Ok(None);
    }
    let mut needs = Vec::new();
    let mut promises = Vec::new();
    for stmt in f.body.drain(..count) {
        let StmtKind::Promise { needs: is_needs, condition, .. } = stmt.kind else { unreachable!() };
        let mut parts = Vec::new();
        each_part(condition, &mut parts);
        let list = if is_needs { &mut needs } else { &mut promises };
        for condition in parts {
            let kind = StmtKind::Promise { needs: is_needs, function: f.name.text.clone(), condition };
            list.push(Stmt { kind, span: stmt.span });
        }
    }
    let Some(at) = promises.first().map(|s| s.span) else {
        f.body.splice(0..0, needs);
        return Ok(None);
    };
    if let Some(param) = f.params.iter().find(|p| p.name.text == "result") {
        return Err(RoveError::new(
            "in a function with promises, result is the value it gives back, so a parameter can't be called result.",
            param.name.span,
        )
        .with_fix("give the parameter another name."));
    }
    for param in &f.params {
        keeps_its_value(&f.body, &param.name.text)?;
    }

    // Names Rove adds need a position of their own: they get the letters of
    // the first `promises`, where nothing else starts.
    let place = |n: usize| Span::new(at.line, at.col + n, 1);
    let checks_name = Name { text: format!("{}'s promises", f.name.text), span: at };
    let name = |text: &str, n: usize| Name { text: text.to_string(), span: place(n) };
    let read = |text: &str| Expr { kind: ExprKind::Name(text.to_string()), span: at };

    through_checks(&mut f.body, &checks_name.text, &f.params);
    // Reaching the end gives back nothing, which has to keep the promises too.
    if !matches!(f.body.last().map(|s| &s.kind), Some(StmtKind::Return { .. })) {
        let nothing = Expr { kind: ExprKind::Nothing, span: at };
        let call = checks_call(&checks_name.text, nothing, &f.params, place(1));
        f.body.push(Stmt { kind: StmtKind::Return { value: Some(call) }, span: place(1) });
    }
    f.body.splice(0..0, needs);

    let give_back = || Stmt { kind: StmtKind::Return { value: Some(read("given")) }, span: at };
    let result_of = |type_name: &str, inner: Pattern, n: usize| Pattern {
        kind: PatternKind::Record {
            module: None,
            type_name: name(type_name, n),
            fields: vec![(name("value", n), inner)],
        },
        span: place(n),
    };
    let anything = |n: usize| Pattern { kind: PatternKind::Anything, span: place(n) };
    let mut body = vec![
        Stmt {
            kind: StmtKind::Let { name: name("result", 2), value: read("given"), can_change: true, kind: None, maybe: false },
            span: at,
        },
        Stmt {
            kind: StmtKind::Match {
                subject: read("given"),
                arms: vec![
                    MatchArm { pattern: result_of("err", anything(3), 3), guard: None, body: vec![give_back()] },
                    MatchArm {
                        pattern: result_of(
                            "ok",
                            Pattern { kind: PatternKind::Bind(name("value", 4)), span: place(4) },
                            4,
                        ),
                        guard: None,
                        body: vec![Stmt {
                            kind: StmtKind::Assign {
                                target: read("result"),
                                op: AssignOp::Set,
                                value: read("value"),
                            },
                            span: at,
                        }],
                    },
                    MatchArm {
                        pattern: anything(5),
                        guard: None,
                        body: Vec::new(),
                    },
                ],
            },
            span: at,
        },
    ];
    body.append(&mut promises);
    body.push(give_back());
    let mut params = vec![Param { name: name("given", 6), kind: None, maybe: false, default: None }];
    params.extend(f.params.iter().map(|p| Param { name: p.name.clone(), kind: None, maybe: false, default: None }));
    Ok(Some(Function { name: checks_name, params, settings: Vec::new(), body, one_line: false, server: false }))
}

/// `a and b` is two things to check.
fn each_part(condition: Expr, out: &mut Vec<Expr>) {
    match condition.kind {
        ExprKind::Binary { op: BinaryOp::And, left, right } => {
            each_part(*left, out);
            each_part(*right, out);
        }
        _ => out.push(condition),
    }
}

/// `return x` becomes `return f's promises(x, a, b)`.
fn through_checks(statements: &mut [Stmt], checks: &str, params: &[Param]) {
    for stmt in statements {
        if matches!(stmt.kind, StmtKind::Function(_)) {
            continue; // its returns are its own
        }
        let span = stmt.span;
        if let StmtKind::Return { value } = &mut stmt.kind {
            let given = value.take().unwrap_or(Expr { kind: ExprKind::Nothing, span });
            *value = Some(checks_call(checks, given, params, span));
        }
        for block in blocks_mut(stmt) {
            through_checks(block, checks, params);
        }
    }
}

fn checks_call(checks: &str, given: Expr, params: &[Param], span: Span) -> Expr {
    let func = Expr { kind: ExprKind::Name(checks.to_string()), span };
    let mut args = vec![given];
    args.extend(params.iter().map(|p| Expr { kind: ExprKind::Name(p.name.text.clone()), span }));
    Expr { kind: ExprKind::Call { func: Box::new(func), args }, span }
}

/// A promise talks about the values the function was given, so its
/// parameters keep them: no `x = ...`, and no other x.
fn keeps_its_value(statements: &[Stmt], param: &str) -> Result<(), RoveError> {
    let changed = |span: Span| {
        RoveError::new(
            format!("this function makes promises about the values it's given, so {param} has to keep its value."),
            span,
        )
        .with_fix(format!("use a new name for the new value, like new_{param}."))
    };
    for stmt in statements {
        match &stmt.kind {
            StmtKind::Assign { target: Expr { kind: ExprKind::Name(name), span }, .. } if name == param => {
                return Err(changed(*span));
            }
            StmtKind::Let { name, .. } | StmtKind::For { name, .. } if name.text == param => {
                return Err(changed(name.span));
            }
            StmtKind::Match { arms, .. } => {
                for arm in arms {
                    if let Some(name) = arm.pattern.names().into_iter().find(|n| n.text == param) {
                        return Err(changed(name.span));
                    }
                }
            }
            StmtKind::Function(f) if f.name.text == param => return Err(changed(f.name.span)),
            // A function inside with a parameter of that name has its own.
            StmtKind::Function(f) if f.params.iter().any(|p| p.name.text == param) => continue,
            _ => {}
        }
        for block in blocks(stmt) {
            keeps_its_value(block, param)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::show::show_program;

    fn lowered(source: &str) -> Result<String, String> {
        let mut program = crate::read(source).map_err(|e| e.message)?;
        crate::lower::lower(&mut program).map_err(|e| e.message)?;
        Ok(show_program(&program))
    }

    #[test]
    fn every_way_out_goes_through_the_promises() {
        let shown = lowered("fn f(x):\n    needs x > 0 and x < 9\n    promises result > x\n    if x == 1:\n        return 2\n").unwrap();
        assert!(shown.contains("needs x > 0\n    needs x < 9\n"), "{shown}");
        assert!(shown.contains("return f's promises(2, x)"), "{shown}");
        assert!(shown.contains("return f's promises(nothing, x)"), "{shown}");
        assert!(shown.ends_with("try f's promises\n"), "{shown}");
    }

    #[test]
    fn only_at_the_top_of_a_function() {
        assert!(lowered("needs 1 > 0\n").unwrap_err().contains("at the top of a function"));
        assert!(lowered("fn f(x):\n    print(x)\n    promises result > 0\n").is_err());
        assert!(lowered("fn f(x):\n    promises result > x\n    x = 5\n    return x\n").unwrap_err().contains("keep its value"));
    }

    #[test]
    fn both_words_are_still_names() {
        let source = "let needs = [1]\nvar promises = needs[0]\npromises = 2\nneeds.add(3)\n";
        assert_eq!(lowered(source).unwrap(), source);
    }
}
