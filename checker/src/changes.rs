//! Giving something made with `let` to a function that changes it.
//!
//! What a `let` name holds never changes, and a function that changes what
//! it was given finds that out while the program runs, on the one line that
//! does it, far from the `let`. For functions the checker can follow, the
//! call is a mistake before anything runs when the function always changes
//! the value, and a note from `rove check` when it only sometimes does.
//!
//! A function changes a value it's given when it stores into it (`p.x = 1`,
//! `p[0] = 1`), uses an action that changes it (`p.items.add(1)`), or hands
//! it to another function that changes it. What it does with a copy (`var
//! mine = p`) or inside a function of its own isn't counted.

use super::*;
use crate::results::{all_functions, expressions, parts};

/// Something made with `let`, given to a function: looked at once every
/// function's changes are known.
pub(super) struct Given {
    pub callee: Callee,
    /// Which value it is, counting from 0.
    pub index: usize,
    /// The function as it's written at the call, like `pay.charge`.
    pub called: String,
    pub name: String,
    pub at: Span,
}

/// Work out which of its values every function in the program changes. One
/// function can because another does, so look until nothing new is found.
pub(super) fn find_changes(statements: &[Stmt], checker: &mut Checker) {
    let mut functions = Vec::new();
    all_functions(statements, &mut functions);
    // The values that still are what the caller gave, by name.
    let given: Vec<(Key, Names)> = functions
        .iter()
        .map(|f| {
            let mut remade = HashSet::new();
            names_made(&f.body, &mut remade);
            let names = f.params.iter().enumerate().map(|(i, p)| (p.name.text.as_str(), i));
            (key(f.name.span), names.filter(|(name, _)| !remade.contains(name)).collect())
        })
        .collect();
    loop {
        let mut again = false;
        for (function, (k, given)) in functions.iter().zip(&given) {
            let mut walk = Walk { checker, found: HashMap::new() };
            walk.block(&function.body, given, true);
            let found = walk.found;
            if let Some(info) = checker.info.functions.get_mut(k) {
                if found != info.changes {
                    info.changes = found;
                    again = true;
                }
            }
        }
        if !again {
            return;
        }
    }
}

/// Every name these lines make, or give a whole new value.
pub(super) fn names_made<'a>(statements: &'a [Stmt], out: &mut HashSet<&'a str>) {
    for stmt in statements {
        match &stmt.kind {
            StmtKind::Let { name, .. } | StmtKind::For { name, .. } => {
                out.insert(&name.text);
            }
            StmtKind::Function(f) => {
                out.insert(&f.name.text);
                continue;
            }
            StmtKind::Assign { target: Expr { kind: ExprKind::Name(name), .. }, .. } => {
                out.insert(name);
            }
            StmtKind::Match { arms, .. } => {
                out.extend(arms.iter().flat_map(|a| a.pattern.names()).map(|n| n.text.as_str()));
            }
            _ => {}
        }
        for block in rove_reader::lower::blocks(stmt) {
            names_made(block, out);
        }
    }
}

/// What one function does with the values it's given.
struct Walk<'a> {
    checker: &'a Checker,
    /// Each value it changes, and whether it always does.
    found: HashMap<usize, bool>,
}

/// The names that are a given value, or a part of one, and which.
type Names<'a> = HashMap<&'a str, usize>;

/// Which given value `expr` is, or is a part of, like `p` for `p.items[0]`.
fn part_of(expr: &Expr, given: &Names) -> Option<usize> {
    match &expr.kind {
        ExprKind::Name(name) => given.get(name.as_str()).copied(),
        ExprKind::Index { target, .. } | ExprKind::Field { target, .. } => part_of(target, given),
        _ => None,
    }
}

