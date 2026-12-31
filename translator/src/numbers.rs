//! Which values are certain to be numbers or bools, worked out without
//! anyone saying so.
//!
//! In
//!
//! ```text
//! fn fib(n):
//!     if n < 2:
//!         return n
//!     return fib(n - 1) + fib(n - 2)
//!
//! print(fib(30))
//! ```
//!
//! every call of `fib` hands it a whole number, so `n` is one, and so is
//! what `fib` gives back. Such a function is written as a C function that
//! takes and gives back plain C numbers, which C keeps in registers. Any
//! other value goes around as an `RV`, which says what it holds.
//!
//! This only follows what's certain. It starts out believing that nothing
//! is known to reach any name, walks the program, notes what every call,
//! assignment and `return` puts where, and starts again until a walk finds
//! nothing new. A name that two kinds of value reach can hold anything.
//!
//! Only the program's own file is looked at: what a library's functions
//! are handed depends on every file that uses it.

use std::collections::{HashMap, HashSet};

use rove_checker::key;
use rove_reader::ast::*;
use rove_settings::{Resolved, Value};

use crate::captures::{settings_decl, DeclId, FnId};

/// What a name holds, or a function gives back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    /// Nothing has reached it so far.
    Unseen,
    Whole,
    Decimal,
    Bool,
    Anything,
}

impl Holds {
    fn with(self, other: Holds) -> Holds {
        match (self, other) {
            (Holds::Unseen, h) | (h, Holds::Unseen) => h,
            (a, b) if a == b => a,
            _ => Holds::Anything,
        }
    }

    fn is_number(self) -> bool {
        matches!(self, Holds::Whole | Holds::Decimal)
    }

    /// Whether C has a plain type for it.
    pub fn plain(self) -> bool {
        self.is_number() || self == Holds::Bool
    }

    /// The C type it goes around as.
    pub fn c_type(self) -> &'static str {
        match self {
            Holds::Whole => "int64_t",
            Holds::Decimal => "double",
            Holds::Bool => "bool",
            _ => "RV",
        }
    }

    /// From an `RV` to that C type.
    pub fn plainly(self, code: &str) -> String {
        match self {
            Holds::Whole => format!("({code}).as.i"),
            Holds::Decimal => format!("({code}).as.d"),
            Holds::Bool => format!("({code}).as.b"),
            _ => code.to_string(),
        }
    }

    /// From that C type to an `RV`.
    pub fn as_value(self, code: &str) -> String {
        match self {
            Holds::Whole => format!("rv_whole({code})"),
            Holds::Decimal => format!("rv_decimal({code})"),
            Holds::Bool => format!("rv_bool({code})"),
            _ => code.to_string(),
        }
    }
}

/// How a function that's written with plain C numbers takes its values and
/// gives one back.
#[derive(Debug, Clone)]
pub struct Plain {
    pub params: Vec<Holds>,
    pub gives: Holds,
}

/// The functions at the top of the program that can be written with plain
/// C numbers, and what each name in it holds.
pub fn find(program: &Program, resolved: &Resolved) -> (HashMap<FnId, Plain>, HashMap<DeclId, Holds>) {
    let mut walker = Walker {
        resolved,
        scopes: Vec::new(),
        functions: Vec::new(),
        written: HashMap::new(),
        holds: HashMap::new(),
        gives: HashMap::new(),
        as_value: HashSet::new(),
        own_stop: false,
        changed: true,
    };
    while walker.changed {
        walker.changed = false;
        walker.scopes.push(HashMap::new());
        walker.block_in_scope(&program.statements);
        walker.scopes.pop();
    }
    let mut plain = HashMap::new();
    for stmt in &program.statements {
        let StmtKind::Function(function) = &stmt.kind else { continue };
        let id = key(function.name.span);
        let params: Vec<Holds> = function.params.iter().map(|p| walker.held(key(p.name.span))).collect();
        let gives = walker.gives.get(&id).copied().unwrap_or(Holds::Unseen);
        let any_plain = gives.plain() || params.iter().any(|h| h.plain());
        if any_plain && !walker.as_value.contains(&id) && simple(function, &params) {
            plain.insert(id, Plain { params, gives });
        }
    }
    (plain, walker.holds)
}

