//! Which variables are captured by a function written inside another.
//!
//! In
//!
//! ```text
//! fn counter():
//!     var count = 0
//!     let bump = fn() = count + 1
//! ```
//!
//! the function with no name uses `count`, which belongs to `counter`. In C
//! such a variable can't live on the stack, because the inner function may
//! outlive the call. So every captured variable becomes a heap "cell", and
//! each inner function gets the list of cells it needs.
//!
//! This pass walks the program with the same scope rules as the checker and
//! records, before any C is written, which declarations need a cell and
//! which cells each function takes along.

use std::collections::{HashMap, HashSet};

use rove_checker::{key, Key};
use rove_reader::ast::*;
use rove_settings::{Resolved, Value};

/// A declaration, known by where its name is written. The `settings` of a
/// function is known as `(line of the function's name, 0)`.
pub type DeclId = Key;
/// A function, known by where its name is written (or, for a function with
/// no name, where `fn` is).
pub type FnId = Key;

pub fn settings_decl(function: &Function) -> DeclId {
    (function.name.span.line, 0)
}

#[derive(Debug, Default)]
pub struct Captures {
    /// Declarations that need a heap cell.
    pub captured: HashSet<DeclId>,
    /// For each function, the cells it takes along, in order.
    pub by_function: HashMap<FnId, Vec<DeclId>>,
    /// Variables that something is added to with `name += ...`. Text in
    /// them can grow in place (see `rv_add_to` in rove.c), so every other
    /// read of them tells the text it's shared.
    pub appended: HashSet<DeclId>,
    /// Those of them that a list or a dictionary written out is added to.
    pub collected: HashSet<DeclId>,
    /// The fields read from or set in each variable, `p.score`, in order.
    pub fields: HashMap<DeclId, Vec<String>>,
    /// Variables that are given another value after they're made.
    pub replaced: HashSet<DeclId>,
}

impl Captures {
    pub fn of(&self, function: FnId) -> &[DeclId] {
        self.by_function.get(&function).map_or(&[], Vec::as_slice)
    }
}

pub fn find(program: &Program, resolved: &Resolved) -> Captures {
    let mut walker = Walker {
        resolved,
        scopes: Vec::new(),
        functions: Vec::new(),
        depth_of: HashMap::new(),
        globals: HashSet::new(),
        out: Captures::default(),
    };
    walker.block(&program.statements, |_| {});
    walker.out
}

struct Walker<'a> {
    resolved: &'a Resolved,
    scopes: Vec<HashMap<String, DeclId>>,
    /// The functions we're inside, outermost first.
    functions: Vec<FnId>,
    /// How many functions deep each declaration is.
    depth_of: HashMap<DeclId, usize>,
    /// Declarations at the top of the file, which live in C globals.
    globals: HashSet<DeclId>,
    out: Captures,
}

