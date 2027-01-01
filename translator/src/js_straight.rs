//! Lines of sums on decimals as plain JavaScript numbers: straight.rs for
//! the JavaScript, where it makes an even bigger difference.
//!
//! ```text
//! let dx = a.x - b.x
//! a.vx -= dx * b.mass * pull
//! ```
//!
//! turns into
//!
//! ```text
//! let v_dx;
//! if (v_a instanceof RvRecord && v_a.type === T_Body && ... rv_is_dec(v_a.fields[0]) && rv_quick(v_b.fields[0])) {
//!     const _q1 = (rv_raw(v_a.fields[0]) - rv_raw(v_b.fields[0]));
//!     v_dx = rv_dec(_q1);
//!     ...
//! } else {
//!     the lines as they're always written
//! }
//! ```
//!
//! The rules are the ones straight.rs explains: each operator needs a side
//! that's certain to be a decimal. What's new here is `p[0]`, a place in a
//! list that's written as a number, and a field of a field, `a.at.x`.

use std::collections::{HashMap, HashSet};

use rove_checker::{key, Callee};
use rove_reader::ast::*;

use crate::c::{ident, Code};
use crate::captures::DeclId;
use crate::js::{js_decimal_plain, Gen};
use crate::numbers::Holds;

/// Fewer operators than this aren't worth writing the lines twice.
const ENOUGH: usize = 3;

const GIVES_DECIMAL: [&str; 4] = ["sqrt", "sin", "cos", "tan"];

struct Number {
    code: String,
    decimal: bool,
    from: Option<(String, Holds)>,
}

impl Number {
    fn decimal(code: String) -> Number {
        Number { code, decimal: true, from: None }
    }
}

#[derive(Default)]
struct Quick {
    locals: HashMap<DeclId, String>,
    decimals: HashSet<String>,
    /// What has to be true, in the order it's safe to ask.
    tests: Vec<String>,
    /// The places read, where in `tests` each was, and the JavaScript
    /// number for each that's a name.
    read: Vec<(String, Option<String>)>,
    made: HashMap<String, (String, String)>,
    lines: Vec<String>,
    count: usize,
    operators: usize,
}

/// Stands in the tests for "this place holds the right kind of number",
/// until it's known which kind that is.
const READ: &str = "read ";

impl Quick {
    fn number(&mut self) -> String {
        self.count += 1;
        format!("_q{}", self.count)
    }

    fn keep(&mut self, code: &str) -> String {
        let number = self.number();
        self.lines.push(format!("const {number} = {code};"));
        number
    }

    fn test(&mut self, test: String) {
        if !self.tests.contains(&test) {
            self.tests.push(test);
        }
    }

    fn from(&self, code: String, place: String, holds: Holds) -> Number {
        let decimal = self.decimals.contains(&place);
        Number { code, decimal, from: Some((place, holds)) }
    }

    fn insist(&mut self, number: &Number) -> Option<()> {
        match &number.from {
            _ if number.decimal => Some(()),
            Some((_, Holds::Whole)) | None => None,
            Some((place, _)) => {
                self.decimals.insert(place.clone());
                Some(())
            }
        }
    }

    fn operator(&mut self, op: BinaryOp, left: Number, right: Number, w: &str) -> Option<Number> {
        let sign = match op {
            BinaryOp::Add => "+",
            BinaryOp::Subtract => "-",
            BinaryOp::Multiply => "*",
            BinaryOp::Divide => "/",
            _ => return None,
        };
        if !left.decimal && !right.decimal {
            let known = |number: &Number| matches!(number.from, Some((_, Holds::Decimal)));
            let guess = |number: &Number| number.from.as_ref().is_some_and(|(_, holds)| *holds != Holds::Whole);
            let one = match () {
                _ if known(&left) => &left,
                _ if known(&right) => &right,
                _ if guess(&left) && guess(&right) => &left,
                _ => return None,
            };
            self.insist(one)?;
        }
        self.operators += 1;
        Some(Number::decimal(if op == BinaryOp::Divide {
            // It can stop the program, so it's done in its turn.
            self.keep(&format!("rv_div_raw({}, {}, {w})", left.code, right.code))
        } else {
            format!("({} {sign} {})", left.code, right.code)
        }))
    }
}

