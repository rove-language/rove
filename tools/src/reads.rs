//! The keys a function always reads from what it's given.
//!
//! `fn rename(chat, title)` that starts with `chat.id` stops when chat is a
//! dictionary without an "id". When a call gives it one that's written out,
//! like `rename({"title": "Tea"}, chat)`, that's certain before it runs.
//! Only what every call gets to is counted: nothing after a line that may
//! have ended the function, and nothing that's looked at only sometimes.

use std::collections::{BTreeSet, HashMap, HashSet};

use rove_checker::{key, parts, without_name, Callee, Checked};
use rove_reader::ast::*;
use rove_reader::lower::blocks;
use rove_reader::RoveError;

use crate::load::Loaded;
use crate::project::{each_expr, note, written_keys};

/// By a function's file and name: the keys read from each of its values.
#[derive(Default)]
pub struct Reads(HashMap<(usize, String), Vec<BTreeSet<String>>>);

impl Reads {
    pub fn of(loaded: &[Loaded]) -> Reads {
        let mut reads = Reads::default();
        // A function can hand what it's given to one that's further down.
        for _ in 0..3 {
            for (at, unit) in loaded.iter().enumerate() {
                for stmt in &unit.program.statements {
                    if let StmtKind::Function(function) = &stmt.kind {
                        let keys = reads.look_at(function, at, &unit.checked);
                        reads.0.insert((at, function.name.text.clone()), keys);
                    }
                }
            }
        }
        reads
    }

    fn look_at(&self, function: &Function, at: usize, checked: &Checked) -> Vec<BTreeSet<String>> {
        let mut changed = HashSet::new();
        names_changed(&function.body, &mut changed);
        let mut look = Look {
            reads: self,
            at,
            checked,
            params: function.params.iter().map(|p| p.name.text.as_str()).filter(|name| !changed.contains(name)).collect(),
            keys: HashMap::new(),
        };
        look.block(&function.body);
        function.params.iter().map(|p| look.keys.remove(p.name.text.as_str()).unwrap_or_default()).collect()
    }

    fn from(&self, callee: &Callee, at: usize, checked: &Checked) -> Option<&Vec<BTreeSet<String>>> {
        match callee {
            Callee::Module { unit, name } => self.0.get(&(*unit, name.clone())),
            Callee::User(place) => self.0.get(&(at, checked.functions.get(place)?.name.clone())),
            _ => None,
        }
    }

    /// Calls that give a dictionary without a key that's always read.
    pub fn missing(&self, main: &Loaded, at: usize, out: &mut Vec<RoveError>) {
        each_expr(&main.program.statements, &mut |e| {
            let ExprKind::Call { args, .. } = &e.kind else { return };
            let Some(callee) = main.checked.calls.get(&key(e.span)) else { return };
            let Some(reads) = self.from(callee, at, &main.checked) else { return };
            let function = main.checked.function(callee);
            for (arg, place) in args.iter().zip(main.checked.slots(callee, args)) {
                let value = without_name(arg);
                let Some(has) = all_keys(value) else { continue };
                let Some(lacks) = reads.get(place).and_then(|keys| keys.iter().find(|k| !has.contains(k))) else { continue };
                let name = &function.params[place];
                out.push(note(
                    format!("{} reads \"{lacks}\" from {name}, but this dictionary doesn't have it.", function.name),
                    value.span,
                ));
            }
        });
    }
}

/// The keys of a dictionary that's written out in full.
fn all_keys(expr: &Expr) -> Option<Vec<String>> {
    let ExprKind::Dict(pairs) = &expr.kind else { return None };
    let mut keys = Vec::new();
    written_keys(expr, &mut keys);
    pairs.iter().all(|(k, _)| matches!(k.kind, ExprKind::Text(_))).then_some(keys)
}

/// Names given another value, or that get a new key.
fn names_changed<'a>(statements: &'a [Stmt], out: &mut HashSet<&'a str>) {
    for stmt in statements {
        match &stmt.kind {
            StmtKind::Assign { target, .. } => {
                let mut root = target;
                while let ExprKind::Field { target, .. } | ExprKind::Index { target, .. } = &root.kind {
                    root = target;
                }
                if let ExprKind::Name(name) = &root.kind {
                    out.insert(name);
                }
            }
            StmtKind::Let { name, .. } | StmtKind::For { name, .. } => {
                out.insert(&name.text);
            }
            StmtKind::Match { arms, .. } => {
                out.extend(arms.iter().flat_map(|arm| arm.pattern.names()).map(|name| name.text.as_str()));
            }
            _ => {}
        }
        for block in blocks(stmt) {
            names_changed(block, out);
        }
    }
}

