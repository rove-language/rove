//! Lines that would stop the program, whenever they run.
//!
//! `let days = ["Mon", "Tue"]` and then `days[2]` has no mistake in how
//! it's written, but it can only ever stop. `rove check` says so,
//! before anything runs, and counts it as a mistake. `rove run` still runs
//! the program, because the line may never be reached.
//!
//! Only what is certain counts: values written out in the file under a
//! `let` name, which never change, and loops that count up to a list's own
//! length, whatever the list holds. Code that known values keep from
//! running (`if days.length > 5:`) isn't looked at, and neither is a
//! function with no name, which is how `attempt` is handed something that
//! may stop.
//!
//! selfhost/checker.rv does the same, in the same order.

use super::*;
use crate::changes::{can_leave, names_made};
use crate::results::{all_functions, called, expressions, parts};
use rove_reader::lower::blocks;
use rove_reader::show::show_expr;

/// Whole numbers past this aren't worked with, so nothing gets too big.
const BIG: i64 = 1_000_000_000;

/// What is known about a value.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Known<'a> {
    Whole(i64),
    Bool(bool),
    Text(&'a str),
    /// A list of this many items.
    List(i64),
    /// A list that can change, so only that it's a list.
    SomeList,
    /// A dictionary with every key written out as text.
    Dict(&'a [(Expr, Expr)]),
}

type Names<'a> = HashMap<&'a str, Known<'a>>;

/// `followed`: can every call to this function be seen in the file?
pub(super) fn find_certain(statements: &[Stmt], info: &Checked, followed: impl Fn(&Key) -> bool) -> Vec<RoveError> {
    let mut functions = Vec::new();
    all_functions(statements, &mut functions);
    let mut shared = HashSet::new();
    for f in &functions {
        let mut own: HashSet<&str> = f.params.iter().map(|p| p.name.text.as_str()).collect();
        names_made(&f.body, &mut own);
        let mut met = HashSet::new();
        met_whole(&f.body, &mut met);
        shared.extend(met.difference(&own).copied());
    }
    let mut assigned = HashSet::new();
    names_assigned(statements, &mut assigned);
    let functions = functions.into_iter().map(|f| (key(f.name.span), f)).collect();
    let mut calls: HashMap<Key, usize> = HashMap::new();
    for callee in info.calls.values() {
        if let Callee::User(k) = callee {
            *calls.entry(*k).or_default() += 1;
        }
    }
    let mut walk = Walk {
        info,
        functions,
        shared,
        assigned,
        lists: HashMap::new(),
        given: HashSet::new(),
        told: HashSet::new(),
        notes: Vec::new(),
    };
    // Once to see which functions are only ever given lists, and once more
    // knowing that.
    walk.block(statements, HashMap::new());
    walk.given = walk.lists.iter().filter(|((f, _), n)| followed(f) && calls.get(f) == Some(n)).map(|(k, _)| *k).collect();
    walk.told.clear();
    walk.notes.clear();
    walk.block(statements, HashMap::new());
    walk.notes
}

/// Names these lines give a new value with `=` or the like.
pub(super) fn names_assigned<'a>(statements: &'a [Stmt], out: &mut HashSet<&'a str>) {
    for stmt in statements {
        if let Some(name) = assigns(stmt) {
            out.insert(name);
        }
        for block in blocks(stmt) {
            names_assigned(block, out);
        }
    }
}

fn assigns(stmt: &Stmt) -> Option<&str> {
    match &stmt.kind {
        StmtKind::Assign { target: Expr { kind: ExprKind::Name(name), .. }, .. } => Some(name),
        _ => None,
    }
}

/// The names used in these lines in a way that could change how long what
/// they hold is: anything but reading `xs[i]` or `xs.length`.
fn met_whole<'a>(statements: &'a [Stmt], out: &mut HashSet<&'a str>) {
    for stmt in statements {
        for expr in expressions(stmt) {
            met_whole_in(expr, out);
        }
        // `d[key] = 1` can make a dictionary longer.
        if let StmtKind::Assign { target, .. } = &stmt.kind {
            if let ExprKind::Index { target, .. } = &target.kind {
                if let ExprKind::Name(name) = &target.kind {
                    out.insert(name);
                }
            }
        }
        for block in blocks(stmt) {
            met_whole(block, out);
        }
    }
}