impl Walk<'_> {
    fn changed(&mut self, value: Option<usize>, always: bool) {
        if let Some(i) = value {
            *self.found.entry(i).or_default() |= always;
        }
    }

    /// `always`: these lines run every time the function does.
    fn block(&mut self, statements: &[Stmt], given: &Names, mut always: bool) {
        for stmt in statements {
            if matches!(stmt.kind, StmtKind::Function(_)) {
                continue;
            }
            for expr in expressions(stmt) {
                self.expr(expr, given, always);
            }
            if let StmtKind::Assign { target, .. } = &stmt.kind {
                if let ExprKind::Index { target, .. } | ExprKind::Field { target, .. } = &target.kind {
                    self.changed(part_of(target, given), always);
                }
            }
            let mut inside = given.clone();
            if let StmtKind::For { name, items, .. } = &stmt.kind {
                // Each item of a list that was given is a part of it.
                if let Some(i) = part_of(items, given) {
                    inside.insert(&name.text, i);
                }
            }
            for block in rove_reader::lower::blocks(stmt) {
                self.block(block, &inside, false);
            }
            // What comes after a line that can leave may never run.
            always = always && !can_leave(stmt);
        }
    }

    fn expr(&mut self, expr: &Expr, given: &Names, always: bool) {
        if let ExprKind::Binary { op: BinaryOp::And | BinaryOp::Or | BinaryOp::OrElse, left, right } = &expr.kind {
            self.expr(left, given, always);
            self.expr(right, given, false);
            return;
        }
        if let ExprKind::IfValue { condition, yes, no } = &expr.kind {
            self.expr(condition, given, always);
            self.expr(yes, given, false);
            self.expr(no, given, false);
            return;
        }
        for part in parts(expr) {
            self.expr(part, given, always);
        }
        let ExprKind::Call { func, args } = &expr.kind else { return };
        match self.checker.info.calls.get(&key(expr.span)) {
            Some(callee @ (Callee::User(_) | Callee::Module { .. })) => {
                let checker = self.checker;
                let slots = checker.info.slots(callee, args);
                for (i, sure) in checker.info.changes(callee) {
                    let arg = slots.iter().position(|s| s == i).map(|at| without_name(&args[at]));
                    self.changed(arg.and_then(|a| part_of(a, given)), always && *sure);
                }
            }
            Some(_) => {}
            None => {
                if let ExprKind::Field { target, name } = &func.kind {
                    // A type can have a field called add, holding a function.
                    if CHANGING_METHODS.contains(&name.text.as_str()) && !self.checker.any_type_has_field(&name.text) {
                        self.changed(part_of(target, given), always);
                    }
                }
            }
        }
    }
}

/// Can this line end its function, or skip the rest of it?
pub(super) fn can_leave(stmt: &Stmt) -> bool {
    fn passes_up(expr: &Expr) -> bool {
        matches!(expr.kind, ExprKind::Try(_)) || parts(expr).iter().any(|e| passes_up(e))
    }
    match &stmt.kind {
        StmtKind::Function(_) => false,
        StmtKind::Return { .. } => true,
        _ => {
            expressions(stmt).iter().any(|e| passes_up(e))
                || rove_reader::lower::blocks(stmt).iter().any(|b| b.iter().any(can_leave))
        }
    }
}

impl Checker {
    /// Remember every value in this call that was made with `let`.
    pub(super) fn given_let(&mut self, callee: &Callee, called: &str, args: &[Expr], types: &[Ty]) {
        for (index, (arg, ty)) in self.info.slots(callee, args).into_iter().zip(args.iter().zip(types)) {
            let arg = without_name(arg);
            // Only these can change at all.
            if !matches!(ty, Ty::Unknown | Ty::List | Ty::Dict | Ty::Record(..)) {
                continue;
            }
            if let Some(name) = self.locked(arg) {
                let (callee, called) = (callee.clone(), called.to_string());
                self.given.push(Given { callee, index, called, name, at: root_span(arg) });
            }
        }
    }

    /// The ones given to a function that changes them: mistakes when it
    /// always does, and notes, one for each name and function, when it may.
    pub(super) fn changed_lets(&mut self) -> Vec<RoveError> {
        let mut notes = Vec::new();
        let mut told = HashSet::new();
        for g in std::mem::take(&mut self.given) {
            let Some(always) = self.info.changes(&g.callee).get(&g.index) else { continue };
            let fix = format!("make it with var instead of let:\n    var {} = ...", g.name);
            if *always {
                let message = format!("\"{}\" was made with let, but {} changes it.", g.name, g.called);
                self.mistakes.push(error(message, g.at).with_fix(fix));
            } else if told.insert((g.name.clone(), g.called.clone())) {
                let message =
                    format!("\"{}\" was made with let, but {} can change it, which would stop the program.", g.name, g.called);
                notes.push(note(message, g.at, fix));
            }
        }
        notes
    }
}