impl Walker<'_> {
    fn declare(&mut self, name: &str, decl: DeclId) {
        if self.scopes.len() == 1 {
            self.globals.insert(decl);
        }
        self.depth_of.insert(decl, self.functions.len());
        self.scopes.last_mut().unwrap().insert(name.to_string(), decl);
    }

    fn lookup(&self, name: &str) -> Option<DeclId> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name)).copied()
    }

    fn use_name(&mut self, name: &str) {
        let Some(decl) = self.lookup(name) else {
            return; // a built-in, or a choice word
        };
        let declared_at = self.depth_of[&decl];
        let here = self.functions.len();
        if declared_at >= here || self.globals.contains(&decl) {
            return;
        }
        self.out.captured.insert(decl);
        // Every function between the declaration and here carries the cell.
        for function in &self.functions[declared_at..here] {
            let list = self.out.by_function.entry(*function).or_default();
            if !list.contains(&decl) {
                list.push(decl);
            }
        }
    }

    fn block(&mut self, statements: &[Stmt], setup: impl FnOnce(&mut Self)) {
        self.scopes.push(HashMap::new());
        setup(self);
        self.block_in_scope(statements);
        self.scopes.pop();
    }

    fn block_in_scope(&mut self, statements: &[Stmt]) {
        let mut functions = Vec::new();
        for stmt in statements {
            if let StmtKind::Function(function) = &stmt.kind {
                self.declare(&function.name.text, key(function.name.span));
                functions.push(function);
            }
        }
        for stmt in statements {
            self.statement(stmt);
        }
        for function in functions {
            self.function(function);
        }
    }

    fn function(&mut self, function: &Function) {
        self.functions.push(key(function.name.span));
        self.scopes.push(HashMap::new());
        self.params(&function.params);
        if !function.settings.is_empty() {
            self.declare("settings", settings_decl(function));
        }
        self.block_in_scope(&function.body);
        self.scopes.pop();
        self.functions.pop();
    }

    fn params(&mut self, params: &[Param]) {
        for param in params {
            if let Some(default) = &param.default {
                self.expr(default);
            }
            self.declare(&param.name.text, key(param.name.span));
        }
    }

    fn statement(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let { name, value, .. } => {
                self.expr(value);
                self.declare(&name.text, key(name.span));
            }
            StmtKind::Assign { target, op, value } => {
                if let ExprKind::Name(name) = &target.kind {
                    if let Some(decl) = self.lookup(name) {
                        self.out.replaced.insert(decl);
                        if *op == AssignOp::Add {
                            self.out.appended.insert(decl);
                            if matches!(value.kind, ExprKind::List(_) | ExprKind::Dict(_)) {
                                self.out.collected.insert(decl);
                            }
                        }
                    }
                }
                self.expr(value);
                self.expr(target);
            }
            StmtKind::If { condition, body, else_body } => {
                self.expr(condition);
                self.block(body, |_| {});
                if let Some(else_body) = else_body {
                    self.block(else_body, |_| {});
                }
            }
            StmtKind::For { name, items, body } => {
                self.expr(items);
                self.block(body, |w| w.declare(&name.text, key(name.span)));
            }
            StmtKind::While { condition, body } => {
                self.expr(condition);
                self.block(body, |_| {});
            }
            StmtKind::Section { .. } => unreachable!("sections are lowered to functions first"),
            StmtKind::Test { body, .. } => self.block(body, |_| {}),
            StmtKind::Expect { condition } | StmtKind::Promise { condition, .. } => self.expr(condition),
            StmtKind::TryPromises { .. } => {}
            StmtKind::Pretend { stand_in, .. } => self.use_name(&stand_in.text),
            StmtKind::Type(decl) => {
                // A default can use the fields above it.
                self.block(&[], |w| {
                    for field in &decl.fields {
                        if let Some(default) = &field.default {
                            w.expr(default);
                        }
                        w.declare(&field.name.text, key(field.name.span));
                    }
                });
            }
            StmtKind::Match { subject, arms } => {
                self.expr(subject);
                for arm in arms {
                    self.block(&arm.body, |w| {
                        for name in arm.pattern.names() {
                            w.declare(&name.text, key(name.span));
                        }
                        if let Some(guard) = &arm.guard {
                            w.expr(guard);
                        }
                    });
                }
            }
            StmtKind::Function(_) => {}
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
                if let Some(body) = body {
                    self.block(body, |_| {});
                }
            }
            StmtKind::Expr(expr) => self.expr(expr),
        }
    }

    fn expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Whole(_)
            | ExprKind::Decimal(_)
            | ExprKind::Text(_)
            | ExprKind::Bool(_)
            | ExprKind::Nothing => {}
            ExprKind::Name(name) | ExprKind::Word(name) => self.use_name(name),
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
                self.expr(func);
                args.iter().for_each(|arg| self.expr(arg));
                // Settings from a `using` line are worked out where the call is.
                self.resolved_values(self.resolved.call(key(expr.span)).to_vec());
            }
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
            ExprKind::Field { target, name } => {
                if let ExprKind::Name(record) = &target.kind {
                    if let Some(decl) = self.lookup(record) {
                        self.out.fields.entry(decl).or_default().push(name.text.clone());
                    }
                }
                self.expr(target);
            }
            ExprKind::Try(target) => self.expr(target),
            ExprKind::Named { value, .. } => self.expr(value),
            ExprKind::Lambda { params, body } => {
                self.functions.push(key(expr.span));
                self.scopes.push(HashMap::new());
                self.params(params);
                self.expr(body);
                self.scopes.pop();
                self.functions.pop();
            }
        }
    }

    fn resolved_values(&mut self, chosen: Vec<rove_settings::Chosen>) {
        for c in chosen {
            match &c.value {
                Value::Word(word) => self.use_name(word),
                Value::Expr(expr) => self.expr(expr),
                Value::Default(_) => {}
            }
        }
    }
}