fn met_whole_in<'a>(expr: &'a Expr, out: &mut HashSet<&'a str>) {
    match &expr.kind {
        ExprKind::Name(name) => {
            out.insert(name);
        }
        ExprKind::Lambda { body, .. } => met_whole_in(body, out),
        ExprKind::Index { target, index } if matches!(target.kind, ExprKind::Name(_)) => met_whole_in(index, out),
        ExprKind::Field { target, name } if matches!(target.kind, ExprKind::Name(_)) && name.text == "length" => {}
        _ => parts(expr).into_iter().for_each(|part| met_whole_in(part, out)),
    }
}

/// Every `xs[i]` that is read whenever `expr` is worked out.
fn surely_read<'a>(expr: &'a Expr, out: &mut Vec<&'a Expr>) {
    match &expr.kind {
        ExprKind::Binary { op: BinaryOp::And | BinaryOp::Or | BinaryOp::OrElse, left, .. } => surely_read(left, out),
        ExprKind::IfValue { condition, .. } => surely_read(condition, out),
        _ => {
            if matches!(expr.kind, ExprKind::Index { .. }) {
                out.push(expr);
            }
            parts(expr).into_iter().for_each(|part| surely_read(part, out));
        }
    }
}

fn in_reach(n: i64) -> Option<i64> {
    (-BIG..=BIG).contains(&n).then_some(n)
}

fn length(value: Known) -> Option<i64> {
    match value {
        Known::List(n) => Some(n),
        Known::Text(text) => Some(text.chars().count() as i64),
        Known::Dict(pairs) => Some(pairs.len() as i64),
        _ => None,
    }
}

/// What `expr` comes to, when that's certain.
fn value<'a>(expr: &'a Expr, names: &Names<'a>) -> Option<Known<'a>> {
    match &expr.kind {
        ExprKind::Whole(n) => in_reach(*n).map(Known::Whole),
        ExprKind::Bool(b) => Some(Known::Bool(*b)),
        ExprKind::Text(text) => Some(Known::Text(text)),
        ExprKind::Name(name) => names.get(name.as_str()).copied(),
        ExprKind::List(items) => Some(Known::List(items.len() as i64)),
        ExprKind::Dict(pairs) if pairs.iter().all(|(k, _)| matches!(k.kind, ExprKind::Text(_))) => {
            Some(Known::Dict(pairs))
        }
        ExprKind::Range { start, end } => match (value(start, names)?, value(end, names)?) {
            (Known::Whole(a), Known::Whole(b)) => Some(Known::List((b - a + 1).max(0))),
            _ => None,
        },
        ExprKind::Field { target, name } if name.text == "length" => {
            length(value(target, names)?).map(Known::Whole)
        }
        ExprKind::Unary { op, operand } => match (op, value(operand, names)?) {
            (UnaryOp::Negative, Known::Whole(n)) => Some(Known::Whole(-n)),
            (UnaryOp::Not, Known::Bool(b)) => Some(Known::Bool(!b)),
            _ => None,
        },
        ExprKind::Binary { op, left, right } => {
            let left = value(left, names);
            // The left side can be enough.
            match (op, left?) {
                (BinaryOp::And, Known::Bool(false)) => return Some(Known::Bool(false)),
                (BinaryOp::Or, Known::Bool(true)) => return Some(Known::Bool(true)),
                _ => {}
            }
            match (left?, value(right, names)?) {
                (Known::Whole(a), Known::Whole(b)) => match op {
                    BinaryOp::Add => in_reach(a + b).map(Known::Whole),
                    BinaryOp::Subtract => in_reach(a - b).map(Known::Whole),
                    BinaryOp::Multiply => in_reach(a * b).map(Known::Whole),
                    BinaryOp::Equal => Some(Known::Bool(a == b)),
                    BinaryOp::NotEqual => Some(Known::Bool(a != b)),
                    BinaryOp::Less => Some(Known::Bool(a < b)),
                    BinaryOp::LessOrEqual => Some(Known::Bool(a <= b)),
                    BinaryOp::Greater => Some(Known::Bool(a > b)),
                    BinaryOp::GreaterOrEqual => Some(Known::Bool(a >= b)),
                    _ => None,
                },
                (Known::Text(a), Known::Text(b)) => match op {
                    BinaryOp::Equal => Some(Known::Bool(a == b)),
                    BinaryOp::NotEqual => Some(Known::Bool(a != b)),
                    _ => None,
                },
                (Known::Bool(a), Known::Bool(b)) => match op {
                    BinaryOp::And | BinaryOp::Or => Some(Known::Bool(b)),
                    BinaryOp::Equal => Some(Known::Bool(a == b)),
                    BinaryOp::NotEqual => Some(Known::Bool(a != b)),
                    _ => None,
                },
                _ => None,
            }
        }
        _ => None,
    }
}

