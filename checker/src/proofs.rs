//! Promises that hold whatever whole numbers a function is given, and the
//! values that break the ones that don't. All without running anything.
//!
//! ```text
//! fn gap(a, b):
//!     promises result >= 0
//!     if a > b:
//!         return a - b
//!     return b - a
//! ```
//!
//! A run of `gap` is followed with `a` and `b` left open. Each `if` splits
//! it in two, and each side knows what the condition says: on one side
//! `a - b - 1 >= 0`, so `a - b`, which it gives back there, can't be less
//! than 0. When every way through the function keeps every promise, they
//! hold for every whole number. When one can break a promise, solving what's
//! known on that way gives values that do, and `rove check` shows them.
//!
//! Everything known is of the form `2a - 3b + 4 >= 0`, and one step does the
//! solving: adding up two of those so that a name drops out, until only
//! plain numbers are left. What can't be said that way, like `a * b`, is
//! unknown. Unknown never proves anything, and never breaks anything
//! either: a way that met something unknown isn't shown as an example.
//!
//! A loop can run any number of times, so what it changes is only known by
//! what stays true each time round. A list of likely facts is written down
//! (`total >= 0`, `i <= n`, what the promises say), and the ones that don't
//! hold at the start, or don't last a round, are crossed out until the rest
//! stand. A call is known by what the function promises, since that's
//! checked while the program runs; one that promises nothing is followed.
//!
//! Whole numbers are what `rove test` tries too. For decimals nothing is
//! said, because they round: `x + 1 > x` isn't true of a large decimal.
//!
//! selfhost/proofs.rv does the same, in the same order.

use super::*;
use crate::certain::{names_assigned, written};
use rove_reader::error::When;

/// Numbers past this aren't worked with, so nothing here gets too big.
const BIG: i64 = 1_000_000_000;
/// How much following one function is worth.
const STEPS: usize = 4000;
/// How many facts solving may make before it gives up.
const FACTS: usize = 200;
/// How deep calls are followed.
const DEEP: usize = 3;

/// A sum like `2a - 3b + 4`: how many of each number, in the order they
/// were met, and what's added.
#[derive(Debug, Clone, PartialEq)]
struct Sum {
    of: Vec<(usize, i64)>,
    more: i64,
}

impl Sum {
    fn just(more: i64) -> Sum {
        Sum { of: Vec::new(), more }
    }

    fn open(id: usize) -> Sum {
        Sum { of: vec![(id, 1)], more: 0 }
    }

    /// This, and `times` the other one. None when it gets too big.
    fn and(&self, times: i64, other: &Sum) -> Option<Sum> {
        let mut of = Vec::new();
        let (mut i, mut j) = (0, 0);
        while i < self.of.len() || j < other.of.len() {
            let a = self.of.get(i).copied();
            let b = other.of.get(j).copied();
            let (id, n) = match (a, b) {
                (Some((id, n)), None) => (id, n),
                (Some((id, n)), Some((with, _))) if id < with => (id, n),
                (Some((id, n)), Some((with, m))) if id == with => (id, n + times * m),
                (_, Some((with, m))) => (with, times * m),
                (None, None) => break,
            };
            i += usize::from(a.is_some_and(|a| a.0 == id));
            j += usize::from(b.is_some_and(|b| b.0 == id));
            if n != 0 {
                of.push((id, n));
            }
        }
        let more = self.more + times * other.more;
        let fits = more.abs() <= BIG && of.iter().all(|(_, n)| n.abs() <= BIG);
        fits.then_some(Sum { of, more })
    }

    fn times(&self, n: i64) -> Option<Sum> {
        Sum::just(0).and(n, self)
    }

    fn plus(&self, n: i64) -> Option<Sum> {
        self.and(1, &Sum::just(n))
    }

    /// How many of this number are in it.
    fn count(&self, id: usize) -> i64 {
        self.of.iter().find(|(with, _)| *with == id).map_or(0, |(_, n)| *n)
    }

    /// With some of its numbers replaced.
    fn with(&self, new: &[(usize, Sum)]) -> Option<Sum> {
        let mut out = Sum::just(self.more);
        for (id, n) in &self.of {
            let part = new.iter().find(|(with, _)| with == id).map_or_else(|| Sum::open(*id), |(_, s)| s.clone());
            out = out.and(*n, &part)?;
        }
        Some(out)
    }

    /// What it comes to for these numbers; one that isn't there is 0.
    fn at(&self, numbers: &[(usize, i64)]) -> i64 {
        let one = |id: usize| numbers.iter().find(|(with, _)| *with == id).map_or(0, |(_, v)| *v);
        self.more + self.of.iter().map(|(id, n)| n * one(*id)).sum::<i64>()
    }

    /// `2a - 5 >= 0` says as much as `a - 3 >= 0` for whole numbers.
    fn tightened(&self) -> Sum {
        let by = self.of.iter().fold(0, |by, (_, n)| common(by, n.abs()));
        if by < 2 {
            return self.clone();
        }
        Sum { of: self.of.iter().map(|(id, n)| (*id, n / by)).collect(), more: self.more.div_euclid(by) }
    }
}

/// The largest number that divides both.
fn common(a: i64, b: i64) -> i64 {
    if b == 0 {
        a
    } else {
        common(b, a % b)
    }
}

/// Can all of these be 0 or more at once?
enum Solved {
    No,
    /// Yes, for these numbers.
    Yes(Vec<(usize, i64)>),
    Unsure,
}

fn solve(facts: &[Sum]) -> Solved {
    let mut left = Vec::new();
    for fact in facts {
        if !keep(&mut left, fact.tightened()) {
            return Solved::No;
        }
    }
    // Take the numbers out one at a time, the one that makes the fewest new
    // facts first, and remember what was said about each.
    let mut taken: Vec<(usize, Vec<Sum>)> = Vec::new();
    let mut lost = false;
    while let Some(id) = easiest(&left) {
        let (about, mut rest): (Vec<Sum>, Vec<Sum>) = left.into_iter().partition(|f| f.count(id) != 0);
        for low in about.iter().filter(|f| f.count(id) > 0) {
            for high in about.iter().filter(|f| f.count(id) < 0) {
                let both = low.times(-high.count(id)).and_then(|l| l.and(low.count(id), high));
                match both {
                    Some(both) => {
                        if !keep(&mut rest, both.tightened()) {
                            return Solved::No;
                        }
                    }
                    None => lost = true,
                }
            }
        }
        if rest.len() > FACTS {
            return Solved::Unsure;
        }
        taken.push((id, about));
        left = rest;
    }
    if lost {
        return Solved::Unsure;
    }
    // Then give each a value, last one first, as near to 0 as it can be.
    let mut numbers: Vec<(usize, i64)> = Vec::new();
    for (id, about) in taken.iter().rev() {
        let (mut low, mut high) = (-BIG, BIG);
        for fact in about {
            let n = fact.count(*id);
            let rest = fact.at(&numbers);
            if n > 0 {
                low = low.max(-rest.div_euclid(n));
            } else {
                high = high.min(rest.div_euclid(-n));
            }
        }
        if low > high {
            return Solved::Unsure;
        }
        numbers.push((*id, 0.max(low).min(high)));
    }
    if facts.iter().all(|f| f.at(&numbers) >= 0) {
        Solved::Yes(numbers)
    } else {
        Solved::Unsure
    }
}