/// Whether all a function does with its call is take its values.
fn simple(function: &Function, params: &[Holds]) -> bool {
    let promises = function.body.iter().any(|s| matches!(s.kind, StmtKind::Promise { .. }));
    let section = function.name.text.starts_with('<');
    !promises
        && !section
        && !function.server
        && function.settings.is_empty()
        && function.params.iter().zip(params).all(|(p, h)| p.default.is_none() && fits(p, *h))
}

/// Whether what a parameter says it takes is certain to be what it gets.
fn fits(param: &Param, holds: Holds) -> bool {
    match &param.kind {
        Some(kind) if param.checks() => match kind.text.as_str() {
            "number" => holds.is_number(),
            "bool" => holds == Holds::Bool,
            _ => false,
        },
        _ => true,
    }
}

struct Walker<'a> {
    resolved: &'a Resolved,
    scopes: Vec<HashMap<String, DeclId>>,
    /// The functions we're inside, outermost first.
    functions: Vec<FnId>,
    /// Every function with a name, and its parameters.
    written: HashMap<DeclId, Vec<DeclId>>,
    holds: HashMap<DeclId, Holds>,
    gives: HashMap<FnId, Holds>,
    /// Functions that are used as a value somewhere, like `map(xs, double)`,
    /// so they can be called with anything.
    as_value: HashSet<DeclId>,
    /// Whether the program has a name `stop` of its own.
    own_stop: bool,
    changed: bool,
}