/// `i`, `i + 1` or `i - 2`: how far it is from `i`.
fn away_from(expr: &Expr, name: &str) -> Option<i64> {
    match &expr.kind {
        ExprKind::Name(n) if n == name => Some(0),
        ExprKind::Binary { op, left, right } => match (op, &right.kind) {
            (BinaryOp::Add, ExprKind::Whole(n)) => in_reach(*n).and_then(|n| Some(away_from(left, name)? + n)),
            (BinaryOp::Subtract, ExprKind::Whole(n)) => in_reach(*n).and_then(|n| Some(away_from(left, name)? - n)),
            _ => None,
        },
        _ => None,
    }
}

/// How far `expr` is from the length of `list`: 0 for `xs.length`, -1 for
/// `xs.length - 1`.
fn away_from_length(expr: &Expr, list: &str, names: &Names) -> Option<i64> {
    match &expr.kind {
        ExprKind::Field { target, name } if name.text == "length" => {
            if matches!(&target.kind, ExprKind::Name(n) if n == list) {
                return Some(0);
            }
        }
        ExprKind::Binary { op, left, right } => {
            if let (BinaryOp::Add | BinaryOp::Subtract, ExprKind::Whole(n)) = (op, &right.kind) {
                if let (Some(away), Some(n)) = (away_from_length(left, list, names), in_reach(*n)) {
                    return Some(if *op == BinaryOp::Add { away + n } else { away - n });
                }
            }
        }
        _ => {}
    }
    match (value(expr, names)?, length(*names.get(list)?)?) {
        (Known::Whole(n), length) => Some(n - length),
        _ => None,
    }
}

/// `xs.length`, `xs.length - 1` or `xs.length + 1`.
fn from_length(list: &str, away: i64) -> String {
    match away {
        0 => format!("{list}.length"),
        n if n < 0 => format!("{list}.length - {}", -n),
        n => format!("{list}.length + {n}"),
    }
}

/// An expression as it's written, without brackets around all of it.
pub(super) fn written(expr: &Expr) -> String {
    let text = show_expr(expr);
    match expr.kind {
        ExprKind::Binary { .. } | ExprKind::Unary { .. } | ExprKind::Range { .. } | ExprKind::IfValue { .. } => {
            text[1..text.len() - 1].to_string()
        }
        _ => text,
    }
}

fn shown(value: Known) -> String {
    match value {
        Known::Whole(n) => n.to_string(),
        Known::Bool(b) => b.to_string(),
        Known::Text(text) => format!("\"{text}\""),
        Known::List(0) => "[]".into(),
        Known::List(_) | Known::SomeList => "a list".into(),
        Known::Dict(_) => "a dictionary".into(),
    }
}

