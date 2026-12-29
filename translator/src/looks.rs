//! Loops that only look at lists.
//!
//! ```text
//! for k in 0...size - 1:
//!     total += a[i][k] * b[k][j]
//! ```
//!
//! Nothing in this loop can change a list, so where the items of `b` are,
//! how many there are and how they're kept is the same each time round, and
//! so is the row `a[i]`. They're looked up once, before the loop, and held
//! in C variables, which is what C keeps in registers:
//!
//! ```text
//! RV kept_1 = rv_peek(v_a, v_i, 0LL);
//! RvView view_2 = rv_view(kept_1);
//! RvView view_3 = rv_view(v_b);
//! ```
//!
//! Neither can stop the program: when there's no such row, or it isn't a
//! list, they stay empty, and the line that reads it does what it always
//! did, in its own time.
//!
//! A loop is left alone if anything in it could change a list: giving an
//! item or a field a new value, an action like `add`, calling a function,
//! or a type with operators, which are functions too.

use super::*;

/// The built-ins besides `math` that only work things out.
const ONLY_LOOK: [&str; 11] =
    ["round", "min", "max", "sum", "average", "number", "text", "kind", "ok", "err", "stop"];

/// A place in a list: a name's value and what's added to it, or just a number.
type At = (Option<DeclId>, i64);

/// A list that a loop looks into.
#[derive(Debug, Clone)]
pub(super) struct Look {
    list: DeclId,
    /// Which item of `list` is looked into, or None for `list` itself.
    item: Option<At>,
    /// The C variable holding that item.
    kept: String,
    /// The C variable that says where its own items are.
    view: String,
}

impl<'a> Gen<'a> {
    /// Before a loop: look up what stays the same. Gives back how many
    /// looks there were before, for `forget_looks`.
    pub(super) fn look_ahead(&mut self, stmt: &Stmt, out: &mut Code) -> usize {
        let before = self.looks.len();
        let mut indexed = Vec::new();
        if self.operators || !only_looks(std::slice::from_ref(stmt), self.checked, &mut indexed) {
            return before;
        }
        let mut changed = HashSet::new();
        names_changed(std::slice::from_ref(stmt), &mut changed);
        for expr in indexed {
            let ExprKind::Index { target, .. } = &expr.kind else { continue };
            let (list, item) = match self.steady_item(expr, &changed) {
                Some((list, at)) => (list, Some(at)),
                None => match self.steady(target, &changed) {
                    Some(list) => (list, None),
                    None => continue,
                },
            };
            if self.looks.iter().any(|look| look.list == list && look.item == item) {
                continue;
            }
            if self.looks.len() == before {
                out.open("{");
            }
            let mut place = self.place(list);
            let mut kept = String::new();
            if let Some((name, more)) = item {
                kept = self.fresh("kept_");
                let (at, more) = match name {
                    Some(name) => (self.place(name), more),
                    None => (format!("rv_whole({more}LL)"), 0),
                };
                out.line(format!("RV {kept} = rv_peek({place}, {at}, {more}LL);"));
                place = kept.clone();
            }
            let view = self.fresh("view_");
            out.line(format!("RvView {view} = rv_view({place});"));
            self.looks.push(Look { list, item, kept, view });
        }
        before
    }

    /// After the loop.
    pub(super) fn forget_looks(&mut self, before: usize, out: &mut Code) {
        if self.looks.len() > before {
            self.looks.truncate(before);
            out.close("}");
        }
    }

    /// A name that holds the same value all through a loop.
    fn steady(&self, expr: &Expr, changed: &HashSet<String>) -> Option<DeclId> {
        let ExprKind::Name(name) = &expr.kind else { return None };
        let decl = self.lookup(name)?;
        let binding = &self.bindings[&decl];
        let plain = match binding.storage {
            Storage::Global(_) => true,
            Storage::Local(_) => binding.depth == self.depth(),
            _ => false,
        };
        (plain && !changed.contains(name)).then_some(decl)
    }

    /// `a[i]`, `a[i + 1]` or `a[0]`, when it's the same item all through.
    fn steady_item(&self, expr: &Expr, changed: &HashSet<String>) -> Option<(DeclId, At)> {
        let ExprKind::Index { target, index } = &expr.kind else { return None };
        let list = self.steady(target, changed)?;
        let at = match &index.kind {
            ExprKind::Whole(n) => (None, *n),
            ExprKind::Binary { op: op @ (BinaryOp::Add | BinaryOp::Subtract), left, right } => {
                let ExprKind::Whole(n) = right.kind else { return None };
                (Some(self.steady(left, changed)?), if *op == BinaryOp::Add { n } else { -n })
            }
            _ => (Some(self.steady(index, changed)?), 0),
        };
        Some((list, at))
    }

    fn look(&self, list: DeclId, item: Option<At>) -> Option<&Look> {
        self.looks.iter().find(|look| look.list == list && look.item == item)
    }