impl Walker<'_> {
    fn held(&self, decl: DeclId) -> Holds {
        self.holds.get(&decl).copied().unwrap_or(Holds::Unseen)
    }

    /// A value reaches a name.
    fn reach(&mut self, decl: DeclId, value: Holds) {
        let before = self.held(decl);
        let after = before.with(value);
        if after != before {
            self.holds.insert(decl, after);
            self.changed = true;
        }
    }

    /// The function we're in gives a value back.
    fn give(&mut self, value: Holds) {
        let Some(function) = self.functions.last().copied() else { return };
        let before = self.gives.get(&function).copied().unwrap_or(Holds::Unseen);
        let after = before.with(value);
        if after != before {
            self.gives.insert(function, after);
            self.changed = true;
        }
    }

    fn declare(&mut self, name: &str, decl: DeclId) {
        self.own_stop |= name == "stop";
        self.scopes.last_mut().unwrap().insert(name.to_string(), decl);
    }

    fn lookup(&self, name: &str) -> Option<DeclId> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name)).copied()
    }

    /// Reading a name. A function's name read this way is a value.
    fn read(&mut self, name: &str) -> Holds {
        let Some(decl) = self.lookup(name) else {
            return Holds::Anything; // a built-in, or a choice word
        };
        if let Some(params) = self.written.get(&decl).cloned() {
            if self.as_value.insert(decl) {
                self.changed = true;
            }
            for param in params {
                self.reach(param, Holds::Anything);
            }
            return Holds::Anything;
        }
        self.held(decl)
    }

    fn block(&mut self, statements: &[Stmt]) {
        self.scopes.push(HashMap::new());
        self.block_in_scope(statements);
        self.scopes.pop();
    }

    fn block_in_scope(&mut self, statements: &[Stmt]) {
        for stmt in statements {
            if let StmtKind::Function(function) = &stmt.kind {
                let decl = key(function.name.span);
                let params = function.params.iter().map(|p| key(p.name.span)).collect();
                self.written.insert(decl, params);
                self.declare(&function.name.text, decl);
            }
        }
        for stmt in statements {
            self.statement(stmt);
        }
        for stmt in statements {
            if let StmtKind::Function(function) = &stmt.kind {
                self.function(function);
            }
        }
    }

    fn function(&mut self, function: &Function) {
        self.functions.push(key(function.name.span));
        self.scopes.push(HashMap::new());
        self.params(&function.params);
        if !function.settings.is_empty() {
            self.declare("settings", settings_decl(function));
            self.reach(settings_decl(function), Holds::Anything);
        }
        self.block_in_scope(&function.body);
        if !self.always_leaves(&function.body) {
            self.give(Holds::Anything); // nothing
        }
        self.scopes.pop();
        self.functions.pop();
    }

    fn params(&mut self, params: &[Param]) {
        for param in params {
            let decl = key(param.name.span);
            if let Some(default) = &param.default {
                let value = self.expr(default);
                self.reach(decl, value);
            }
            self.declare(&param.name.text, decl);
        }
    }

    /// Whether these statements are certain never to run past their end.
    fn always_leaves(&self, statements: &[Stmt]) -> bool {
        let Some(last) = statements.last() else { return false };
        match &last.kind {
            StmtKind::Return { .. } => true,
            StmtKind::If { body, else_body: Some(else_body), .. } => {
                self.always_leaves(body) && self.always_leaves(else_body)
            }
            StmtKind::While { condition, body } => {
                matches!(condition.kind, ExprKind::Bool(true)) && !has_break(body)
            }
            StmtKind::Match { arms, .. } => {
                let catches_all = arms.last().is_some_and(|arm| {
                    arm.guard.is_none() && matches!(arm.pattern.kind, PatternKind::Anything)
                });
                catches_all && arms.iter().all(|arm| self.always_leaves(&arm.body))
            }
            StmtKind::Expr(Expr { kind: ExprKind::Call { func, .. }, .. }) => {
                !self.own_stop && matches!(&func.kind, ExprKind::Name(name) if name == "stop")
            }
            _ => false,
        }
    }

    fn statement(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let { name, value, .. } => {
                let value = self.expr(value);
                self.declare(&name.text, key(name.span));
                self.reach(key(name.span), value);
            }
            StmtKind::Assign { target, op, value } => {
                let value = self.expr(value);
                let before = self.expr(target);
                if let ExprKind::Name(name) = &target.kind {
                    if let Some(decl) = self.lookup(name) {
                        let after = match op {
                            AssignOp::Set => value,
                            AssignOp::Add => worked_out(BinaryOp::Add, before, value),
                            AssignOp::Subtract => worked_out(BinaryOp::Subtract, before, value),
                            AssignOp::Multiply => worked_out(BinaryOp::Multiply, before, value),
                            AssignOp::Divide => worked_out(BinaryOp::Divide, before, value),
                        };
                        self.reach(decl, after);
                    }
                }
            }
            StmtKind::If { condition, body, else_body } => {
                self.expr(condition);
                self.block(body);
                if let Some(else_body) = else_body {
                    self.block(else_body);
                }
            }
            StmtKind::For { name, items, body } => {
                self.expr(items);
                // A range counts in whole numbers, or stops the program.
                let item = match items.kind {
                    ExprKind::Range { .. } => Holds::Whole,
                    _ => Holds::Anything,
                };
                self.scopes.push(HashMap::new());
                self.declare(&name.text, key(name.span));
                self.reach(key(name.span), item);
                self.block_in_scope(body);
                self.scopes.pop();
            }
            StmtKind::While { condition, body } => {
                self.expr(condition);
                self.block(body);
            }
            StmtKind::Section { .. } => unreachable!("sections are lowered to functions first"),
            StmtKind::Test { body, .. } => self.block(body),
            StmtKind::Expect { condition } | StmtKind::Promise { condition, .. } => {
                self.expr(condition);
            }
            StmtKind::TryPromises { function, .. } => {
                self.read(&function.text);
            }
            // What a stand-in gives back can be anything.
            StmtKind::Pretend { target, stand_in, .. } => {
                self.read(&target.text);
                self.read(&stand_in.text);
            }
            StmtKind::Type(decl) => {
                // What its operators do is called with anything.
                for operator in &decl.operators {
                    self.read(&operator.function.text);
                }
                self.scopes.push(HashMap::new());
                for field in &decl.fields {
                    if let Some(default) = &field.default {
                        self.expr(default);
                    }
                    self.declare(&field.name.text, key(field.name.span));
                    self.reach(key(field.name.span), Holds::Anything);
                }
                self.scopes.pop();
            }
            StmtKind::Match { subject, arms } => {
                self.expr(subject);
                for arm in arms {
                    self.scopes.push(HashMap::new());
                    self.pattern(&arm.pattern);
                    for name in arm.pattern.names() {
                        self.declare(&name.text, key(name.span));
                        self.reach(key(name.span), Holds::Anything);
                    }
                    if let Some(guard) = &arm.guard {
                        self.expr(guard);
                    }
                    self.block_in_scope(&arm.body);
                    self.scopes.pop();
                }
            }
            StmtKind::Function(_) => {}
            StmtKind::Return { value } => {
                let value = value.as_ref().map_or(Holds::Anything, |value| self.expr(value));
                self.give(value);
            }
            StmtKind::Break | StmtKind::Continue | StmtKind::Use { .. } => {}
            StmtKind::UseC { .. } | StmtKind::CFunction(_) => {}
            StmtKind::Using { settings, body, .. } => {
                for setting in settings {
                    self.expr(&setting.value);
                }
                if let Some(body) = body {
                    self.block(body);
                }
            }
            StmtKind::Expr(expr) => {
                self.expr(expr);
            }
        }
    }

    /// The values written in a pattern.
    fn pattern(&mut self, pattern: &Pattern) {
        match &pattern.kind {
            PatternKind::Anything | PatternKind::Bind(_) => {}
            PatternKind::Value(value) => {
                self.expr(value);
            }
            PatternKind::Range(start, end) => {
                self.expr(start);
                self.expr(end);
            }
            PatternKind::List { items, .. } => items.iter().for_each(|p| self.pattern(p)),
            PatternKind::Record { fields, .. } => fields.iter().for_each(|(_, p)| self.pattern(p)),
            PatternKind::Either(options) => options.iter().for_each(|p| self.pattern(p)),
        }
    }

    /// Walks an expression, and says what it gives.
    fn expr(&mut self, expr: &Expr) -> Holds {
        match &expr.kind {
            ExprKind::Whole(_) => return Holds::Whole,
            ExprKind::Decimal(_) => return Holds::Decimal,
            ExprKind::Bool(_) => return Holds::Bool,
            ExprKind::Text(_) | ExprKind::Nothing => {}
            ExprKind::Name(name) | ExprKind::Word(name) => return self.read(name),
            ExprKind::TextWithSlots(parts) => {
                for part in parts {
                    if let TextPart::Slot { expr, format } = part {
                        self.expr(expr);
                        for setting in format {
                            self.expr(&setting.value);
                        }
                        self.resolved_values(self.resolved.slot(key(expr.span)).to_vec());
                    }
                }
            }
            ExprKind::List(items) => {
                for item in items {
                    self.expr(item);
                }
            }
            ExprKind::Dict(entries) => {
                for (k, v) in entries {
                    self.expr(k);
                    self.expr(v);
                }
            }
            ExprKind::Unary { op: UnaryOp::Not, operand } => {
                self.expr(operand);
                return Holds::Bool;
            }
            ExprKind::Unary { op: UnaryOp::Negative, operand } => {
                return match self.expr(operand) {
                    h if h.is_number() || h == Holds::Unseen => h,
                    _ => Holds::Anything,
                };
            }
            ExprKind::Binary { op, left, right } => {
                let left = self.expr(left);
                let right = self.expr(right);
                return worked_out(*op, left, right);
            }
            ExprKind::IfValue { condition, yes, no } => {
                self.expr(condition);
                let yes = self.expr(yes);
                let no = self.expr(no);
                return yes.with(no);
            }
            ExprKind::Range { start, end } => {
                self.expr(start);
                self.expr(end);
            }
            ExprKind::Call { func, args } => return self.call(expr, func, args),
            ExprKind::Tagged { expr: inner, settings } => {
                self.expr(inner);
                for setting in settings {
                    self.expr(&setting.value);
                }
            }
            ExprKind::Index { target, index } => {
                self.expr(target);
                self.expr(index);
            }
            ExprKind::Field { target, .. } => {
                self.expr(target);
            }
            ExprKind::Try(inner) => {
                self.expr(inner);
                self.give(Holds::Anything); // an err(...) goes straight back
            }
            ExprKind::Named { value, .. } => {
                self.expr(value);
            }
            ExprKind::Lambda { params, body } => {
                self.functions.push(key(expr.span));
                self.scopes.push(HashMap::new());
                self.params(params);
                for param in params {
                    self.reach(key(param.name.span), Holds::Anything);
                }
                self.expr(body);
                self.scopes.pop();
                self.functions.pop();
            }
        }
        Holds::Anything
    }

    fn call(&mut self, call: &Expr, func: &Expr, args: &[Expr]) -> Holds {
        let decl = match &func.kind {
            ExprKind::Name(name) => self.lookup(name).filter(|decl| self.written.contains_key(decl)),
            _ => None,
        };
        if decl.is_none() {
            self.expr(func);
        }
        let values: Vec<Holds> = args.iter().map(|arg| self.expr(arg)).collect();
        // Settings from a `using` line are worked out where the call is.
        self.resolved_values(self.resolved.call(key(call.span)).to_vec());
        let Some(decl) = decl else { return Holds::Anything };
        let params = self.written[&decl].clone();
        let in_order = !args.iter().any(|arg| matches!(arg.kind, ExprKind::Named { .. }));
        for (i, param) in params.into_iter().enumerate() {
            if !in_order {
                self.reach(param, Holds::Anything);
            } else if let Some(value) = values.get(i) {
                self.reach(param, *value);
            }
        }
        self.gives.get(&decl).copied().unwrap_or(Holds::Unseen)
    }

    fn resolved_values(&mut self, chosen: Vec<rove_settings::Chosen>) {
        for c in chosen {
            match &c.value {
                Value::Word(word) => {
                    self.read(word);
                }
                Value::Expr(expr) => {
                    self.expr(expr);
                }
                Value::Default(_) => {}
            }
        }
    }
}