/// `xs` for a list with a name, and `this list` for one without.
fn naming(expr: &Expr, otherwise: &str) -> String {
    match &expr.kind {
        ExprKind::Name(name) => name.clone(),
        _ => otherwise.to_string(),
    }
}

/// A loop that counts: `for i in 0...xs.length:` or `while i < xs.length:`.
struct Counting<'a> {
    name: &'a str,
    start: Option<i64>,
    end: &'a Expr,
    /// The last value is one below `end`, as for `while i < end`.
    below: bool,
    body: &'a [Stmt],
    /// The start as it's written, for a `for` loop.
    from: Option<&'a Expr>,
}

struct Walk<'a> {
    info: &'a Checked,
    functions: HashMap<Key, &'a Function>,
    /// Names from outside a function that it could change the length of.
    shared: HashSet<&'a str>,
    /// Names given a whole new value somewhere in the file.
    assigned: HashSet<&'a str>,
    /// For each value of each function: how many calls give it a list.
    lists: HashMap<(Key, usize), usize>,
    /// The ones that every call gives a list.
    given: HashSet<(Key, usize)>,
    told: HashSet<Key>,
    notes: Vec<RoveError>,
}

impl<'a> Walk<'a> {
    fn tell(&mut self, message: String, at: Span, fix: String) {
        if self.told.insert(key(at)) {
            self.notes.push(RoveError::new(message, at).with_fix(fix));
        }
    }

    fn block(&mut self, statements: &'a [Stmt], mut names: Names<'a>) {
        for (at, stmt) in statements.iter().enumerate() {
            for expr in expressions(stmt) {
                self.expr(expr, &names);
            }
            match &stmt.kind {
                StmtKind::Let { name, value: made, can_change, .. } => {
                    let known = value(made, &names);
                    names.remove(name.text.as_str());
                    match known {
                        Some(known) if !can_change => {
                            names.insert(&name.text, known);
                        }
                        Some(Known::List(_)) if !self.assigned.contains(name.text.as_str()) => {
                            names.insert(&name.text, Known::SomeList);
                        }
                        _ => {}
                    }
                }
                StmtKind::If { condition, body, else_body } => {
                    let known = value(condition, &names);
                    if known != Some(Known::Bool(false)) {
                        self.block(body, names.clone());
                    }
                    if known != Some(Known::Bool(true)) {
                        if let Some(else_body) = else_body {
                            self.block(else_body, names.clone());
                        }
                    } else if body.last().is_some_and(leaves) {
                        // Nothing after this ever runs.
                        return;
                    }
                }
                StmtKind::For { name, items, body } => {
                    if value(items, &names).and_then(length) != Some(0) {
                        if let ExprKind::Range { start, end } = &items.kind {
                            let first = match value(start, &names) {
                                Some(Known::Whole(n)) => Some(n),
                                _ => None,
                            };
                            let loop_ =
                                Counting { name: &name.text, start: first, end, below: false, body, from: Some(start) };
                            self.counting(&loop_, &names);
                        }
                        let mut inside = names.clone();
                        inside.remove(name.text.as_str());
                        self.block(body, inside);
                    }
                }
                StmtKind::While { condition, body } => {
                    if value(condition, &names) != Some(Known::Bool(false)) {
                        if let ExprKind::Binary { op: op @ (BinaryOp::Less | BinaryOp::LessOrEqual), left, right } =
                            &condition.kind
                        {
                            if let ExprKind::Name(name) = &left.kind {
                                if steps_by_one(body, name) {
                                    let start = started_at(&statements[..at], name);
                                    let below = *op == BinaryOp::Less;
                                    let loop_ = Counting { name, start, end: right, below, body, from: None };
                                    self.counting(&loop_, &names);
                                }
                            }
                        }
                        self.block(body, names.clone());
                    }
                }
                StmtKind::Function(f) => {
                    names.remove(f.name.text.as_str());
                    let mut inside = names.clone();
                    for (i, param) in f.params.iter().enumerate() {
                        let name = param.name.text.as_str();
                        inside.remove(name);
                        let says = param.kind.as_ref().is_some_and(|k| k.text == "list") && !param.or_nothing();
                        if (says || self.given.contains(&(key(f.name.span), i))) && !self.assigned.contains(name) {
                            inside.insert(name, Known::SomeList);
                        }
                    }
                    self.block(&f.body, inside);
                }
                StmtKind::Match { subject, arms } => {
                    // Which case a known value picks isn't worked out.
                    if value(subject, &names).is_none() {
                        for arm in arms {
                            let mut inside = names.clone();
                            for name in arm.pattern.names() {
                                inside.remove(name.text.as_str());
                            }
                            self.block(&arm.body, inside);
                        }
                    }
                }
                _ => {
                    for block in blocks(stmt) {
                        self.block(block, names.clone());
                    }
                }
            }
            if leaves(stmt) {
                return;
            }
        }
    }