struct Look<'a> {
    reads: &'a Reads,
    at: usize,
    checked: &'a Checked,
    params: HashSet<&'a str>,
    keys: HashMap<&'a str, BTreeSet<String>>,
}

impl<'a> Look<'a> {
    /// Look at lines from the top. false: it may have ended on the way.
    fn block(&mut self, statements: &'a [Stmt]) -> bool {
        for stmt in statements {
            let goes_on = match &stmt.kind {
                StmtKind::Let { value, .. } => self.expr(value),
                StmtKind::Expr(value) => self.expr(value),
                StmtKind::Assign { target, value, .. } => {
                    self.expr(value)
                        && match &target.kind {
                            ExprKind::Index { target, index } => self.expr(target) && self.expr(index),
                            ExprKind::Field { target, .. } => self.expr(target),
                            _ => true,
                        }
                }
                StmtKind::Return { value } => {
                    if let Some(value) = value {
                        self.expr(value);
                    }
                    false
                }
                StmtKind::If { condition: first, .. } | StmtKind::Match { subject: first, .. } => {
                    self.expr(first) && !blocks(stmt).into_iter().any(|b| may_end(b))
                }
                StmtKind::For { items: first, .. } | StmtKind::While { condition: first, .. } => {
                    self.expr(first) && !blocks(stmt).into_iter().any(|b| may_end(b))
                }
                StmtKind::Section { body, .. } => self.block(body),
                // A function in a function hasn't been called yet.
                StmtKind::Function(_) => true,
                _ => false,
            };
            if !goes_on {
                return false;
            }
        }
        true
    }

    /// The same for the parts of an expression that are always worked out.
    fn expr(&mut self, expr: &'a Expr) -> bool {
        match &expr.kind {
            ExprKind::Field { target, name } if name.text != "length" => self.read(target, &name.text),
            ExprKind::Index { target, index } => {
                if let ExprKind::Text(name) = &index.kind {
                    return self.read(target, name);
                }
                self.expr(target) && self.expr(index)
            }
            ExprKind::Binary { op: BinaryOp::And | BinaryOp::Or | BinaryOp::OrElse, left, .. } => self.expr(left),
            ExprKind::IfValue { condition, yes, no } => {
                self.expr(condition) && !inside_ends(yes) && !inside_ends(no)
            }
            ExprKind::Try(inner) => {
                self.expr(inner);
                false
            }
            ExprKind::Call { func, args } => {
                // `chat.get("id")` asks nothing of the key "get".
                let goes_on = match &func.kind {
                    ExprKind::Field { target, .. } => self.expr(target),
                    _ => self.expr(func),
                };
                if !goes_on || !args.iter().all(|arg| self.expr(arg)) {
                    return false;
                }
                let Some(callee) = self.checked.calls.get(&key(expr.span)) else { return true };
                let Some(reads) = self.reads.from(callee, self.at, self.checked) else { return true };
                for (arg, place) in args.iter().zip(self.checked.slots(callee, args)) {
                    if let (ExprKind::Name(name), Some(keys)) = (&without_name(arg).kind, reads.get(place)) {
                        if self.params.contains(name.as_str()) {
                            self.keys.entry(name).or_default().extend(keys.iter().cloned());
                        }
                    }
                }
                true
            }
            _ => parts(expr).into_iter().all(|part| self.expr(part)),
        }
    }

    fn read(&mut self, target: &'a Expr, name: &str) -> bool {
        match &target.kind {
            ExprKind::Name(from) if self.params.contains(from.as_str()) => {
                self.keys.entry(from).or_default().insert(name.to_string());
                true
            }
            _ => self.expr(target),
        }
    }
}

/// Can these lines end the function they're in?
pub fn may_end(statements: &[Stmt]) -> bool {
    statements.iter().any(|stmt| match &stmt.kind {
        StmtKind::Return { .. } | StmtKind::Break | StmtKind::Continue => true,
        StmtKind::Function(_) => false,
        _ => {
            rove_checker::expressions(stmt).into_iter().any(inside_ends)
                || blocks(stmt).into_iter().any(|b| may_end(b))
        }
    })
}

/// A `?`, or a call to stop.
fn inside_ends(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Try(_) => true,
        ExprKind::Call { func, .. } if matches!(&func.kind, ExprKind::Name(n) if n == "stop") => true,
        _ => parts(expr).into_iter().any(inside_ends),
    }
}
