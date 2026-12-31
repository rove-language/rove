//! Can `rove test` call a function with made-up values?
//!
//! To see whether a function keeps its promises, `rove test` calls it with
//! values nobody chose. That's only safe when all it can do is work things
//! out: a function that deletes the file it's given must never be handed a
//! made-up name. So a function is tried only if it, and every function it
//! can reach, stays away from everything outside the program and from
//! top-level names that can change. When in doubt, the answer is no.

use std::collections::HashSet;

use rove_reader::ast::*;

/// The libraries that only work things out.
const SAFE_LIBRARIES: [&str; 2] = ["math", "json"];

/// Why the function called `name` can't be tried, like "it uses files", or
/// None if it can.
pub fn why_not_try(program: &Program, name: &str) -> Option<String> {
    let mut walk = Walk { program, seen: HashSet::new(), bound: HashSet::new(), why: None };
    walk.reach(name);
    walk.why
}

struct Walk<'a> {
    program: &'a Program,
    /// Top-level names already looked into.
    seen: HashSet<String>,
    /// Every name made inside the function being looked at.
    bound: HashSet<String>,
    why: Option<String>,
}

impl Walk<'_> {
    fn no(&mut self, why: String) {
        if self.why.is_none() {
            self.why = Some(why);
        }
    }

    /// Look into something made at the top of the file.
    fn reach(&mut self, name: &str) {
        if !self.seen.insert(name.to_string()) {
            return;
        }
        for stmt in &self.program.statements {
            let saved = std::mem::take(&mut self.bound);
            match &stmt.kind {
                StmtKind::Function(f) if f.name.text == name => self.function(f),
                StmtKind::Let { name: n, value, .. } if n.text == name => self.expr(value),
                StmtKind::Type(decl) if decl.name.text == name => {
                    for field in &decl.fields {
                        self.bound.insert(field.name.text.clone());
                        if let Some(default) = &field.default {
                            self.expr(default);
                        }
                    }
                }
                _ => {}
            }
            self.bound = saved;
        }
    }

    fn function(&mut self, f: &Function) {
        self.params(&f.params);
        for setting in &f.settings {
            if let DeclaredKind::Number { default } = &setting.kind {
                self.expr(default);
            }
        }
        self.bound.insert("settings".into());
        self.block(&f.body);
    }

    fn params(&mut self, params: &[Param]) {
        for param in params {
            self.bound.insert(param.name.text.clone());
        }
        for param in params {
            if let Some(default) = &param.default {
                self.expr(default);
            }
        }
    }

    fn name(&mut self, name: &str) {
        let bound = self.bound.contains(name);
        for stmt in &self.program.statements {
            match &stmt.kind {
                // Even when the function has something of its own by that
                // name, it may mean this one somewhere.
                StmtKind::Function(f) if f.name.text == name => return self.reach(name),
                StmtKind::Let { name: n, can_change: true, .. } if n.text == name && !bound => {
                    return self.no(format!("it uses {name}, which can change"));
                }
                StmtKind::Let { name: n, can_change: false, .. } if n.text == name => return self.reach(name),
                StmtKind::Type(decl) if decl.name.text == name => return self.reach(name),
                StmtKind::CFunction(f) if f.rove_name().text == name => {
                    return self.no(format!("it uses {name}, a C function"));
                }
                _ => {}
            }
        }
        if matches!(name, "spawn" | "await" | "await first") {
            self.no("it uses tasks".into());
        }
        if name == "input" && !bound {
            self.no("it asks for input".into());
        }
    }

    fn block(&mut self, statements: &[Stmt]) {
        // Names are known in the whole block, so gather them first.
        for stmt in statements {
            match &stmt.kind {
                StmtKind::Let { name, .. } => {
                    self.bound.insert(name.text.clone());
                }
                StmtKind::Function(f) => {
                    self.bound.insert(f.name.text.clone());
                }
                _ => {}
            }
        }
        for stmt in statements {
            self.statement(stmt);
        }
    }

    fn statement(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let { value, .. } => self.expr(value),
            StmtKind::Assign { target, value, .. } => {
                self.expr(value);
                self.expr(target);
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
                self.bound.insert(name.text.clone());
                self.block(body);
            }
            StmtKind::While { condition, body } => {
                self.expr(condition);
                self.block(body);
            }
            StmtKind::Function(f) => self.function(f),
            StmtKind::Return { value: Some(value) } => self.expr(value),
            StmtKind::Using { settings, body, .. } => {
                for setting in settings {
                    self.expr(&setting.value);
                }
                if let Some(body) = body {
                    self.block(body);
                }
            }
            StmtKind::Expect { condition } | StmtKind::Promise { condition, .. } => self.expr(condition),
            StmtKind::Match { subject, arms } => {
                self.expr(subject);
                for arm in arms {
                    for name in arm.pattern.names() {
                        self.bound.insert(name.text.clone());
                    }
                    if let Some(guard) = &arm.guard {
                        self.expr(guard);
                    }
                    self.block(&arm.body);
                }
            }
            StmtKind::Expr(expr) => self.expr(expr),
            _ => {}
        }
    }

    fn expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Name(name) | ExprKind::Word(name) => self.name(name),
            ExprKind::TextWithSlots(parts) => {
                for part in parts {
                    if let TextPart::Slot { expr, format } = part {
                        self.expr(expr);
                        for setting in format {
                            self.expr(&setting.value);
                        }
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
            }
            ExprKind::Index { target, index } => {
                self.expr(target);
                self.expr(index);
            }
            ExprKind::Field { target, .. } => {
                if let ExprKind::Name(library) = &target.kind {
                    let used = self
                        .program
                        .statements
                        .iter()
                        .any(|s| matches!(&s.kind, StmtKind::Use { module } if module.text == *library));
                    if used {
                        if !SAFE_LIBRARIES.contains(&library.as_str()) {
                            self.no(format!("it uses {library}"));
                        }
                        return;
                    }
                }
                self.expr(target);
            }
            ExprKind::Try(target) => self.expr(target),
            ExprKind::Tagged { expr, settings } => {
                self.expr(expr);
                for setting in settings {
                    self.expr(&setting.value);
                }
            }
            ExprKind::Named { value, .. } => self.expr(value),
            ExprKind::Lambda { params, body } => {
                self.params(params);
                self.expr(body);
            }
            ExprKind::Whole(_)
            | ExprKind::Decimal(_)
            | ExprKind::Text(_)
            | ExprKind::Bool(_)
            | ExprKind::Nothing => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn why(source: &str) -> Option<String> {
        let mut program = rove_reader::read(source).unwrap();
        rove_reader::lower::lower(&mut program).unwrap();
        why_not_try(&program, "f")
    }

    #[test]
    fn only_functions_that_work_things_out_are_tried() {
        assert_eq!(why("use math\nlet k = 2\nfn f(x) = math.sqrt(x) * k\n"), None);
        assert_eq!(why("fn f(x):\n    var n = x\n    n += 1\n    return n\n"), None);
        assert_eq!(why("use files\nfn f(x) = files.read(x)\n").as_deref(), Some("it uses files"));
        assert_eq!(why("use files\nfn f(x) = g(x)\nfn g(x) = files.delete(x)\n").as_deref(), Some("it uses files"));
        assert_eq!(why("use files\nlet g = files.delete\nfn f(x) = map(x, g)\n").as_deref(), Some("it uses files"));
        assert_eq!(why("var n = 0\nfn f(x):\n    n += x\n").as_deref(), Some("it uses n, which can change"));
        assert_eq!(why("fn f(x) = input(x)\n").as_deref(), Some("it asks for input"));
        assert_eq!(why("c fn getpid() -> int\nfn f(x) = getpid() + x\n").as_deref(), Some("it uses getpid, a C function"));
    }
}