impl Gen<'_> {
    /// Writes as many of these lines as go together, if that's worth it.
    /// Gives back how many lines that is, and whether they're written.
    pub(super) fn straight_lines(
        &mut self,
        statements: &[Stmt],
        out: &mut Code,
        early: &HashMap<DeclId, String>,
    ) -> (usize, bool) {
        let mut first = Quick::default();
        let count = statements.iter().take_while(|stmt| self.quick_line(stmt, &mut first).is_some()).count();
        let lines = &statements[..count];
        let mut quick = self.quick_lines(lines, Quick::default());
        if quick.operators < ENOUGH {
            return (count, false);
        }
        for stmt in lines {
            if let StmtKind::Let { name, .. } = &stmt.kind {
                let local = self.fresh(&format!("v_{}_", ident(&name.text)));
                out.line(format!("let {local};"));
                quick.locals.insert(key(name.span), local);
            }
        }
        let quick = self.quick_lines(lines, quick);

        let tests: Vec<String> = quick
            .tests
            .iter()
            .map(|test| match test.strip_prefix(READ) {
                Some(place) if quick.decimals.contains(place) => format!("rv_is_dec({place})"),
                Some(place) => format!("rv_quick({place})"),
                None => test.clone(),
            })
            .collect();
        // With nothing to ask, the plain numbers are always right.
        let asks = !tests.is_empty();
        out.open(if asks { format!("if ({}) {{", tests.join(" && ")) } else { "{".into() });
        for (place, number) in &quick.read {
            if let Some(number) = number {
                out.line(format!("const {number} = rv_raw({place});"));
            }
        }
        for line in &quick.lines {
            out.line(line);
        }
        self.ready.extend(quick.locals);
        if asks {
            out.indent -= 1;
            out.open("} else {");
            for stmt in lines {
                self.statement_with(stmt, out, early);
            }
        } else {
            let mut unused = Code::default();
            for stmt in lines {
                self.statement_with(stmt, &mut unused, early);
            }
        }
        out.close("}");
        (count, true)
    }

    fn quick_lines(&mut self, lines: &[Stmt], before: Quick) -> Quick {
        let mut quick = Quick { locals: before.locals, decimals: before.decimals, ..Quick::default() };
        for stmt in lines {
            self.quick_line(stmt, &mut quick).expect("it fitted the first time");
        }
        quick
    }

    /// One line with plain numbers, or None when it can't be.
    fn quick_line(&mut self, stmt: &Stmt, quick: &mut Quick) -> Option<()> {
        match &stmt.kind {
            StmtKind::Let { name, value, kind: None, .. } => {
                let decl = key(name.span);
                if self.captures.captured.contains(&decl) || (self.scopes.len() == 1 && self.depth() == 0) {
                    return None;
                }
                let value = self.quick_number(value, quick)?;
                let place = quick.locals.get(&decl).cloned().unwrap_or_default();
                quick_name(&name.text, place, value, quick)
            }
            StmtKind::Assign { target, op, value } => {
                let mut value = self.quick_number(value, quick)?;
                let op = match op {
                    AssignOp::Set => None,
                    AssignOp::Add => Some(BinaryOp::Add),
                    AssignOp::Subtract => Some(BinaryOp::Subtract),
                    AssignOp::Multiply => Some(BinaryOp::Multiply),
                    AssignOp::Divide => Some(BinaryOp::Divide),
                };
                if let Some(op) = op {
                    let before = self.quick_number(target, quick)?;
                    let w = match &target.kind {
                        ExprKind::Field { name, .. } => self.rw(name.span),
                        _ => self.rw(target.span),
                    };
                    value = quick.operator(op, before, value, &w)?;
                }
                match &target.kind {
                    ExprKind::Name(name) => {
                        let place = match quick.made.get(name) {
                            Some((place, _)) => place.clone(),
                            None => {
                                let decl = self.lookup(name)?;
                                self.place_of_value(name).filter(|_| !self.keeps.contains_key(&decl))?
                            }
                        };
                        quick_name(name, place, value, quick)
                    }
                    ExprKind::Field { target: record, name } if value.decimal => {
                        let (record, field) = self.quick_field(record, name, quick)?;
                        if !self.likely[&name.text].takes_numbers {
                            return None;
                        }
                        quick.test(format!("rv_may_change({record})"));
                        quick.lines.push(format!("{field} = rv_dec({});", value.code));
                        Some(())
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn quick_number(&mut self, expr: &Expr, quick: &mut Quick) -> Option<Number> {
        match &expr.kind {
            ExprKind::Decimal(n) => Some(Number::decimal(js_decimal_plain(*n))),
            // Past this a plain number can't hold every whole one.
            ExprKind::Whole(n) if n.unsigned_abs() < 1 << 53 => {
                Some(Number { code: n.to_string(), decimal: false, from: None })
            }
            ExprKind::Name(name) => {
                if let Some((_, number)) = quick.made.get(name) {
                    return Some(Number::decimal(number.clone()));
                }
                let place = self.place_of_value(name)?;
                let holds = self.holds.get(&self.lookup(name)?).copied().unwrap_or(Holds::Anything);
                let before = quick.read.iter().find(|(read, _)| *read == place);
                let number = match before.and_then(|(_, number)| number.clone()) {
                    Some(number) => number,
                    None => {
                        let number = quick.number();
                        quick.test(format!("{READ}{place}"));
                        quick.read.push((place.clone(), Some(number.clone())));
                        number
                    }
                };
                Some(quick.from(number, place, holds))
            }
            ExprKind::Field { target, name } => {
                let (_, field) = self.quick_field(target, name, quick)?;
                quick.test(format!("{READ}{field}"));
                Some(quick.from(format!("rv_raw({field})"), field, Holds::Anything))
            }
            ExprKind::Index { target, index } => {
                let (ExprKind::Name(list), ExprKind::Whole(at)) = (&target.kind, &index.kind) else { return None };
                if *at < 0 || quick.made.contains_key(list) {
                    return None;
                }
                let list = self.place_of_value(list)?;
                quick.test(format!("{list} instanceof RvList"));
                let item = format!("{list}.items[{at}]");
                quick.test(format!("{READ}{item}"));
                Some(quick.from(format!("rv_raw({item})"), item, Holds::Anything))
            }
            ExprKind::Unary { op: UnaryOp::Negative, operand } => {
                let number = self.quick_number(operand, quick)?;
                quick.insist(&number)?;
                quick.operators += 1;
                Some(Number::decimal(format!("(-{})", number.code)))
            }
            ExprKind::Binary { op, left, right } => {
                let left = self.quick_number(left, quick)?;
                let right = self.quick_number(right, quick)?;
                let w = self.rw_len(expr.span, op.symbol().len());
                quick.operator(*op, left, right, &w)
            }
            ExprKind::Call { func, args } => {
                let Some(Callee::Builtin(b)) = self.checked().calls.get(&key(expr.span)) else { return None };
                let (ExprKind::Field { name, .. }, [arg]) = (&func.kind, args.as_slice()) else { return None };
                let math = rove_library::catalog::module_of(b).is_some_and(|m| m.name == "math");
                if !math || !GIVES_DECIMAL.contains(&b.name) {
                    return None;
                }
                let number = self.quick_number(arg, quick)?;
                quick.insist(&number)?;
                quick.operators += 1;
                let w = self.rw(name.span);
                Some(Number::decimal(quick.keep(&format!("rv_{}_raw({}, {w})", b.name, number.code))))
            }
            _ => None,
        }
    }

    /// `p.score`: the JavaScript for `p`, and for the field in it.
    fn quick_field(&mut self, target: &Expr, name: &Name, quick: &mut Quick) -> Option<(String, String)> {
        let record = match &target.kind {
            ExprKind::Name(record) if !quick.made.contains_key(record) => self.place_of_value(record)?,
            ExprKind::Field { target, name } => self.quick_field(target, name, quick)?.1,
            _ => return None,
        };
        let place = self.likely.get(&name.text)?;
        quick.test(format!("{record} instanceof RvRecord"));
        quick.test(format!("{record}.type === {}", place.c_type));
        let field = format!("{record}.fields[{}]", place.index);
        Some((record, field))
    }
}

fn quick_name(name: &str, place: String, value: Number, quick: &mut Quick) -> Option<()> {
    if !value.decimal {
        return None;
    }
    let number = quick.keep(&value.code);
    quick.lines.push(format!("{place} = rv_dec({number});"));
    quick.made.insert(name.to_string(), (place, number));
    Some(())
}