/// Adds a fact, unless one like it says as much. False: it can't be.
fn keep(facts: &mut Vec<Sum>, new: Sum) -> bool {
    if new.of.is_empty() {
        return new.more >= 0;
    }
    match facts.iter_mut().find(|f| f.of == new.of) {
        Some(old) => old.more = old.more.min(new.more),
        None => facts.push(new),
    }
    true
}

fn easiest(facts: &[Sum]) -> Option<usize> {
    let mut ids: Vec<usize> = Vec::new();
    for (id, _) in facts.iter().flat_map(|f| &f.of) {
        if !ids.contains(id) {
            ids.push(*id);
        }
    }
    ids.sort();
    let mut best = None;
    let mut fewest = 0;
    for id in ids {
        let low = facts.iter().filter(|f| f.count(id) > 0).count();
        let high = facts.iter().filter(|f| f.count(id) < 0).count();
        if best.is_none() || low * high < fewest {
            best = Some(id);
            fewest = low * high;
        }
    }
    best
}

fn possible(facts: &[Sum]) -> bool {
    !matches!(solve(facts), Solved::No)
}

/// Whether these facts make sure that this is 0 or more.
fn sure(facts: &[Sum], goal: &Sum) -> bool {
    let Some(not) = goal.times(-1).and_then(|g| g.plus(-1)) else { return false };
    let mut facts = facts.to_vec();
    facts.push(not);
    !possible(&facts)
}

#[derive(Debug, Clone, PartialEq)]
enum Val {
    Whole(Sum),
    Bool(bool),
    Nothing,
    /// `ok(value)`
    Ok(Box<Val>),
    /// `err(...)`
    Err,
    Unknown,
}

/// One way through a function, as far as it has been followed.
#[derive(Debug, Clone)]
struct Way {
    /// The names it has, the newest last.
    names: Vec<(String, Val)>,
    /// What's known: each of these is 0 or more.
    facts: Vec<Sum>,
    /// Products that were met: the two that were multiplied, and the number
    /// that stands for what they come to.
    products: Vec<(Sum, Sum, Sum)>,
    /// Nothing unknown was met, so numbers that fit the facts really do
    /// lead this way.
    exact: bool,
}

impl Way {
    fn vaguely(mut self) -> Way {
        self.exact = false;
        self
    }

    fn knowing(&self, new: &[Sum]) -> Option<Way> {
        let mut way = self.clone();
        way.facts.extend_from_slice(new);
        possible(&way.facts).then_some(way)
    }
}

/// Where the ways through some lines end up.
#[derive(Default)]
struct Ends {
    /// Past the last line.
    next: Vec<Way>,
    /// At a `return`, with what's given back.
    gives: Vec<(Way, Val)>,
    /// At a `break`, and at a `continue`.
    breaks: Vec<Way>,
    again: Vec<Way>,
}

impl Ends {
    /// Names made in a block end with it.
    fn forget_past(&mut self, count: usize) {
        for way in self.next.iter_mut().chain(&mut self.breaks).chain(&mut self.again) {
            way.names.truncate(count);
        }
    }

    fn add(&mut self, more: Ends) {
        self.next.extend(more.next);
        self.also(more.gives, more.breaks, more.again);
    }

    fn also(&mut self, gives: Vec<(Way, Val)>, breaks: Vec<Way>, again: Vec<Way>) {
        self.gives.extend(gives);
        self.breaks.extend(breaks);
        self.again.extend(again);
    }
}

/// What makes a loop go round.
enum Round<'a> {
    While(&'a Expr),
    /// A counter, the name at this place, up to and including a number.
    UpTo(usize, Sum),
    /// Something else, any number of times.
    Any,
}

struct Prover<'a> {
    info: &'a Checked,
    functions: Vec<&'a Function>,
    /// Numbers under a `let` at the top of the file.
    constants: Vec<(String, Val)>,
    /// Functions sure to give back a whole number when given only those.
    give_whole: Vec<String>,
    /// The numbers met so far, by how many they are.
    met: usize,
    steps: usize,
    /// The function being looked at, then the calls being followed.
    inside: Vec<&'a Function>,
    /// What it was given.
    given: Vec<(String, Val)>,
    /// Whether to say what was found.
    telling: bool,
    notes: Vec<RoveError>,
}

/// The notes, and the functions whose promises hold for every whole number.
/// Only `rove check` asks: a program runs just the same.
pub fn find_proofs(statements: &[Stmt], info: &Checked) -> (Vec<RoveError>, Vec<String>) {
    let mut prover = Prover {
        info,
        functions: Vec::new(),
        constants: Vec::new(),
        give_whole: Vec::new(),
        met: 0,
        steps: 0,
        inside: Vec::new(),
        given: Vec::new(),
        telling: false,
        notes: Vec::new(),
    };
    for stmt in statements {
        match &stmt.kind {
            StmtKind::Function(f) => prover.functions.push(f),
            StmtKind::Let { name, value, can_change: false, .. } => {
                if let Some(n) = written_out(value) {
                    prover.constants.push((name.text.clone(), Val::Whole(Sum::just(n))));
                }
            }
            _ => {}
        }
    }
    let says: Vec<&Function> = prover.functions.iter().filter(|f| says_something(f)).copied().collect();
    if says.is_empty() {
        return (Vec::new(), Vec::new());
    }
    // Which give back whole numbers? Believe they all do, and cross out
    // those that don't, until the rest stand.
    prover.give_whole = says.iter().map(|f| f.name.text.clone()).collect();
    loop {
        let before = prover.give_whole.len();
        for f in &says {
            if prover.give_whole.contains(&f.name.text) && !prover.gives_whole(f) {
                prover.give_whole.retain(|name| *name != f.name.text);
            }
        }
        if prover.give_whole.len() == before {
            break;
        }
    }
    prover.telling = true;
    let mut proved = Vec::new();
    for f in &says {
        if prover.keeps_promises(f) {
            proved.push(f.name.text.clone());
        }
    }
    (prover.notes, proved)
}

/// A whole number written out, like `12` or `-3`.
fn written_out(expr: &Expr) -> Option<i64> {
    match &expr.kind {
        ExprKind::Whole(n) if n.abs() <= BIG => Some(*n),
        ExprKind::Unary { op: UnaryOp::Negative, operand } => written_out(operand).map(|n| -n),
        _ => None,
    }
}