    /// `target[index]`
    pub(super) fn index(&mut self, expr: &Expr, target: &Expr, index: &Expr) -> CExpr {
        // Every name in a look is steady, or it wouldn't be there.
        let none = HashSet::new();
        let kept = self
            .steady_item(expr, &none)
            .and_then(|(list, at)| self.look(list, Some(at)))
            .map(|look| look.kept.clone());
        let view = match self.steady_item(target, &none) {
            Some((list, at)) => self.look(list, Some(at)),
            None => self.steady(target, &none).and_then(|list| self.look(list, None)),
        };
        let view = view.map(|look| look.view.clone());
        let parts = vec![self.expr(target), self.expr(index)];
        let w = self.rw(expr.span);
        let read = self.in_order(parts, |c| match &view {
            Some(view) => format!("rv_look({view}, {}, {}, {w})", c[0], c[1]),
            None => format!("rv_index({}, {}, {w})", c[0], c[1]),
        });
        match kept {
            Some(kept) => {
                CExpr::complex(format!("(RV_LIKELY({kept}.kind != RV_UNSET) ? {kept} : {})", read.code))
            }
            None => read,
        }
    }
}

/// Whether running these lines leaves every list as it is. Gathers each
/// `xs[i]` in them, but not what's inside an `xs[i]` that is one's list.
fn only_looks<'s>(statements: &'s [Stmt], info: &Checked, indexed: &mut Vec<&'s Expr>) -> bool {
    statements.iter().all(|stmt| match &stmt.kind {
        StmtKind::Let { value, .. } => only_looks_in(value, info, indexed),
        StmtKind::Assign { target, value, .. } => {
            matches!(target.kind, ExprKind::Name(_)) && only_looks_in(value, info, indexed)
        }
        StmtKind::If { condition, body, else_body } => {
            only_looks_in(condition, info, indexed)
                && only_looks(body, info, indexed)
                && else_body.as_ref().is_none_or(|b| only_looks(b, info, indexed))
        }
        StmtKind::For { items, body, .. } => {
            only_looks_in(items, info, indexed) && only_looks(body, info, indexed)
        }
        StmtKind::While { condition, body } => {
            only_looks_in(condition, info, indexed) && only_looks(body, info, indexed)
        }
        StmtKind::Return { value } => value.as_ref().is_none_or(|v| only_looks_in(v, info, indexed)),
        StmtKind::Break | StmtKind::Continue => true,
        StmtKind::Expr(expr) => only_looks_in(expr, info, indexed),
        _ => false,
    })
}

fn only_looks_in<'s>(expr: &'s Expr, info: &Checked, indexed: &mut Vec<&'s Expr>) -> bool {
    match &expr.kind {
        ExprKind::Whole(_)
        | ExprKind::Decimal(_)
        | ExprKind::Text(_)
        | ExprKind::Bool(_)
        | ExprKind::Nothing
        | ExprKind::Name(_) => true,
        ExprKind::List(items) => items.iter().all(|item| only_looks_in(item, info, indexed)),
        ExprKind::Unary { operand, .. } => only_looks_in(operand, info, indexed),
        ExprKind::Binary { left, right, .. } => {
            only_looks_in(left, info, indexed) && only_looks_in(right, info, indexed)
        }
        ExprKind::Range { start, end } => {
            only_looks_in(start, info, indexed) && only_looks_in(end, info, indexed)
        }
        ExprKind::IfValue { condition, yes, no } => {
            only_looks_in(condition, info, indexed)
                && only_looks_in(yes, info, indexed)
                && only_looks_in(no, info, indexed)
        }
        ExprKind::Index { target, index } => {
            indexed.push(expr);
            only_looks_in(target, info, indexed) && only_looks_in(index, info, indexed)
        }
        ExprKind::Field { target, .. } => only_looks_in(target, info, indexed),
        ExprKind::Call { args, .. } => {
            let Some(Callee::Builtin(b)) = info.calls.get(&key(expr.span)) else { return false };
            let safe = match rove_library::catalog::module_of(b) {
                Some(module) => module.name == "math",
                None => ONLY_LOOK.contains(&b.name),
            };
            safe && args.iter().all(|arg| only_looks_in(arg, info, indexed))
        }
        _ => false,
    }
}

/// Every name these lines make or give a new value.
fn names_changed(statements: &[Stmt], out: &mut HashSet<String>) {
    for stmt in statements {
        match &stmt.kind {
            StmtKind::Let { name, .. } | StmtKind::For { name, .. } => {
                out.insert(name.text.clone());
            }
            StmtKind::Assign { target: Expr { kind: ExprKind::Name(name), .. }, .. } => {
                out.insert(name.clone());
            }
            _ => {}
        }
        for block in rove_reader::lower::blocks(stmt) {
            names_changed(block, out);
        }
    }
}