    fn expr(&mut self, expr: &'a Expr, names: &Names<'a>) {
        match &expr.kind {
            ExprKind::Binary { op, left, right } => {
                self.expr(left, names);
                let known = value(left, names);
                let enough = match op {
                    BinaryOp::And => known == Some(Known::Bool(false)),
                    BinaryOp::Or => known == Some(Known::Bool(true)),
                    _ => false,
                };
                if !enough {
                    self.expr(right, names);
                }
                // `/ 0` written out is a mistake of its own.
                if matches!(op, BinaryOp::Divide | BinaryOp::Remainder)
                    && !self.info.operators
                    && !matches!(right.kind, ExprKind::Whole(_))
                    && value(right, names) == Some(Known::Whole(0))
                {
                    self.tell(
                        format!("{} is 0 here, and nothing can be divided by zero, so this line would stop the program.", written(right)),
                        expr.span,
                        "divide by something else, or check for 0 first.".into(),
                    );
                }
                return;
            }
            ExprKind::IfValue { condition, yes, no } => {
                self.expr(condition, names);
                let known = value(condition, names);
                if known != Some(Known::Bool(false)) {
                    self.expr(yes, names);
                }
                if known != Some(Known::Bool(true)) {
                    self.expr(no, names);
                }
                return;
            }
            ExprKind::Index { target, index } => self.position(expr, target, index, names),
            ExprKind::Call { args, .. } => self.call(expr, args, names),
            _ => {}
        }
        for part in parts(expr) {
            self.expr(part, names);
        }
    }