/// Does it have `needs` or `promises` lines?
fn says_something(f: &Function) -> bool {
    f.body.iter().any(|s| matches!(s.kind, StmtKind::Promise { needs: true, .. })) || makes_promises(f)
}

/// The function that checks its promises, which everything it gives back
/// goes through.
fn checks_name(f: &Function) -> String {
    format!("{}'s promises", f.name.text)
}

/// The value in `return f's promises(value, a, b)`.
fn through_checks<'a>(f: &Function, value: &'a Expr) -> Option<&'a Expr> {
    match &value.kind {
        ExprKind::Call { func, args } => match &func.kind {
            ExprKind::Name(name) if *name == checks_name(f) => args.first(),
            _ => None,
        },
        _ => None,
    }
}

/// The last line of one that makes promises always gives something back.
fn makes_promises(f: &Function) -> bool {
    match f.body.last().map(|s| &s.kind) {
        Some(StmtKind::Return { value: Some(value) }) => through_checks(f, value).is_some(),
        _ => false,
    }
}

impl<'a> Prover<'a> {
    fn promises_of(&self, f: &Function) -> Vec<&'a Stmt> {
        let name = checks_name(f);
        let checks = self.functions.iter().find(|g| g.name.text == name);
        checks.map_or(Vec::new(), |g| {
            g.body.iter().filter(|s| matches!(s.kind, StmtKind::Promise { .. })).collect()
        })
    }

    fn open(&mut self) -> Sum {
        self.met += 1;
        Sum::open(self.met)
    }

    /// Every way through a function given whole numbers, or None when
    /// there's too much to follow.
    fn ways(&mut self, f: &'a Function) -> Option<Vec<(Way, Val)>> {
        self.met = 0;
        self.steps = 0;
        let mut way = Way { names: Vec::new(), facts: Vec::new(), products: Vec::new(), exact: true };
        for param in &f.params {
            let whole = param.kind.as_ref().is_none_or(|k| k.text == "number" || k.text == "any");
            let value = if whole { Val::Whole(self.open()) } else { Val::Unknown };
            way.exact &= whole;
            way.names.push((param.name.text.clone(), value));
        }
        self.given = way.names.clone();
        self.inside = vec![f];
        let ends = self.lines(&f.body, vec![way]);
        (self.steps <= STEPS).then_some(ends.gives)
    }

    fn gives_whole(&mut self, f: &'a Function) -> bool {
        makes_promises(f)
            && self.ways(f).is_some_and(|ways| ways.iter().all(|(_, given)| matches!(given, Val::Whole(_))))
    }

    fn keeps_promises(&mut self, f: &'a Function) -> bool {
        let Some(ways) = self.ways(f) else { return false };
        let promises = self.promises_of(f);
        let mut kept = !promises.is_empty();
        let mut asked: Vec<(Way, Val)> = Vec::new();
        for (mut way, given) in ways {
            let result = match given {
                Val::Err => continue, // an error isn't held to them
                Val::Ok(value) => *value,
                value => value,
            };
            way.names = self.given.clone();
            way.names.push(("result".to_string(), result.clone()));
            asked.push((way, result));
        }
        for stmt in promises {
            let StmtKind::Promise { condition, .. } = &stmt.kind else { continue };
            let mut told = false;
            // The next promise is only looked at where this one is kept.
            let mut next = Vec::new();
            for (way, result) in asked {
                for (way, answer) in self.value(condition, way) {
                    if answer == Val::Bool(true) {
                        next.push((way, result.clone()));
                        continue;
                    }
                    kept = false;
                    if answer != Val::Bool(false) {
                        next.push((way.vaguely(), result.clone()));
                    } else if way.exact && !told {
                        if let Solved::Yes(numbers) = solve(&way.facts) {
                            told = true;
                            self.broken(f, stmt, &result, &numbers);
                        }
                    }
                }
            }
            asked = next;
        }
        kept && self.steps <= STEPS
    }

    /// "when a is 0 and b is 1", for what the function was given.
    fn when(&self, numbers: &[(usize, i64)]) -> String {
        let each: Vec<String> = self
            .given
            .iter()
            .filter_map(|(name, value)| match value {
                Val::Whole(sum) => Some(format!("{name} is {}", sum.at(numbers))),
                _ => None,
            })
            .collect();
        match &each[..] {
            [] => String::new(),
            [one] => format!(" when {one}"),
            [all @ .., last] => format!(" when {} and {last}", all.join(", ")),
        }
    }

    fn broken(&mut self, f: &Function, promise: &Stmt, result: &Val, numbers: &[(usize, i64)]) {
        let gives = match result {
            Val::Whole(sum) => sum.at(numbers).to_string(),
            Val::Bool(b) => b.to_string(),
            Val::Nothing => "nothing".to_string(),
            _ => return,
        };
        let when = self.when(numbers);
        self.note(
            format!("{} doesn't keep this promise{when}: it gives back {gives}.", f.name.text),
            promise.span,
            "change what it gives back, or add a needs line that rules those values out.".to_string(),
        );
    }

    // ---- Following lines ----

    fn lines(&mut self, statements: &'a [Stmt], ways: Vec<Way>) -> Ends {
        let mut ends = Ends { next: ways, ..Ends::default() };
        for stmt in statements {
            if ends.next.is_empty() {
                break;
            }
            for way in std::mem::take(&mut ends.next) {
                self.steps += 1;
                if self.steps > STEPS {
                    return Ends::default();
                }
                let more = self.line(stmt, way);
                ends.add(more);
            }
        }
        ends
    }

    fn block(&mut self, statements: &'a [Stmt], way: Way) -> Ends {
        let count = way.names.len();
        let mut ends = self.lines(statements, vec![way]);
        ends.forget_past(count);
        ends
    }

    fn line(&mut self, stmt: &'a Stmt, way: Way) -> Ends {
        let mut ends = Ends::default();
        match &stmt.kind {
            StmtKind::Let { name, value, .. } => {
                for (mut way, value) in self.value(value, way) {
                    way.names.push((name.text.clone(), value));
                    ends.next.push(way);
                }
            }
            StmtKind::Assign { target, op, value } => {
                let ExprKind::Name(name) = &target.kind else {
                    ends.next.push(way.vaguely());
                    return ends;
                };
                for (way, value) in self.value(value, way) {
                    let Some(at) = way.names.iter().rposition(|(with, _)| with == name) else {
                        ends.next.push(way); // it's outside the function
                        continue;
                    };
                    let old = way.names[at].1.clone();
                    let new = match op {
                        AssignOp::Set => vec![(way, value)],
                        AssignOp::Add => self.worked_out(BinaryOp::Add, old, value, way),
                        AssignOp::Subtract => self.worked_out(BinaryOp::Subtract, old, value, way),
                        AssignOp::Multiply => self.worked_out(BinaryOp::Multiply, old, value, way),
                        AssignOp::Divide => self.worked_out(BinaryOp::Divide, old, value, way),
                    };
                    for (mut way, value) in new {
                        way.names[at].1 = value;
                        ends.next.push(way);
                    }
                }
            }
            StmtKind::If { condition, body, else_body } => {
                for (way, yes) in self.whether(condition, way) {
                    if yes {
                        ends.add(self.block(body, way));
                    } else if let Some(else_body) = else_body {
                        ends.add(self.block(else_body, way));
                    } else {
                        ends.next.push(way);
                    }
                }
            }
            StmtKind::While { condition, body } => {
                ends.add(self.rounds(Round::While(condition), None, body, way));
            }
            StmtKind::For { name, items, body } => {
                let count = way.names.len();
                let ExprKind::Range { start, end } = &items.kind else {
                    return self.rounds(Round::Any, Some((&name.text, Val::Unknown)), body, way);
                };
                for (way, start) in self.value(start, way) {
                    for (mut way, end) in self.value(end, way) {
                        // The counter has a name nothing in the file can have.
                        let (round, item) = match (&start, end) {
                            (Val::Whole(_), Val::Whole(end)) => (Round::UpTo(count, end), Val::Nothing),
                            _ => (Round::Any, Val::Whole(self.open())),
                        };
                        way.names.push((String::new(), start.clone()));
                        ends.add(self.rounds(round, Some((&name.text, item)), body, way));
                    }
                }
                ends.forget_past(count);
            }
            StmtKind::Match { subject, arms } => {
                for (way, subject) in self.value(subject, way) {
                    let count = way.names.len();
                    let mut left = vec![way];
                    for arm in arms {
                        let mut missed = Vec::new();
                        for way in left {
                            for (way, fits) in self.fits(&arm.pattern, &subject, way) {
                                let ways = match &arm.guard {
                                    Some(guard) if fits => self.whether(guard, way),
                                    _ => vec![(way, fits)],
                                };
                                for (mut way, fits) in ways {
                                    if fits {
                                        ends.add(self.block(&arm.body, way));
                                    } else {
                                        way.names.truncate(count);
                                        missed.push(way);
                                    }
                                }
                            }
                        }
                        left = missed;
                    }
                    // One that fits no case stops the program.
                    ends.forget_past(count);
                }
            }
            StmtKind::Return { value } => {
                let Some(value) = value else {
                    ends.gives.push((way, Val::Nothing));
                    return ends;
                };
                let here = self.inside[self.inside.len() - 1];
                let value = through_checks(here, value).unwrap_or(value);
                ends.gives = self.value(value, way);
            }
            StmtKind::Break => ends.breaks.push(way),
            StmtKind::Continue => ends.again.push(way),
            StmtKind::Promise { condition, .. } => {
                // What it needs is checked at the call.
                ends.next = self.where_true(condition, way);
            }
            StmtKind::Expect { condition } => ends.next = self.where_true(condition, way),
            StmtKind::Using { body: Some(body), .. } => ends = self.block(body, way.vaguely()),
            StmtKind::Expr(expr) => {
                let ways = self.value(expr, way);
                ends.next.extend(ways.into_iter().map(|(way, _)| way));
            }
            // A function inside can change any name, whenever it's called.
            StmtKind::Function(_) => self.steps = STEPS + 1,
            _ => ends.next.push(way.vaguely()),
        }
        ends
    }

    /// The ways on which a condition is true.
    fn where_true(&mut self, condition: &'a Expr, way: Way) -> Vec<Way> {
        self.whether(condition, way).into_iter().filter(|(_, yes)| *yes).map(|(way, _)| way).collect()
    }

    /// Splits a way by a condition.
    fn whether(&mut self, condition: &'a Expr, way: Way) -> Vec<(Way, bool)> {
        let mut out = Vec::new();
        for (way, value) in self.value(condition, way) {
            if let Val::Bool(yes) = value {
                out.push((way, yes));
            } else {
                let way = way.vaguely();
                out.push((way.clone(), true));
                out.push((way, false));
            }
        }
        out
    }

    /// Splits a way by whether a value fits a case.
    fn fits(&mut self, pattern: &'a Pattern, subject: &Val, way: Way) -> Vec<(Way, bool)> {
        match &pattern.kind {
            PatternKind::Anything => vec![(way, true)],
            PatternKind::Bind(name) => {
                let mut way = way;
                way.names.push((name.text.clone(), subject.clone()));
                vec![(way, true)]
            }
            PatternKind::Value(value) => {
                let mut out = Vec::new();
                for (way, value) in self.value(value, way) {
                    out.extend(self.compared(BinaryOp::Equal, subject, &value, way));
                }
                out
            }
            PatternKind::Range(start, end) => {
                let mut out = Vec::new();
                for (way, start) in self.value(start, way) {
                    for (way, end) in self.value(end, way) {
                        for (way, above) in self.compared(BinaryOp::GreaterOrEqual, subject, &start, way) {
                            if above {
                                out.extend(self.compared(BinaryOp::LessOrEqual, subject, &end, way));
                            } else {
                                out.push((way, false));
                            }
                        }
                    }
                }
                out
            }
            PatternKind::Either(options) => {
                let mut out = Vec::new();
                let mut left = vec![way];
                for option in options {
                    let mut missed = Vec::new();
                    for way in left {
                        for (way, fits) in self.fits(option, subject, way) {
                            if fits {
                                out.push((way, true));
                            } else {
                                missed.push(way);
                            }
                        }
                    }
                    left = missed;
                }
                out.extend(left.into_iter().map(|way| (way, false)));
                out
            }
            _ => {
                let way = way.vaguely();
                let mut fits = way.clone();
                for name in pattern.names() {
                    fits.names.push((name.text.clone(), Val::Unknown));
                }
                vec![(fits, true), (way, false)]
            }
        }
    }

    // ---- Loops ----

    /// Every way out of a loop that `start` is about to begin. `item`: the
    /// name each round has, and what it is when it isn't the counter.
    fn rounds(&mut self, round: Round<'a>, item: Option<(&str, Val)>, body: &'a [Stmt], start: Way) -> Ends {
        let count = start.names.len();
        let mut assigned = HashSet::new();
        names_assigned(body, &mut assigned);
        let mut counts: Vec<usize> = Vec::new();
        let mut unknown: Vec<usize> = Vec::new();
        for at in 0..count {
            let (name, value) = &start.names[at];
            let newest = start.names.iter().rposition(|(with, _)| with == name) == Some(at);
            let counter = matches!(round, Round::UpTo(with, _) if with == at);
            if counter || (newest && assigned.contains(name.as_str())) {
                if matches!(value, Val::Whole(_)) {
                    counts.push(at);
                } else {
                    unknown.push(at);
                }
            }
        }
        'again: loop {
            if self.steps > STEPS {
                return Ends::default();
            }
            // Any round: what changes could be anything the facts allow.
            let mut any = start.clone().vaguely();
            for at in &unknown {
                any.names[*at].1 = Val::Unknown;
            }
            let mut ids = Vec::new();
            let mut first = Vec::new();
            for at in &counts {
                let open = self.open();
                ids.push(self.met);
                if let Val::Whole(was) = &start.names[*at].1 {
                    first.push((self.met, was.clone()));
                }
                any.names[*at].1 = Val::Whole(open);
            }
            let mut stay: Vec<Sum> = Vec::new();
            for fact in self.likely(&round, &any, &ids, &first) {
                if fact.with(&first).is_some_and(|at_first| sure(&start.facts, &at_first)) {
                    stay.push(fact);
                }
            }
            loop {
                let Some(known) = any.knowing(&stay) else { return Ends::default() };
                let mut out = Ends::default();
                let mut ends = Ends::default();
                for (mut way, goes_on) in self.goes_on(&round, known) {
                    if !goes_on {
                        out.next.push(way);
                        continue;
                    }
                    if let Some((name, value)) = &item {
                        let value = match &round {
                            Round::UpTo(at, _) => way.names[*at].1.clone(),
                            _ => value.clone(),
                        };
                        way.names.push((name.to_string(), value));
                    }
                    ends.add(self.lines(body, vec![way]));
                }
                if self.steps > STEPS {
                    return Ends::default();
                }
                ends.forget_past(count);
                let mut lasts = std::mem::take(&mut ends.next);
                lasts.append(&mut ends.again);
                if let Round::UpTo(at, _) = &round {
                    for way in &mut lasts {
                        if let Val::Whole(counter) = &way.names[*at].1 {
                            way.names[*at].1 = counter.plus(1).map_or(Val::Unknown, Val::Whole);
                        }
                    }
                }
                // Something that stops being a whole number is unknown.
                let odd = |at: &usize| lasts.iter().any(|way| !matches!(way.names[*at].1, Val::Whole(_)));
                if let Some(at) = counts.iter().copied().find(|at| odd(at)) {
                    counts.retain(|with| *with != at);
                    unknown.push(at);
                    continue 'again;
                }
                let before = stay.len();
                stay.retain(|fact| {
                    lasts.iter().all(|way| {
                        let mut then = Vec::new();
                        for (id, at) in ids.iter().zip(&counts) {
                            if let Val::Whole(value) = &way.names[*at].1 {
                                then.push((*id, value.clone()));
                            }
                        }
                        fact.with(&then).is_some_and(|after| sure(&way.facts, &after))
                    })
                });
                if stay.len() == before {
                    out.next.append(&mut ends.breaks);
                    out.gives = ends.gives;
                    return out;
                }
            }
        }
    }

    fn goes_on(&mut self, round: &Round<'a>, way: Way) -> Vec<(Way, bool)> {
        match round {
            Round::While(condition) => self.whether(condition, way),
            Round::UpTo(at, end) => {
                let counter = way.names[*at].1.clone();
                self.compared(BinaryOp::LessOrEqual, &counter, &Val::Whole(end.clone()), way)
            }
            Round::Any => vec![(way.clone(), true), (way, false)],
        }
    }

    /// Facts that may hold each time round.
    fn likely(&mut self, round: &Round<'a>, any: &Way, ids: &[usize], first: &[(usize, Sum)]) -> Vec<Sum> {
        let mut out: Vec<Option<Sum>> = Vec::new();
        for (id, was) in first {
            let now = Sum::open(*id);
            out.push(now.and(-1, was));
            out.push(was.and(-1, &now));
            out.push(Some(now.clone()));
            out.push(now.plus(-1));
            for (_, value) in &any.names {
                if let Val::Whole(other) = value {
                    if *other != now {
                        out.push(now.and(-1, other));
                        out.push(other.and(-1, &now));
                    }
                }
            }
        }
        // Two that move together, or against each other.
        for (i, (a, a_was)) in first.iter().enumerate() {
            for (b, b_was) in &first[i + 1..] {
                for times in [1, -1] {
                    let now = Sum::open(*a).and(times, &Sum::open(*b));
                    let was = a_was.and(times, b_was);
                    if let (Some(now), Some(was)) = (now, was) {
                        out.push(now.and(-1, &was));
                        out.push(was.and(-1, &now));
                    }
                }
            }
        }
        // `while i < n` leaves i at most n.
        if let Round::UpTo(_, end) = round {
            out.push(end.and(-1, &Sum::open(ids[0])).and_then(|f| f.plus(1)));
            for (id, _) in first {
                out.push(end.and(-1, &Sum::open(*id)).and_then(|f| f.plus(1)));
            }
        }
        let mut asked = any.clone();
        asked.facts.clear();
        if let Round::While(condition) = round {
            let met = self.met;
            for fact in self.only_way(condition, asked.clone()) {
                out.push(fact.plus(1));
            }
            self.met = met;
        }
        // What's promised of the result may be true of it all along.
        if self.inside.len() == 1 {
            for stmt in self.promises_of(self.inside[0]) {
                let StmtKind::Promise { condition, .. } = &stmt.kind else { continue };
                for id in ids {
                    asked.names = self.given.clone();
                    asked.names.push(("result".to_string(), Val::Whole(Sum::open(*id))));
                    let met = self.met;
                    let facts = self.only_way(condition, asked.clone());
                    if self.met == met {
                        out.extend(facts.into_iter().map(Some));
                    }
                    self.met = met;
                }
            }
        }
        out.into_iter().flatten().collect()
    }

    /// What's known when a condition is true, if there's one way it can be.
    fn only_way(&mut self, condition: &'a Expr, way: Way) -> Vec<Sum> {
        let telling = std::mem::replace(&mut self.telling, false);
        let mut ways = self.where_true(condition, way);
        self.telling = telling;
        if ways.len() == 1 {
            ways.remove(0).facts
        } else {
            Vec::new()
        }
    }

    // ---- Following values ----

    fn value(&mut self, expr: &'a Expr, way: Way) -> Vec<(Way, Val)> {
        self.steps += 1;
        if self.steps > STEPS {
            return Vec::new();
        }
        match &expr.kind {
            ExprKind::Whole(n) if n.abs() <= BIG => vec![(way, Val::Whole(Sum::just(*n)))],
            ExprKind::Bool(b) => vec![(way, Val::Bool(*b))],
            ExprKind::Nothing => vec![(way, Val::Nothing)],
            ExprKind::Text(_) => vec![(way, Val::Unknown)],
            ExprKind::Name(name) => {
                let own = way.names.iter().rev().find(|(with, _)| with == name);
                let value = own.or_else(|| self.constants.iter().find(|(with, _)| with == name));
                let value = value.map_or(Val::Unknown, |(_, value)| value.clone());
                vec![(way, value)]
            }
            ExprKind::Unary { op, operand } => {
                let mut out = Vec::new();
                for (way, value) in self.value(operand, way) {
                    out.push(match (op, value) {
                        (UnaryOp::Not, Val::Bool(b)) => (way, Val::Bool(!b)),
                        (UnaryOp::Negative, Val::Whole(sum)) => {
                            (way, sum.times(-1).map_or(Val::Unknown, Val::Whole))
                        }
                        _ => (way.vaguely(), Val::Unknown),
                    });
                }
                out
            }
            ExprKind::Binary { op: op @ (BinaryOp::And | BinaryOp::Or), left, right } => {
                let mut out = Vec::new();
                for (way, value) in self.value(left, way) {
                    match value {
                        Val::Bool(b) if b == (*op == BinaryOp::And) => out.extend(self.value(right, way)),
                        Val::Bool(_) => out.push((way, value)),
                        _ => out.push((way.vaguely(), Val::Unknown)),
                    }
                }
                out
            }
            ExprKind::Binary { op, left, right } => {
                let mut out = Vec::new();
                for (way, left) in self.value(left, way) {
                    for (way, right) in self.value(right, way) {
                        out.extend(self.worked_out(*op, left.clone(), right, way));
                    }
                }
                out
            }
            ExprKind::IfValue { condition, yes, no } => {
                let mut out = Vec::new();
                for (way, is) in self.whether(condition, way) {
                    out.extend(self.value(if is { yes } else { no }, way));
                }
                out
            }
            ExprKind::Try(inner) => {
                let mut out = Vec::new();
                for (way, value) in self.value(inner, way) {
                    match value {
                        Val::Err => {} // it goes straight back, held to nothing
                        Val::Ok(value) => out.push((way, *value)),
                        Val::Unknown => out.push((way.vaguely(), Val::Unknown)),
                        value => out.push((way, value)),
                    }
                }
                out
            }
            ExprKind::Call { args, .. } => self.call(expr, args, way),
            _ => vec![(way.vaguely(), Val::Unknown)],
        }
    }

    fn worked_out(&mut self, op: BinaryOp, left: Val, right: Val, way: Way) -> Vec<(Way, Val)> {
        if op.is_comparison() {
            if !comparable(op, &left, &right) {
                return vec![(way.vaguely(), Val::Unknown)];
            }
            let ways = self.compared(op, &left, &right, way);
            return ways.into_iter().map(|(way, yes)| (way, Val::Bool(yes))).collect();
        }
        let unknown = |way: Way| vec![(way.vaguely(), Val::Unknown)];
        let (Val::Whole(a), Val::Whole(b)) = (left, right) else { return unknown(way) };
        let sum = match op {
            BinaryOp::Add => a.and(1, &b),
            BinaryOp::Subtract => a.and(-1, &b),
            BinaryOp::Multiply if b.of.is_empty() => a.times(b.more),
            BinaryOp::Multiply if a.of.is_empty() => b.times(a.more),
            BinaryOp::Multiply => return self.multiplied(a, b, way),
            BinaryOp::Remainder => return self.remainder(a, b, way),
            // 6 / 2 is whole when every part of it divides.
            BinaryOp::Divide if b.of.is_empty() && b.more > 0 => {
                let by = b.more;
                let whole = a.more % by == 0 && a.of.iter().all(|(_, n)| n % by == 0);
                whole.then(|| Sum { of: a.of.iter().map(|(id, n)| (*id, n / by)).collect(), more: a.more / by })
            }
            _ => None,
        };
        match sum {
            Some(sum) => vec![(way, Val::Whole(sum))],
            None => unknown(way),
        }
    }

    /// `a * b` is some whole number. Of `a * a`, and of two that aren't
    /// below 0, it's known that it isn't either.
    fn multiplied(&mut self, a: Sum, b: Sum, way: Way) -> Vec<(Way, Val)> {
        let mut way = way.vaguely();
        let product = self.product(&a, &b, &mut way);
        let mut facts = Vec::new();
        if a == b {
            facts.push(Some(product.clone()));
            facts.push(product.and(-1, &a));
            facts.push(product.and(1, &a));
        } else if sure(&way.facts, &a) && sure(&way.facts, &b) {
            facts.push(Some(product.clone()));
            if a.plus(-1).is_some_and(|more| sure(&way.facts, &more)) {
                facts.push(product.and(-1, &b));
            }
            if b.plus(-1).is_some_and(|more| sure(&way.facts, &more)) {
                facts.push(product.and(-1, &a));
            }
        }
        way.facts.extend(facts.into_iter().flatten());
        vec![(way, Val::Whole(product))]
    }

    /// The number that stands for `a * b`: the same one each time.
    fn product(&mut self, a: &Sum, b: &Sum, way: &mut Way) -> Sum {
        let same = |(x, y, _): &&(Sum, Sum, Sum)| (x == a && y == b) || (x == b && y == a);
        if let Some((_, _, product)) = way.products.iter().find(same) {
            return product.clone();
        }
        let product = self.open();
        way.products.push((a.clone(), b.clone(), product.clone()));
        product
    }

    /// `math.floor(a / b)` or `math.ceil(a / b)`: with that called `times`,
    /// `a - b * times` is between 0 and b, or between -b and 0. That's true
    /// however big they are, since the runtime never makes a decimal of it.
    fn rounded(&mut self, up: bool, a: Sum, b: Sum, way: Way) -> Vec<(Way, Val)> {
        let times = self.open();
        let known = b.of.is_empty() && b.more > 0;
        if !known && !b.plus(-1).is_some_and(|b| sure(&way.facts, &b)) {
            return vec![(way.vaguely(), Val::Whole(times))];
        }
        let mut way = way;
        let whole = if known {
            times.times(b.more)
        } else {
            way = way.vaguely();
            Some(self.product(&times, &b, &mut way))
        };
        let left = whole.and_then(|whole| if up { whole.and(-1, &a) } else { a.and(-1, &whole) });
        let room = left.as_ref().and_then(|left| b.and(-1, left)).and_then(|room| room.plus(-1));
        let (Some(left), Some(room)) = (left, room) else { return vec![(way.vaguely(), Val::Whole(times))] };
        let mut facts = vec![left, room];
        if !known {
            // Between two numbers when `a` is between that many times `b`.
            let mut tried = vec![0, 1];
            for (_, n) in &a.of {
                if !tried.contains(n) {
                    tried.push(*n);
                }
            }
            for n in tried {
                let Some(over) = a.and(-n, &b) else { continue };
                if sure(&way.facts, &over) {
                    facts.extend(times.plus(-n));
                }
                let Some(under) = over.times(-1) else { continue };
                if sure(&way.facts, &under) {
                    facts.extend(times.times(-1).and_then(|t| t.plus(n)));
                }
            }
            if sure(&way.facts, &a) {
                facts.extend(a.and(-1, &times));
            }
        }
        let way = way.knowing(&facts);
        way.map(|way| (way, Val::Whole(times))).into_iter().collect()
    }

    /// `a % b` is `a - b * times`, and between 0 and b.
    fn remainder(&mut self, a: Sum, b: Sum, way: Way) -> Vec<(Way, Val)> {
        if b.of.is_empty() && b.more > 0 {
            let times = self.open();
            let left = a.and(-b.more, &times);
            let room = left.as_ref().and_then(|l| l.times(-1)).and_then(|l| l.plus(b.more - 1));
            let (Some(left), Some(room)) = (left, room) else { return vec![(way.vaguely(), Val::Unknown)] };
            let way = way.knowing(&[left.clone(), room]);
            return way.map(|way| (way, Val::Whole(left))).into_iter().collect();
        }
        let left = self.open();
        let mut out = Vec::new();
        for side in [1, -1] {
            // By more than 0 it's from 0 up, and by less from 0 down.
            let size = b.times(side).and_then(|b| b.plus(-1));
            let part = left.times(side);
            let room = size.as_ref().zip(part.as_ref()).and_then(|(size, part)| size.and(-1, part));
            if let (Some(size), Some(part), Some(room)) = (size, part, room) {
                if let Some(way) = way.knowing(&[size, part, room]) {
                    out.push((way.vaguely(), Val::Whole(left.clone())));
                }
            } else {
                out.push((way.clone().vaguely(), Val::Unknown));
            }
        }
        out
    }

    /// Splits a way by how two values compare.
    fn compared(&mut self, op: BinaryOp, left: &Val, right: &Val, way: Way) -> Vec<(Way, bool)> {
        let unsure = |way: Way| {
            let way = way.vaguely();
            vec![(way.clone(), true), (way, false)]
        };
        let (Val::Whole(a), Val::Whole(b)) = (left, right) else {
            return match (op, left, right) {
                (_, Val::Unknown | Val::Ok(_) | Val::Err, _) | (_, _, Val::Unknown | Val::Ok(_) | Val::Err) => {
                    unsure(way)
                }
                (BinaryOp::Equal, _, _) => vec![(way, left == right)],
                (BinaryOp::NotEqual, _, _) => vec![(way, left != right)],
                _ => unsure(way),
            };
        };
        // a - b, b - a, and the same less 1, for when they can't be equal.
        let (Some(up), Some(down)) = (a.and(-1, b), b.and(-1, a)) else { return unsure(way) };
        let (Some(above), Some(below)) = (up.plus(-1), down.plus(-1)) else { return unsure(way) };
        let equal = vec![up.clone(), down.clone()];
        let sides: Vec<(Vec<Sum>, bool)> = match op {
            BinaryOp::Equal => vec![(equal, true), (vec![below], false), (vec![above], false)],
            BinaryOp::NotEqual => vec![(vec![below], true), (vec![above], true), (equal, false)],
            BinaryOp::Less => vec![(vec![below], true), (vec![up], false)],
            BinaryOp::LessOrEqual => vec![(vec![down], true), (vec![above], false)],
            BinaryOp::Greater => vec![(vec![above], true), (vec![down], false)],
            _ => vec![(vec![up], true), (vec![below], false)],
        };
        sides.into_iter().filter_map(|(facts, yes)| Some((way.knowing(&facts)?, yes))).collect()
    }

    // ---- Calls ----

    fn call(&mut self, call: &'a Expr, args: &'a [Expr], way: Way) -> Vec<(Way, Val)> {
        let unknown = |way: Way| vec![(way.vaguely(), Val::Unknown)];
        if args.iter().any(|a| matches!(a.kind, ExprKind::Named { .. })) {
            return unknown(way);
        }
        match self.info.calls.get(&key(call.span)) {
            Some(Callee::Builtin(b)) => {
                let of_math = rove_library::catalog::module_of(b).is_some_and(|m| m.name == "math");
                let plain = rove_library::catalog::module_of(b).is_none();
                match b.name {
                    "stop" if plain => Vec::new(),
                    "err" if plain => vec![(way, Val::Err)],
                    "print" if plain => {
                        let ways = self.values(args, way);
                        ways.into_iter().map(|(way, _)| (way, Val::Nothing)).collect()
                    }
                    "ok" if plain && args.len() == 1 => {
                        let ways = self.value(&args[0], way);
                        ways.into_iter().map(|(way, value)| (way, Val::Ok(Box::new(value)))).collect()
                    }
                    "floor" | "ceil" if of_math && divides(args).is_some() => {
                        let mut out = Vec::new();
                        let Some((left, right)) = divides(args) else { return out };
                        for (way, left) in self.value(left, way) {
                            for (way, right) in self.value(right, way) {
                                match (&left, right) {
                                    (Val::Whole(top), Val::Whole(by)) => {
                                        out.extend(self.rounded(b.name == "ceil", top.clone(), by, way))
                                    }
                                    _ => out.push((way.vaguely(), Val::Unknown)),
                                }
                            }
                        }
                        out
                    }
                    "round" | "floor" | "ceil" if (plain || of_math) && args.len() == 1 => {
                        let mut out = Vec::new();
                        for (way, value) in self.value(&args[0], way) {
                            match value {
                                Val::Whole(_) => out.push((way, value)),
                                _ => out.push((way.vaguely(), Val::Unknown)),
                            }
                        }
                        out
                    }
                    "abs" if of_math && args.len() == 1 => {
                        let mut out = Vec::new();
                        for (way, value) in self.value(&args[0], way) {
                            let zero = Val::Whole(Sum::just(0));
                            let Val::Whole(sum) = &value else {
                                out.push((way.vaguely(), Val::Unknown));
                                continue;
                            };
                            let other = sum.times(-1).map_or(Val::Unknown, Val::Whole);
                            for (way, below) in self.compared(BinaryOp::Less, &value, &zero, way) {
                                out.push((way, if below { other.clone() } else { value.clone() }));
                            }
                        }
                        out
                    }
                    "min" | "max" if plain && args.len() == 1 => match &args[0].kind {
                        ExprKind::List(items) if !items.is_empty() => self.picked(b.name == "min", items, way),
                        _ => unknown(way),
                    },
                    _ => unknown(way),
                }
            }
            Some(Callee::User(at)) => {
                let Some(f) = self.functions.iter().find(|f| key(f.name.span) == *at).copied() else {
                    return unknown(way);
                };
                let plain = f.settings.is_empty() && f.params.len() == args.len();
                if !plain {
                    return unknown(way);
                }
                let mut out = Vec::new();
                for (way, values) in self.values(args, way) {
                    out.extend(self.called(call, f, values, way));
                }
                out
            }
            _ => unknown(way),
        }
    }

    fn values(&mut self, args: &'a [Expr], way: Way) -> Vec<(Way, Vec<Val>)> {
        let mut ways = vec![(way, Vec::new())];
        for arg in args {
            let mut longer = Vec::new();
            for (way, values) in ways {
                for (way, value) in self.value(arg, way) {
                    let mut values = values.clone();
                    values.push(value);
                    longer.push((way, values));
                }
            }
            ways = longer;
        }
        ways
    }

    /// `min([a, b])` and `max([a, b])`.
    fn picked(&mut self, smallest: bool, items: &'a [Expr], way: Way) -> Vec<(Way, Val)> {
        let op = if smallest { BinaryOp::Less } else { BinaryOp::Greater };
        let mut out = Vec::new();
        for (way, values) in self.values(items, way) {
            if values.iter().any(|v| !matches!(v, Val::Whole(_))) {
                out.push((way.vaguely(), Val::Unknown));
                continue;
            }
            let mut ways = vec![(way, values[0].clone())];
            for value in &values[1..] {
                let mut next = Vec::new();
                for (way, best) in ways {
                    for (way, better) in self.compared(op, value, &best, way) {
                        next.push((way, if better { value.clone() } else { best.clone() }));
                    }
                }
                ways = next;
            }
            out.extend(ways);
        }
        out
    }

    /// A call of a function in this file.
    fn called(&mut self, call: &'a Expr, f: &'a Function, values: Vec<Val>, way: Way) -> Vec<(Way, Val)> {
        let whole = values.iter().all(|v| matches!(v, Val::Whole(_)));
        let mut names: Vec<(String, Val)> =
            f.params.iter().map(|p| p.name.text.clone()).zip(values).collect();
        let kinds = f.params.iter().any(Param::checks);
        let mut ways = vec![way];
        let outside = ways[0].names.clone();
        let around = self.inside.iter().any(|g| g.name.text == f.name.text);
        let deep = self.inside.len() > DEEP;
        for stmt in &f.body {
            let StmtKind::Promise { condition, .. } = &stmt.kind else { continue };
            let mut met = Vec::new();
            for mut way in ways {
                way.names = names.clone();
                self.inside.push(f);
                let answers = self.value(condition, way);
                self.inside.pop();
                for (way, answer) in answers {
                    match answer {
                        Val::Bool(true) => met.push(way),
                        Val::Bool(false) => self.not_met(call, f, condition, &way),
                        _ => met.push(way.vaguely()),
                    }
                }
            }
            ways = met;
        }
        let mut out = Vec::new();
        self.inside.push(f);
        if makes_promises(f) || around || deep {
            let gives_whole = whole && self.give_whole.contains(&f.name.text);
            let result = if gives_whole { Val::Whole(self.open()) } else { Val::Unknown };
            names.push(("result".to_string(), result.clone()));
            for stmt in self.promises_of(f) {
                let StmtKind::Promise { condition, .. } = &stmt.kind else { continue };
                let mut kept = Vec::new();
                for mut way in ways {
                    way.names = names.clone();
                    kept.extend(self.where_true(condition, way));
                }
                ways = kept;
            }
            out.extend(ways.into_iter().map(|way| (way.vaguely(), result.clone())));
        } else {
            for mut way in ways {
                way.exact &= !kinds;
                way.names = names.clone();
                let ends = self.lines(&f.body, vec![way]);
                out.extend(ends.gives);
                out.extend(ends.next.into_iter().map(|way| (way, Val::Nothing)));
            }
        }
        self.inside.pop();
        for (way, _) in &mut out {
            way.names = outside.clone();
        }
        out
    }

    /// A call that can't go on, because of what the function needs.
    fn not_met(&mut self, call: &Expr, f: &Function, condition: &Expr, way: &Way) {
        if !self.telling || !way.exact || self.inside.len() > 1 {
            return;
        }
        let told = |note: &RoveError| note.span.is_some_and(|span| key(span) == key(call.span));
        if self.notes.iter().any(told) {
            return;
        }
        let Solved::Yes(numbers) = solve(&way.facts) else { return };
        let when = self.when(&numbers);
        let isnt = if when.is_empty() { ", which isn't so here".to_string() } else { format!(", which isn't so{when}") };
        let here = self.inside[0].name.text.clone();
        self.note(
            format!("{} needs {}{isnt}, so this call can stop the program.", f.name.text, written(condition)),
            call.span,
            format!("check for that before the call, or say what {here} needs too."),
        );
    }

    fn note(&mut self, message: String, span: Span, fix: String) {
        let mut note = RoveError::new(message, span).with_fix(fix);
        note.when = When::Note;
        self.notes.push(note);
    }
}