/// What an operator gives. Whole numbers that get too big stop the program,
/// so they stay whole; `7 / 2` is a decimal and `6 / 2` isn't.
fn worked_out(op: BinaryOp, left: Holds, right: Holds) -> Holds {
    if op.is_comparison() {
        return Holds::Bool;
    }
    if matches!(op, BinaryOp::And | BinaryOp::Or | BinaryOp::OrElse) {
        return left.with(right);
    }
    match (left, right) {
        (Holds::Anything | Holds::Bool, _) | (_, Holds::Anything | Holds::Bool) => Holds::Anything,
        (Holds::Unseen, _) | (_, Holds::Unseen) => Holds::Unseen,
        (Holds::Whole, Holds::Whole) if op == BinaryOp::Divide => Holds::Anything,
        (Holds::Whole, Holds::Whole) => Holds::Whole,
        _ => Holds::Decimal,
    }
}

/// Whether a `break` in these statements leaves the loop they're in.
fn has_break(statements: &[Stmt]) -> bool {
    statements.iter().any(|stmt| match &stmt.kind {
        StmtKind::Break => true,
        StmtKind::If { body, else_body, .. } => {
            has_break(body) || else_body.as_ref().is_some_and(|b| has_break(b))
        }
        StmtKind::Match { arms, .. } => arms.iter().any(|arm| has_break(&arm.body)),
        StmtKind::Using { body: Some(body), .. } => has_break(body),
        _ => false,
    })
}
