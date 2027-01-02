//! Values that may be nothing, used as if they were always there.
//!
//! A function that looks something up often gives back `nothing` when it
//! isn't there. Reading `row.name` then stops the program, for the one
//! visitor who asked for a page that's gone. So when a name holds what such
//! a function gave back, and no line compares it with `nothing`, `rove
//! check` shows a note at the first place a part of it is read.
//!
//! Only names nothing ever checks are pointed out. Whether a check comes
//! before every use isn't worked out, so a note is never about a value that
//! was looked at.

use super::results::{all_functions, called, expressions, parts};
use super::*;

/// Mark every function that can give back `nothing` where it could have
/// given back something. One can because another does, so look until nothing
/// new is found.
pub(super) fn find_missing(statements: &[Stmt], info: &mut Checked) {
    let mut functions = Vec::new();
    all_functions(statements, &mut functions);
    loop {
        let mut found = Vec::new();
        for function in &functions {
            let k = key(function.name.span);
            if info.functions.get(&k).is_some_and(|f| !f.can_be_nothing) && gives_nothing(&function.body, info) {
                found.push(k);
            }
        }
        if found.is_empty() {
            return;
        }
        for k in found {
            info.functions.get_mut(&k).expect("just found").can_be_nothing = true;
        }
    }
}

fn gives_nothing(statements: &[Stmt], info: &Checked) -> bool {
    statements.iter().any(|stmt| match &stmt.kind {
        StmtKind::Function(_) => false,
        StmtKind::Return { value: Some(value) } => can_be_nothing(value, info),
        _ => rove_reader::lower::blocks(stmt).iter().any(|b| gives_nothing(b, info)),
    })
}

/// Is this `nothing`, or a call that can give it back?
pub(super) fn can_be_nothing(expr: &Expr, info: &Checked) -> bool {
    match &expr.kind {
        ExprKind::Nothing => true,
        ExprKind::Tagged { expr, .. } => can_be_nothing(expr, info),
        ExprKind::IfValue { yes, no, .. } => can_be_nothing(yes, info) || can_be_nothing(no, info),
        ExprKind::Binary { op: BinaryOp::OrElse, right, .. } => can_be_nothing(right, info),
        ExprKind::Call { .. } => match info.calls.get(&key(expr.span)) {
            Some(Callee::User(k)) => info.functions.get(k).is_some_and(|f| f.can_be_nothing),
            Some(Callee::Module { unit, name }) => {
                info.imported.get(&(*unit, name.clone())).is_some_and(|f| f.can_be_nothing)
            }
            _ => false,
        },
        _ => false,
    }
}

/// A note for each name that may be nothing and is never checked.
pub(super) fn never_checked(statements: &[Stmt], info: &Checked, notes: &mut Vec<RoveError>) {
    block(statements, statements, info, notes);
    let mut functions = Vec::new();
    all_functions(statements, &mut functions);
    for function in functions {
        block(&function.body, &function.body, info, notes);
    }
}

/// `whole`: all the lines that can see the names made in `statements`.
fn block(statements: &[Stmt], whole: &[Stmt], info: &Checked, notes: &mut Vec<RoveError>) {
    for stmt in statements {
        match &stmt.kind {
            // Looked at by itself. A test that stops has failed, as it should.
            StmtKind::Function(_) | StmtKind::Test { .. } => continue,
            StmtKind::Let { name, value, .. }
                if !matches!(value.kind, ExprKind::Nothing) && can_be_nothing(value, info) =>
            {
                let mut seen = Seen { name: &name.text, checked: false, read: None };
                seen.statements(whole);
                if let (false, Some(at)) = (seen.checked, seen.read) {
                    notes.push(note(&name.text, value, at));
                }
            }
            _ => {}
        }
        for inside in rove_reader::lower::blocks(stmt) {
            block(inside, whole, info, notes);
        }
    }
}

fn note(name: &str, value: &Expr, at: Span) -> RoveError {
    let from = called(value);
    let because = if from == "this" { "nothing here checks".into() } else { format!("{from} can give that back, and nothing here checks") };
    let mut note = error(format!("{name} may be nothing: {because}."), at).with_fix(format!(
        "check first:\n    if {name} == nothing:\n        return ...\nor, when it has to be there:\n    let {name} = ... or else stop(\"why it should be there\")"
    ));
    note.when = rove_reader::error::When::Note;
    note
}

/// What the lines do with one name.
struct Seen<'a> {
    name: &'a str,
    /// Something asks whether it's there.
    checked: bool,
    /// The first place a part of it is read.
    read: Option<Span>,
}

impl Seen<'_> {
    fn is_it(&self, expr: &Expr) -> bool {
        matches!(&expr.kind, ExprKind::Name(name) if name == self.name)
    }

    /// A question that's only the name, like `if row:`.
    fn asks(&mut self, expr: &Expr) {
        self.checked |= self.is_it(expr);
    }

    fn statements(&mut self, statements: &[Stmt]) {
        for stmt in statements {
            match &stmt.kind {
                StmtKind::If { condition, .. } | StmtKind::While { condition, .. } => self.asks(condition),
                StmtKind::Match { subject, .. } => self.asks(subject),
                // A new value later: it isn't followed any further.
                StmtKind::Assign { target, .. } => self.asks(target),
                _ => {}
            }
            for expr in expressions(stmt) {
                self.expr(expr);
            }
            for block in rove_reader::lower::blocks(stmt) {
                self.statements(block);
            }
        }
    }

    fn expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Binary { op, left, right } => {
                if !matches!(
                    op,
                    BinaryOp::Add | BinaryOp::Subtract | BinaryOp::Multiply | BinaryOp::Divide | BinaryOp::Remainder
                ) {
                    self.asks(left);
                    self.asks(right);
                }
            }
            ExprKind::Unary { operand, .. } => self.asks(operand),
            ExprKind::IfValue { condition, .. } => self.asks(condition),
            ExprKind::Try(inner) => self.asks(inner),
            // kind(row) looks at what it is.
            ExprKind::Call { func, args } if matches!(&func.kind, ExprKind::Name(name) if name == "kind") => {
                args.iter().for_each(|a| self.asks(a));
            }
            ExprKind::Field { target, name } if self.is_it(target) && self.read.is_none() => {
                self.read = Some(name.span);
            }
            ExprKind::Index { target, .. } if self.is_it(target) && self.read.is_none() => {
                self.read = Some(target.span);
            }
            ExprKind::Lambda { body, .. } => self.expr(body),
            _ => {}
        }
        for part in parts(expr) {
            self.expr(part);
        }
    }
}
