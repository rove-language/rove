//! Lines of sums on decimals, one after another.
//!
//! ```text
//! let dx = a.x - b.x
//! let far = dx * dx + dy * dy
//! a.vx -= dx * b.mass * pull
//! ```
//!
//! Every value in a Rove program says what kind it is, and each `+` or `*`
//! asks both its sides. In lines like these the answers are nearly always
//! the same: the records are of the type that has these fields, and the
//! numbers are decimals. So it's asked once, before the first line, and then
//! the lines are written with plain C numbers:
//!
//! ```text
//! if (RV_QUICK && RV_LIKELY(v_a_is == &T_Body && ... every kind is right)) {
//!     double _q1 = (v_a.as.r->fields[0].as.d - v_b.as.r->fields[0].as.d);
//!     v_dx = rv_decimal(_q1);
//!     ...
//! } else {
//!     the lines as they're always written
//! }
//! ```
//!
//! Both ways do exactly the same. For that, each operator needs a side
//! that's certain to be a decimal, because two whole numbers would give a
//! whole number, and stop the program when it gets too big. Then the answer
//! is a decimal, and the other side may be either kind of number. What can
//! still stop the program, `/` and `math.sqrt`, is done by the runtime, in
//! the order it's written.
//!
//! A line that only counts, like `i += 1`, isn't one of these: guessing that
//! `i` is a decimal would send every line beside it the slow way.

use super::*;

/// Fewer operators than this aren't worth writing the lines twice.
const ENOUGH: usize = 4;

/// The parts of `math` that give a decimal for any decimal.
const GIVES_DECIMAL: [&str; 4] = ["sqrt", "sin", "cos", "tan"];

/// A number in one of the lines, as C.
struct Number {
    code: String,
    /// Certainly a decimal.
    decimal: bool,
    /// Where it's read from, and what's known to be there, when it isn't
    /// worked out or written in the line.
    from: Option<(String, Holds)>,
}

impl Number {
    fn decimal(code: String) -> Number {
        Number { code, decimal: true, from: None }
    }
}

/// One go at writing the lines.
#[derive(Default)]
struct Quick {
    /// The C name of each local these lines make, once it has one.
    locals: HashMap<DeclId, String>,
    /// The places that have to hold a decimal, not just any number.
    decimals: HashSet<String>,
    /// The places read, in order, and the C number for each that's a name.
    read: Vec<(String, Option<String>)>,
    /// What else has to be true: each record's type, and that it can change.
    tests: Vec<String>,
    /// The names these lines have given a value: where it is, and the C
    /// number that holds it too.
    made: HashMap<String, (String, String)>,
    lines: Vec<String>,
    /// How many C numbers there are so far.
    count: usize,
    operators: usize,
}

impl Quick {
    fn number(&mut self) -> String {
        self.count += 1;
        format!("_q{}", self.count)
    }

    /// Puts a number in a C number of its own.
    fn keep(&mut self, code: &str) -> String {
        let number = self.number();
        self.lines.push(format!("double {number} = {code};"));
        number
    }

    fn test(&mut self, test: String) {
        if !self.tests.contains(&test) {
            self.tests.push(test);
        }
    }

    /// Something read from `place`, the way it's asked for there.
    fn from(&self, code: String, place: String, holds: Holds) -> Number {
        let decimal = self.decimals.contains(&place);
        Number { code, decimal, from: Some((place, holds)) }
    }