    /// `xs[3]`, when how long xs is and the position are both known.
    fn position(&mut self, expr: &Expr, target: &'a Expr, index: &'a Expr, names: &Names<'a>) {
        let (Some(whole), Some(at)) = (value(target, names), value(index, names)) else { return };
        if let (Known::Dict(pairs), Known::Text(wanted)) = (whole, at) {
            let keys: Vec<&str> = pairs
                .iter()
                .filter_map(|(k, _)| match &k.kind {
                    ExprKind::Text(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            if !keys.contains(&wanted) {
                let fix = if keys.is_empty() {
                    "it has no keys at all.".to_string()
                } else {
                    let shown: Vec<String> = keys.iter().map(|k| format!("\"{k}\"")).collect();
                    format!("its keys are: {}", shown.join(", "))
                };
                self.tell(
                    format!(
                        "there's no key \"{wanted}\" in {}, so this line would stop the program.",
                        naming(target, "this dictionary")
                    ),
                    expr.span,
                    fix,
                );
            }
            return;
        }
        let (Known::List(_) | Known::Text(_), Known::Whole(at)) = (whole, at) else { return };
        let Some(length) = length(whole) else { return };
        if at >= -length && at < length {
            return;
        }
        let what = if matches!(whole, Known::Text(_)) { "this text" } else { "this list" };
        let holds = match length {
            0 => "it's empty.".to_string(),
            1 => "it has 1 item, at position 0.".to_string(),
            n => format!("it has {n} items, at positions 0 to {}.", n - 1),
        };
        self.tell(
            format!("there's no item at position {at} in {}, so this line would stop the program.", naming(target, what)),
            expr.span,
            holds,
        );
    }

    fn call(&mut self, expr: &Expr, args: &'a [Expr], names: &Names<'a>) {
        match self.info.calls.get(&key(expr.span)) {
            Some(Callee::Builtin(b)) if ["average", "max", "min"].contains(&b.name) => {
                if args.len() == 1 && value(&args[0], names) == Some(Known::List(0)) {
                    let what = match b.name {
                        "average" => "average",
                        "max" => "biggest item",
                        _ => "smallest item",
                    };
                    self.tell(
                        format!("an empty list has no {what}, so this line would stop the program."),
                        expr.span,
                        "check .length first, or give it a list with something in it.".into(),
                    );
                }
            }
            Some(Callee::User(k)) => {
                for (i, arg) in args.iter().enumerate() {
                    if matches!(value(arg, names), Some(Known::List(_) | Known::SomeList)) {
                        *self.lists.entry((*k, i)).or_default() += 1;
                    }
                }
                if let Some(f) = self.functions.get(k).copied() {
                    self.needs(expr, f, args, names);
                }
            }
            _ => {}
        }
    }

    /// Does this call break one of the function's `needs` lines?
    fn needs(&mut self, expr: &Expr, f: &'a Function, args: &'a [Expr], names: &Names<'a>) {
        if !f.needs_line() {
            return;
        }
        let mut given: Names = HashMap::new();
        let mut told = HashSet::new();
        for (i, arg) in args.iter().enumerate() {
            let (name, arg) = match &arg.kind {
                ExprKind::Named { name, value } => (name.text.as_str(), &**value),
                _ => match f.params.get(i) {
                    Some(param) => (param.name.text.as_str(), arg),
                    None => return,
                },
            };
            told.insert(name);
            if let Some(known) = value(arg, names) {
                given.insert(name, known);
            }
        }
        for param in &f.params {
            let name = param.name.text.as_str();
            if let (false, Some(default)) = (told.contains(name), &param.default) {
                if let Some(known) = value(default, &given) {
                    given.insert(name, known);
                }
            }
        }
        for stmt in &f.body {
            let StmtKind::Promise { needs: true, condition, .. } = &stmt.kind else { continue };
            if value(condition, &given) != Some(Known::Bool(false)) {
                continue;
            }
            let mut but = String::new();
            if let ExprKind::Binary { left, right, .. } = &condition.kind {
                // The side that isn't written out is the one worth telling.
                for side in [left, right] {
                    let Some(known) = value(side, &given) else { continue };
                    if but.is_empty() && written(side) != shown(known) {
                        but = format!(", but {} is {}", written(side), shown(known));
                    }
                }
            }
            let name = called(expr);
            self.tell(
                format!("{name} needs {}{but} here, so this line would stop the program.", written(condition)),
                expr.span,
                format!("call {name} only when that's true. It says so on line {}.", stmt.span.line),
            );
            return;
        }
    }

    /// A loop that goes past the end of the list it counts through.
    fn counting(&mut self, loop_: &Counting<'a>, names: &Names<'a>) {
        let mut made = HashSet::new();
        names_made(loop_.body, &mut made);
        let mut met = HashSet::new();
        met_whole(loop_.body, &mut met);
        let mut stmts = loop_.body.iter();
        for stmt in stmts.by_ref() {
            let mut read = Vec::new();
            for expr in expressions(stmt) {
                surely_read(expr, &mut read);
            }
            for expr in read {
                self.goes_past(loop_, expr, names, &made, &met);
            }
            // After these, a line may not run, or may run with another i.
            let certain = matches!(stmt.kind, StmtKind::Let { .. } | StmtKind::Assign { .. } | StmtKind::Expr(_));
            if !certain || can_leave(stmt) || assigns(stmt) == Some(loop_.name) {
                return;
            }
        }
    }

    fn goes_past(
        &mut self,
        loop_: &Counting<'a>,
        expr: &'a Expr,
        names: &Names<'a>,
        made: &HashSet<&str>,
        met: &HashSet<&str>,
    ) {
        let ExprKind::Index { target, index } = &expr.kind else { return };
        let ExprKind::Name(list) = &target.kind else { return };
        let list = list.as_str();
        let Some(ahead) = away_from(index, loop_.name) else { return };
        let Some(end) = away_from_length(loop_.end, list, names) else { return };
        let last = if loop_.below { end - 1 } else { end };
        if last + ahead < 0 || made.contains(list) || (loop_.from.is_some() && made.contains(loop_.name)) {
            return;
        }
        let known = names.get(list).copied();
        let is_list = matches!(known, Some(Known::List(_) | Known::Text(_) | Known::SomeList));
        if matches!(known, Some(Known::Dict(_))) {
            return;
        }
        // A loop that never runs.
        if let (Some(start), Some(length)) = (loop_.start, known.and_then(length)) {
            if start > last + length {
                return;
            }
        }
        // What a `let` holds stays as long as it is.
        if matches!(known, None | Some(Known::SomeList)) && (met.contains(list) || self.shared.contains(list)) {
            return;
        }
        // It could be a dictionary with numbers for keys, starting at 1.
        // From 0 on, there are more positions than keys.
        if !is_list && loop_.start.is_none_or(|start| start > last) {
            return;
        }
        let name = loop_.name;
        let stop = -ahead;
        let fix = match loop_.from {
            Some(from) => {
                let from = if loop_.start == Some(1) && ahead == 0 { "0".to_string() } else { written(from) };
                format!(
                    "positions start at 0, and a range includes its end, so stop earlier:\n    for {name} in {from}...{}:",
                    from_length(list, stop - 1)
                )
            }
            None => format!(
                "positions start at 0, so the last one is {list}.length - 1:\n    while {name} < {}:",
                from_length(list, stop)
            ),
        };
        let at_end = match value(loop_.end, names) {
            _ if !loop_.below => written(loop_.end),
            Some(Known::Whole(end)) => (end - 1).to_string(),
            _ => from_length(list, last),
        };
        self.tell(
            format!(
                "when this loop gets to its end, {name} is {at_end}, and {list}[{}] is past the last item.",
                written(index)
            ),
            expr.span,
            fix,
        );
    }
}

/// Nothing after this line, in the same block, runs.
fn leaves(stmt: &Stmt) -> bool {
    matches!(stmt.kind, StmtKind::Return { .. } | StmtKind::Break | StmtKind::Continue)
}

/// Is `i += 1`, once and not inside anything, all that changes `name`?
fn steps_by_one(body: &[Stmt], name: &str) -> bool {
    fn count(statements: &[Stmt], name: &str) -> usize {
        statements
            .iter()
            .map(|s| {
                let makes = match &s.kind {
                    StmtKind::Let { name: made, .. } | StmtKind::For { name: made, .. } => made.text == name,
                    _ => assigns(s) == Some(name),
                };
                makes as usize + blocks(s).into_iter().map(|b| count(b, name)).sum::<usize>()
            })
            .sum()
    }
    count(body, name) == 1
        && body.iter().any(|s| match &s.kind {
            StmtKind::Assign { op, value, .. } if assigns(s) == Some(name) => match op {
                AssignOp::Add => matches!(value.kind, ExprKind::Whole(1)),
                AssignOp::Set => away_from(value, name) == Some(1),
                _ => false,
            },
            _ => false,
        })
}

/// The whole number `name` was made with, in the lines before a loop.
fn started_at(before: &[Stmt], name: &str) -> Option<i64> {
    for stmt in before.iter().rev() {
        match &stmt.kind {
            StmtKind::Let { name: made, value, .. } if made.text == name => {
                return match value.kind {
                    ExprKind::Whole(n) => in_reach(n),
                    _ => None,
                };
            }
            StmtKind::Let { .. } | StmtKind::Expr(_) => {}
            StmtKind::Assign { .. } if assigns(stmt) != Some(name) => {}
            _ => return None,
        }
    }
    None
}