/// The `a` and `b` in the only value `a / b`.
fn divides(args: &[Expr]) -> Option<(&Expr, &Expr)> {
    match args {
        [Expr { kind: ExprKind::Binary { op: BinaryOp::Divide, left, right }, .. }] => Some((left, right)),
        _ => None,
    }
}

/// Whether two values have an order, or can be the same.
fn comparable(op: BinaryOp, left: &Val, right: &Val) -> bool {
    let known = |v: &Val| matches!(v, Val::Whole(_) | Val::Bool(_) | Val::Nothing);
    let wholes = matches!((left, right), (Val::Whole(_), Val::Whole(_)));
    wholes || (known(left) && known(right) && matches!(op, BinaryOp::Equal | BinaryOp::NotEqual))
}

#[cfg(test)]
mod tests {
    /// The messages, then the functions that were proved.
    fn found(source: &str) -> (Vec<String>, Vec<String>) {
        let mut program = rove_reader::read(source).unwrap();
        rove_reader::lower::lower(&mut program).unwrap();
        let checked = crate::check(&program).unwrap();
        let (notes, proved) = super::find_proofs(&program.statements, &checked);
        (notes.into_iter().map(|n| n.message).collect(), proved)
    }

    #[test]
    fn loops_keep_what_stays_true() {
        let source = "fn f(n):\n    needs n >= 0\n    promises result == n\n    var left = n\n    var count = 0\n    while left > 0:\n        left -= 1\n        count += 1\n    return count\n";
        assert_eq!(found(source), (vec![], vec!["f".to_string()]));
    }

    #[test]
    fn one_wrong_number_in_a_million() {
        let (notes, proved) = found("fn f(n):\n    promises result > 0\n    if n == 123456:\n        return 0\n    return 1\n");
        assert_eq!(notes, ["f doesn't keep this promise when n is 123456: it gives back 0."]);
        assert!(proved.is_empty());
    }

    #[test]
    fn a_call_that_breaks_what_is_needed() {
        let source = "fn f(n):\n    needs n >= 0\n    return n\n\nfn g(n):\n    needs n > -3\n    return f(n)\n";
        assert_eq!(found(source).0, ["f needs n >= 0, which isn't so when n is -1, so this call can stop the program."]);
    }

    #[test]
    fn unknown_says_nothing() {
        let source = "fn f(a, b):\n    promises result != 7\n    return a * b\n\nfn g(a):\n    promises result > a\n    return a + 0.5\n";
        assert_eq!(found(source), (vec![], vec![]));
    }
}