    /// From here on this has to be a decimal; or None when that's unlikely.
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
            // One side has to be, and then the other needn't. Without
            // knowing which, it's a fair guess for two values, but `i + 1`
            // and `2 * n` most likely count something.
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
            self.keep(&format!("rv_div(rv_decimal({}), rv_decimal({}), {w}).as.d", left.code, right.code))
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
                let local = self.fresh(&format!("v_{}_", c::ident(&name.text)));
                out.line(format!("RV {local};"));
                quick.locals.insert(key(name.span), local);
            }
        }
        // Once more, now that it's known what has to be a decimal.
        let quick = self.quick_lines(lines, quick);

        let mut tests = vec!["RV_QUICK".to_string()];
        tests.extend(quick.tests.iter().cloned());
        for (place, _) in &quick.read {
            tests.push(if quick.decimals.contains(place) {
                format!("{place}.kind == RV_DECIMAL")
            } else {
                format!("rv_is_number({place})")
            });
        }
        out.open(format!("if (RV_LIKELY({})) {{", tests.join(" && ")));
        for (place, number) in &quick.read {
            if let Some(number) = number {
                out.line(format!("double {number} = {};", as_double(place, quick.decimals.contains(place))));
            }
        }
        for line in &quick.lines {
            out.line(line);
        }
        out.indent -= 1;
        out.open("} else {");
        self.ready.extend(quick.locals);
        for stmt in lines {
            self.statement_with(stmt, out, early);
        }
        out.close("}");
        (count, true)
    }

    /// Writes lines that are known to fit.
    fn quick_lines(&self, lines: &[Stmt], before: Quick) -> Quick {
        let mut quick = Quick { locals: before.locals, decimals: before.decimals, ..Quick::default() };
        for stmt in lines {
            self.quick_line(stmt, &mut quick).expect("it fitted the first time");
        }
        quick
    }

    /// One line with plain C numbers, or None when it can't be.
    fn quick_line(&self, stmt: &Stmt, quick: &mut Quick) -> Option<()> {
        match &stmt.kind {
            StmtKind::Let { name, value, kind: None, .. } => {
                let decl = key(name.span);
                if self.captures.captured.contains(&decl) || self.captures.fields.contains_key(&decl) {
                    return None;
                }
                let value = self.quick_number(value, quick)?;
                let place = quick.locals.get(&decl).cloned().unwrap_or_default();
                self.quick_name(&name.text, place, value, quick)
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
                    value = quick.operator(op, before, value, &self.rw(target.span))?;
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
                        self.quick_name(name, place, value, quick)
                    }
                    ExprKind::Field { target: record, name } if value.decimal => {
                        let (record, field) = self.quick_field(record, name, quick)?;
                        if !self.likely[&name.text].takes_numbers {
                            return None;
                        }
                        quick.test(format!("!{record}.as.r->locked"));
                        quick.lines.push(format!("{field} = rv_decimal({});", value.code));
                        Some(())
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Gives a name its value.
    fn quick_name(&self, name: &str, place: String, value: Number, quick: &mut Quick) -> Option<()> {
        if !value.decimal {
            return None;
        }
        let number = quick.keep(&value.code);
        quick.lines.push(format!("{place} = rv_decimal({number});"));
        quick.made.insert(name.to_string(), (place, number));
        Some(())
    }

    fn quick_number(&self, expr: &Expr, quick: &mut Quick) -> Option<Number> {
        match &expr.kind {
            ExprKind::Decimal(n) => Some(Number::decimal(c::double(*n))),
            ExprKind::Whole(n) => Some(Number { code: format!("(double){n}LL"), decimal: false, from: None }),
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
                        quick.read.push((place.clone(), Some(number.clone())));
                        number
                    }
                };
                Some(quick.from(number, place, holds))
            }
            ExprKind::Field { target, name } => {
                let (_, field) = self.quick_field(target, name, quick)?;
                if !quick.read.iter().any(|(read, _)| *read == field) {
                    quick.read.push((field.clone(), None));
                }
                let code = as_double(&field, quick.decimals.contains(&field));
                Some(quick.from(code, field, Holds::Anything))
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
                quick.operator(*op, left, right, &self.rw(expr.span))
            }
            ExprKind::Call { func, args } => {
                let Some(Callee::Builtin(b)) = self.checked.calls.get(&key(expr.span)) else { return None };
                let (ExprKind::Field { name, .. }, [arg]) = (&func.kind, args.as_slice()) else { return None };
                let math = rove_library::catalog::module_of(b).is_some_and(|m| m.name == "math");
                if !math || !GIVES_DECIMAL.contains(&b.name) {
                    return None;
                }
                let number = self.quick_number(arg, quick)?;
                quick.insist(&number)?;
                quick.operators += 1;
                let w = self.rw(name.span);
                Some(Number::decimal(quick.keep(&format!("rv_math_{}(rv_decimal({}), {w}).as.d", b.name, number.code))))
            }
            _ => None,
        }
    }

    /// `p.score`: the C for `p`, and for the field in it.
    fn quick_field(&self, target: &Expr, name: &Name, quick: &mut Quick) -> Option<(String, String)> {
        let ExprKind::Name(record) = &target.kind else { return None };
        if quick.made.contains_key(record) {
            return None;
        }
        let record = self.place_of_value(record)?;
        let place = self.likely.get(&name.text)?;
        quick.test(format!("{} == &{}", self.its_type(target, &record), place.c_type));
        let field = format!("{record}.as.r->fields[{}]", place.index);
        Some((record, field))
    }
}

/// The C for the number in a place.
fn as_double(place: &str, decimal: bool) -> String {
    if decimal {
        format!("{place}.as.d")
    } else {
        format!("rv_mostly_double({place})")
    }
}
