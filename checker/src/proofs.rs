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
//! A test for any values is followed the same way, but more is asked of it:
//! it's only proved when nothing on any way through it can stop it, or keep
//! it going forever. So a call in it is followed into the function, also
//! when that promises something.
//!
//! Of a list only its length is known. Two names can hold the same list, so
//! a name holds which list it is, and a way knows how long each one is. When
//! something could change a list that isn't followed, any length it isn't
//! sure of any more is a new number. See `Held` and `quiet`.
//!
//! A round that could be any round isn't one that's known to happen, so what
//! goes wrong there isn't shown yet. A second look goes through the first few
//! rounds one by one, and through the functions that are called. It only
//! finds examples, and never proves anything. See `trying`.
//!
//! Whole numbers are what `rove test` tries too. For decimals nothing is
//! said, because they round: `x + 1 > x` isn't true of a large decimal.
//!
//! selfhost/proofs.rv does the same, in the same order.

use super::*;
use crate::certain::{names_assigned, written};
use crate::results::{expressions, parts};
use rove_library::catalog::{CHANGING_METHODS, DICT_METHODS, LIST_METHODS, TEXT_METHODS};
use rove_reader::error::When;
use rove_reader::lower::blocks;

/// Numbers past this aren't worked with, so nothing here gets too big.
const BIG: i64 = 1_000_000_000;
/// How much following one function is worth.
const STEPS: usize = 4000;
/// How many facts solving may make before it gives up.
const FACTS: usize = 200;
/// How deep calls are followed.
const DEEP: usize = 3;
/// How many rounds of a loop are gone through one by one for an example.
const ROUNDS: usize = 5;
/// The built-ins besides `math` that change no list and call nothing but
/// what's written in them. `map` and `filter` do call a function.
const QUIET: [&str; 14] = [
    "round", "min", "max", "sum", "average", "number", "text", "kind", "ok", "err", "stop", "print", "map",
    "filter",
];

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
    // Then give each a value, last one first, as near to 0 as it can be. A
    // division can need another one, as in `2q + 1 = n`.
    for near in [0, 1, -1, 2, 3] {
        let numbers = numbers_near(near, &taken);
        if numbers.as_ref().is_some_and(|numbers| facts.iter().all(|f| f.at(numbers) >= 0)) {
            return numbers.map_or(Solved::Unsure, Solved::Yes);
        }
    }
    Solved::Unsure
}

fn numbers_near(near: i64, taken: &[(usize, Vec<Sum>)]) -> Option<Vec<(usize, i64)>> {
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
            return None;
        }
        numbers.push((*id, near.max(low).min(high)));
    }
    Some(numbers)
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
    /// Which of the way's lists it is.
    List(usize),
    Bool(bool),
    Nothing,
    /// `ok(value)`
    Ok(Box<Val>),
    /// `err(...)`
    Err,
    Unknown,
}

/// Who else can have a list.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    /// Made here: only the names that are known to hold it do.
    Here,
    /// Made with `let`, so nothing changes it.
    Locked,
    /// From outside, or handed over: another list that's `Outside` may be
    /// the same one, and it may be locked.
    Outside,
}

#[derive(Debug, Clone)]
struct List {
    length: Sum,
    held: Held,
    /// Not sure: it could be text or a dictionary, going by how it's used.
    sure: bool,
}

/// What a function takes for one of its values.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Takes {
    Whole,
    List,
    Other,
}

/// A function that's sure to keep its promises.
#[derive(Debug, Clone)]
pub struct Proof {
    pub name: String,
    /// It takes a list, and keeps them however long that is.
    pub lists: bool,
    /// It's a test for any values. `name` has quotes around it.
    pub rule: bool,
}

/// What following every function found.
#[derive(Default)]
pub struct Found {
    pub notes: Vec<RoveError>,
    /// The functions and tests that hold for every whole number.
    pub proved: Vec<Proof>,
    /// The functions with promises it can't tell about, either way.
    pub unproved: Vec<String>,
    /// Numbers that go wrong, with the name of what they're given to: the
    /// ones in the notes, for `rove test` to try.
    pub examples: Vec<(String, Vec<i64>)>,
}

/// What was proved, in words, a line for the functions and one for the tests.
pub fn proved_lines(proved: &[Proof]) -> Vec<String> {
    let (tests, functions): (Vec<_>, Vec<_>) = proved.iter().cloned().partition(|p| p.rule);
    [proved_line(&functions), passes_line(&tests)].into_iter().flatten().collect()
}

/// What a proof is about.
pub fn given_words(lists: bool) -> &'static str {
    if lists {
        "whole numbers and lists"
    } else {
        "whole numbers"
    }
}

/// The functions whose promises need no trying out, the first few by name.
fn proved_line(proved: &[Proof]) -> Option<String> {
    const SHOWN: usize = 6;
    let names: Vec<&str> = proved.iter().map(|p| p.name.as_str()).collect();
    let given = given_words(proved.iter().any(|p| p.lists));
    let (last, rest) = names.split_last()?;
    if rest.is_empty() {
        return Some(format!("{last} keeps its promises, whatever {given} it's given."));
    }
    let list = if names.len() > SHOWN {
        format!("{} and {} more", names[..SHOWN - 1].join(", "), names.len() - SHOWN + 1)
    } else {
        format!("{} and {last}", rest.join(", "))
    };
    Some(format!("{list} keep their promises, whatever {given} they're given."))
}

/// The functions whose promises it can't tell about: silence would read as
/// if they held.
pub fn unproved_line(names: &[String]) -> Option<String> {
    const SHOWN: usize = 6;
    if names.is_empty() {
        return None;
    }
    let (list, them) = if names.len() > SHOWN {
        (format!("{} and {} more", names[..SHOWN - 1].join(", "), names.len() - SHOWN + 1), "them")
    } else {
        (names.join(", "), if names.len() == 1 { "it" } else { "them" })
    };
    Some(format!("Not proved, and not shown to break: {list}. rove test tries {them} with made-up values."))
}

/// The same for tests for any values.
fn passes_line(tests: &[Proof]) -> Option<String> {
    let given = given_words(tests.iter().any(|p| p.lists));
    match tests {
        [] => None,
        [one] => Some(format!("The test {} passes, whatever {given} it's given.", one.name)),
        _ => Some(format!("{} tests pass, whatever {given} they're given.", tests.len())),
    }
}

/// One way through a function, as far as it has been followed.
#[derive(Debug, Clone)]
struct Way {
    /// The names it has, the newest last.
    names: Vec<(String, Val)>,
    lists: Vec<List>,
    /// What's known: each of these is 0 or more.
    facts: Vec<Sum>,
    /// Products that were met: the two that were multiplied, and the number
    /// that stands for what they come to.
    products: Vec<(Sum, Sum, Sum)>,
    /// Nothing unknown was met, so numbers that fit the facts really do
    /// lead this way.
    exact: bool,
    /// Everything met on this way is certain to go on to the next line.
    sure: bool,
}

impl Way {
    fn vaguely(mut self) -> Way {
        self.exact = false;
        self.sure = false;
        self
    }

    /// Something isn't known exactly, but it can't stop the program.
    fn loosely(mut self) -> Way {
        self.exact = false;
        self
    }

    /// A list this long, that nothing had before.
    fn list(&mut self, length: Sum, held: Held) -> Val {
        self.lists.push(List { length, held, sure: true });
        Val::List(self.lists.len() - 1)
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
    /// The same for a list.
    give_list: Vec<String>,
    /// Functions that change no list that isn't their own.
    quiet: Vec<String>,
    /// Whether lists are followed: not when a type says what `+` does, as
    /// that can be anything.
    lists: bool,
    /// The numbers met so far, by how many they are.
    met: usize,
    steps: usize,
    /// The function being looked at, then the calls being followed.
    inside: Vec<&'a Function>,
    /// What it was given.
    given: Vec<(String, Val)>,
    /// How long each list was that it was given.
    lengths: Vec<Sum>,
    /// Whether to say what was found.
    telling: bool,
    /// Looking for examples only, the first few rounds of each loop. What
    /// isn't certain to happen is left out.
    trying: bool,
    /// Something may go wrong that no example was found for.
    unshown: bool,
    /// Looking at a test for any values.
    rule: bool,
    /// The test can stop somewhere, or go on forever, or expect what isn't so.
    stuck: bool,
    /// The names that were given a kind, like `let n: number`, and whether
    /// they can be nothing.
    kinds: HashMap<&'a str, (&'a str, bool)>,
    /// What `?` handed straight back on the line being followed.
    passed_up: Vec<(Way, Val)>,
    /// An expect in the test was reached.
    reached: bool,
    notes: Vec<RoveError>,
    examples: Vec<(String, Vec<i64>)>,
}

/// The notes, and what holds for every whole number. Only `rove check` and
/// `rove test` ask: a program runs just the same.
pub fn find_proofs(statements: &[Stmt], info: &Checked) -> Found {
    let mut prover = Prover {
        info,
        functions: Vec::new(),
        constants: Vec::new(),
        give_whole: Vec::new(),
        give_list: Vec::new(),
        quiet: Vec::new(),
        lists: !info.operators && !has_own_actions(statements),
        met: 0,
        steps: 0,
        inside: Vec::new(),
        given: Vec::new(),
        lengths: Vec::new(),
        telling: false,
        trying: false,
        unshown: false,
        rule: false,
        stuck: false,
        kinds: HashMap::new(),
        passed_up: Vec::new(),
        reached: false,
        notes: Vec::new(),
        examples: Vec::new(),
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
        return Found::default();
    }
    // Believe that they all leave lists alone, and cross out those that
    // don't, until the rest stand.
    prover.quiet = prover.functions.iter().map(|f| f.name.text.clone()).collect();
    loop {
        let stay: Vec<String> = prover
            .functions
            .iter()
            .filter(|f| prover.quiet.contains(&f.name.text) && prover.quiet_function(f))
            .map(|f| f.name.text.clone())
            .collect();
        let same = stay.len() == prover.quiet.len();
        prover.quiet = stay;
        if same {
            break;
        }
    }
    // Which give back whole numbers, and which lists? The same way.
    prover.give_whole = says.iter().map(|f| f.name.text.clone()).collect();
    loop {
        let before = prover.give_whole.len();
        for f in &says {
            if prover.give_whole.contains(&f.name.text) && !prover.gives(f, Takes::Whole) {
                prover.give_whole.retain(|name| *name != f.name.text);
            }
        }
        if prover.give_whole.len() == before {
            break;
        }
    }
    let not_whole = |f: &&&Function| !prover.give_whole.contains(&f.name.text);
    prover.give_list = says.iter().filter(not_whole).map(|f| f.name.text.clone()).collect();
    loop {
        let before = prover.give_list.len();
        for f in &says {
            if prover.give_list.contains(&f.name.text) && !prover.gives(f, Takes::List) {
                prover.give_list.retain(|name| *name != f.name.text);
            }
        }
        if prover.give_list.len() == before {
            break;
        }
    }
    prover.telling = true;
    let mut proved = Vec::new();
    let mut unproved = Vec::new();
    for f in &says {
        let rule = f.is_rule();
        let told = prover.notes.len();
        if if rule { prover.always_passes(f) } else { prover.keeps_promises(f) } {
            let lists = prover.takes(f).contains(&Takes::List);
            proved.push(Proof { name: f.name.text.clone(), lists, rule });
        } else if !rule && makes_promises(f) && prover.notes.len() == told {
            unproved.push(f.name.text.clone());
        }
    }
    Found { notes: prover.notes, proved, unproved, examples: prover.examples }
}

/// A whole number written out, like `12` or `-3`.
fn written_out(expr: &Expr) -> Option<i64> {
    match &expr.kind {
        ExprKind::Whole(n) if n.abs() <= BIG => Some(*n),
        ExprKind::Unary { op: UnaryOp::Negative, operand } => written_out(operand).map(|n| -n),
        _ => None,
    }
}

/// Whether a type here has a field named like an action, as
/// `record.contains(x)` calls whatever that field holds.
fn has_own_actions(statements: &[Stmt]) -> bool {
    statements.iter().any(|stmt| match &stmt.kind {
        StmtKind::Type(decl) => decl.fields.iter().any(|field| {
            [LIST_METHODS, DICT_METHODS, TEXT_METHODS].iter().any(|all| all.iter().any(|m| m.name == field.name.text))
        }),
        _ => false,
    })
}

/// Whether these lines use a name as a list: they ask how long it is, walk
/// through it, add to it or take from it.
fn used_as_list(name: &str, statements: &[Stmt]) -> bool {
    statements.iter().any(|stmt| {
        let walked = match &stmt.kind {
            StmtKind::For { items, .. } => is_name(items, name),
            StmtKind::Promise { condition, .. } => asks_length(name, condition),
            _ => false,
        };
        walked
            || expressions(stmt).into_iter().any(|e| asks_length(name, e))
            || blocks(stmt).into_iter().any(|b| used_as_list(name, b))
    })
}

/// Whether what this takes can only be a list: a dictionary and text have a
/// `.length` too.
fn surely_list(param: &Param, body: &[Stmt]) -> bool {
    fn grows(name: &str, expr: &Expr) -> bool {
        let here = match &expr.kind {
            ExprKind::Field { target, name: field } => is_name(target, name) && ["add", "pop"].contains(&field.text.as_str()),
            _ => false,
        };
        here || parts(expr).into_iter().any(|e| grows(name, e))
    }
    fn grown(name: &str, statements: &[Stmt]) -> bool {
        statements.iter().any(|stmt| {
            expressions(stmt).into_iter().any(|e| grows(name, e)) || blocks(stmt).into_iter().any(|b| grown(name, b))
        })
    }
    param.kind.as_ref().is_some_and(|k| k.text != "any") || grown(&param.name.text, body)
}

fn asks_length(name: &str, expr: &Expr) -> bool {
    let here = match &expr.kind {
        ExprKind::Field { target, name: field } => {
            is_name(target, name) && ["length", "add", "pop"].contains(&field.text.as_str())
        }
        _ => false,
    };
    here || parts(expr).into_iter().any(|e| asks_length(name, e))
}

fn is_name(expr: &Expr, name: &str) -> bool {
    matches!(&expr.kind, ExprKind::Name(with) if with == name)
}

/// Does it have `needs` or `promises` lines, or is it a test for any values?
fn says_something(f: &Function) -> bool {
    f.is_rule() || f.body.iter().any(|s| matches!(s.kind, StmtKind::Promise { needs: true, .. })) || makes_promises(f)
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

    /// What's tried for each of a function's values. One without a kind is
    /// taken for a whole number, unless it's used as a list.
    fn takes(&self, f: &Function) -> Vec<Takes> {
        let checks = self.promises_of(f);
        let one = |param: &Param| {
            if param.or_nothing() {
                return Takes::Other;
            }
            let as_list = |name: &str| {
                let promised = checks.iter().any(|s| used_as_list(name, std::slice::from_ref(*s)));
                self.lists && (promised || used_as_list(name, &f.body))
            };
            match param.kind.as_ref().map(|k| k.text.as_str()) {
                Some("number") => Takes::Whole,
                None | Some("any") => {
                    if as_list(&param.name.text) {
                        Takes::List
                    } else {
                        Takes::Whole
                    }
                }
                Some(kind) if self.lists && (kind == "list" || list_of(kind).is_some()) => Takes::List,
                _ => Takes::Other,
            }
        };
        f.params.iter().map(one).collect()
    }

    // ---- What can change a list ----

    /// Whether these lines leave every list alone. `allowed` is asked about
    /// an action that changes the list with this name.
    fn quiet_lines(&self, statements: &[Stmt], allowed: &mut dyn FnMut(&str) -> bool) -> bool {
        statements.iter().all(|stmt| {
            let known = match &stmt.kind {
                StmtKind::Promise { condition, .. } => self.quiet(condition, allowed),
                StmtKind::Let { .. }
                | StmtKind::Assign { .. }
                | StmtKind::If { .. }
                | StmtKind::For { .. }
                | StmtKind::While { .. }
                | StmtKind::Match { .. }
                | StmtKind::Return { .. }
                | StmtKind::Break
                | StmtKind::Continue
                | StmtKind::Expect { .. }
                | StmtKind::Expr(_) => true,
                _ => false,
            };
            known
                && expressions(stmt).into_iter().all(|e| self.quiet(e, allowed))
                && blocks(stmt).into_iter().all(|b| self.quiet_lines(b, allowed))
        })
    }

    fn quiet_function(&self, f: &Function) -> bool {
        let defaults = f.params.iter().filter_map(|p| p.default.as_ref());
        f.settings.is_empty()
            && defaults.into_iter().all(|e| self.quiet(e, &mut |_| false))
            && self.quiet_lines(&f.body, &mut |_| false)
    }

    /// Whether working this out leaves every list alone.
    fn quiet(&self, expr: &Expr, allowed: &mut dyn FnMut(&str) -> bool) -> bool {
        let here = match &expr.kind {
            ExprKind::Lambda { body, .. } => self.quiet(body, allowed),
            // The functions in a tag are called too.
            ExprKind::Tagged { settings, .. } => {
                settings.iter().all(|s| !matches!(s.value.kind, ExprKind::Name(_) | ExprKind::Field { .. }))
            }
            ExprKind::Call { func, args } => match self.info.calls.get(&key(expr.span)) {
                Some(Callee::Builtin(b)) => match rove_library::catalog::module_of(b) {
                    Some(module) => module.name == "math",
                    None if b.name == "map" || b.name == "filter" => {
                        matches!(args.get(1), Some(Expr { kind: ExprKind::Lambda { .. }, .. }))
                    }
                    None => QUIET.contains(&b.name),
                },
                Some(Callee::User(at)) => {
                    let f = self.functions.iter().find(|f| key(f.name.span) == *at);
                    f.is_some_and(|f| self.quiet.contains(&f.name.text))
                }
                Some(_) => false,
                None => match &func.kind {
                    ExprKind::Field { target, name } => {
                        let action = name.text.as_str();
                        let known = |all: &[rove_library::catalog::Method]| all.iter().any(|m| m.name == action);
                        if CHANGING_METHODS.contains(&action) {
                            matches!(&target.kind, ExprKind::Name(list) if allowed(list))
                        } else {
                            known(LIST_METHODS) || known(DICT_METHODS) || known(TEXT_METHODS)
                        }
                    }
                    _ => false,
                },
            },
            _ => true,
        };
        here && parts(expr).into_iter().all(|e| self.quiet(e, allowed))
    }

    /// These lists can be any length now.
    fn loosen(&mut self, way: &mut Way, which: impl Fn(usize, Held) -> bool) {
        for at in 0..way.lists.len() {
            if which(at, way.lists[at].held) {
                let length = self.open();
                way.facts.push(length.clone());
                way.lists[at].length = length;
                way.exact = false;
            }
        }
    }

    /// Something was worked out that isn't followed.
    fn unfollowed(&mut self, exprs: &[&Expr], way: Way) -> Way {
        let mut way = way.vaguely();
        if !way.lists.is_empty() && !exprs.iter().all(|e| self.quiet(e, &mut |_| false)) {
            self.loosen(&mut way, |_, held| held != Held::Locked);
        }
        way
    }

    /// `seen[id] = true` where `seen` could be a dictionary, which gets a
    /// new key when it hasn't this one. None when it's a list for sure.
    fn new_key(&mut self, list: &'a Expr, index: &'a Expr, way: &Way) -> Option<Vec<Way>> {
        let mut out = Vec::new();
        for (way, value) in self.value(list, way.clone()) {
            match value {
                Val::List(at) if !way.lists[at].sure => {
                    for (mut way, _) in self.value(index, way) {
                        let outside = way.lists[at].held == Held::Outside;
                        self.loosen(&mut way, |with, held| with == at || (outside && held == Held::Outside));
                        out.push(way);
                    }
                }
                _ => return None,
            }
        }
        Some(out)
    }

    /// A list got longer or shorter.
    fn resized(&mut self, way: &mut Way, at: usize, by: i64) {
        match way.lists[at].length.plus(by) {
            Some(length) => way.lists[at].length = length,
            None => self.loosen(way, |with, _| with == at),
        }
        if way.lists[at].held == Held::Outside {
            self.loosen(way, |with, held| with != at && held == Held::Outside);
        }
    }

    /// A list whose length is only known to be from 0 up, and up to `most`.
    fn some_list(&mut self, way: Way, most: Option<&Sum>, held: Held) -> (Way, Val) {
        let mut way = way.vaguely();
        let length = self.open();
        way.facts.push(length.clone());
        way.facts.extend(most.and_then(|most| most.and(-1, &length)));
        let list = way.list(length, held);
        (way, list)
    }

    /// What a new name holds: `let` takes a copy unless it's locked, and
    /// `var` takes one when it is.
    fn named(way: &mut Way, value: Val, can_change: bool) -> Val {
        match value {
            Val::List(at) => {
                let List { length, held, sure } = way.lists[at].clone();
                let held = match (can_change, held) {
                    (true, Held::Here) | (false, Held::Locked) => return Val::List(at),
                    (true, Held::Locked) => Held::Here,
                    (true, Held::Outside) => Held::Outside,
                    (false, _) => Held::Locked,
                };
                way.lists.push(List { length, held, sure });
                Val::List(way.lists.len() - 1)
            }
            Val::Ok(value) if matches!(*value, Val::List(_)) => Val::Ok(Box::new(Val::Unknown)),
            value => value,
        }
    }

    /// A value goes in a name that may say what kind it holds, which stops
    /// for any other.
    fn keeping_kind(&mut self, name: &str, value: &Val, way: Way) -> Way {
        let Some((kind, maybe)) = self.kinds.get(name) else { return way };
        let fits = match value {
            Val::Whole(_) => *kind == "number",
            Val::List(_) => *kind == "list",
            Val::Bool(_) => *kind == "bool",
            Val::Nothing => *maybe,
            _ => false,
        };
        if fits {
            return way;
        }
        self.stuck = true;
        way.vaguely()
    }

    /// The lists that a loop's lines may change.
    fn changed_lists(&self, body: &[Stmt], start: &Way) -> Vec<usize> {
        let mut own = HashSet::new();
        names_assigned(body, &mut own);
        names_made(body, &mut own);
        let mut found = Vec::new();
        let all_known = self.quiet_lines(body, &mut |name| {
            if own.contains(name) {
                return false;
            }
            match start.names.iter().rev().find(|(with, _)| with == name) {
                Some((_, Val::List(at))) => {
                    found.push(*at);
                    true
                }
                _ => false,
            }
        });
        let outside = found.iter().any(|at| start.lists[*at].held == Held::Outside);
        let changes = |at: &usize| match start.lists[*at].held {
            Held::Locked => false,
            _ if !all_known => true,
            Held::Outside => outside,
            Held::Here => found.contains(at),
        };
        (0..start.lists.len()).filter(changes).collect()
    }

    /// Every way through a function given whole numbers, or None when
    /// there's too much to follow.
    fn ways(&mut self, f: &'a Function) -> Option<Vec<(Way, Val)>> {
        self.met = 0;
        self.steps = 0;
        self.passed_up.clear();
        let mut way = Way { names: Vec::new(), lists: Vec::new(), facts: Vec::new(), products: Vec::new(), exact: true, sure: true };
        for (param, takes) in f.params.iter().zip(self.takes(f)) {
            let value = match takes {
                Takes::Whole => Val::Whole(self.open()),
                Takes::List => {
                    let length = self.open();
                    way.facts.push(length.clone());
                    let list = way.list(length, Held::Outside);
                    if let Some(new) = way.lists.last_mut() {
                        new.sure = surely_list(param, &f.body);
                    }
                    list
                }
                Takes::Other => Val::Unknown,
            };
            way.exact &= takes != Takes::Other;
            way.names.push((param.name.text.clone(), value));
        }
        self.lengths = way.lists.iter().map(|l| l.length.clone()).collect();
        self.given = way.names.clone();
        self.inside = vec![f];
        let ends = self.lines(&f.body, vec![way]);
        (self.steps <= STEPS).then_some(ends.gives)
    }

    /// Whether it always gives back a whole number, or a list.
    fn gives(&mut self, f: &'a Function, what: Takes) -> bool {
        let right = |value: &Val| match what {
            Takes::Whole => matches!(value, Val::Whole(_)),
            _ => matches!(value, Val::List(_)),
        };
        makes_promises(f) && self.ways(f).is_some_and(|ways| ways.iter().all(|(_, given)| right(given)))
    }

    /// Whether a test for any values passes whatever they are.
    fn always_passes(&mut self, f: &'a Function) -> bool {
        self.rule = true;
        (self.stuck, self.reached) = (false, false);
        let followed = self.ways(f).is_some();
        let passes = followed && self.reached && !self.stuck;
        if !passes {
            self.trying = true;
            self.ways(f);
            self.trying = false;
        }
        self.rule = false;
        passes
    }

    /// `expect` in a test for any values.
    fn expected(&mut self, stmt: &Stmt, condition: &'a Expr, way: Way) -> Vec<Way> {
        let mut next = Vec::new();
        for (way, answer) in self.value(condition, way) {
            self.reached = true;
            self.stuck |= !way.sure || answer != Val::Bool(true);
            if answer != Val::Bool(false) {
                next.push(way);
            } else if self.telling && way.exact && !self.told_at(stmt.span) {
                if let Solved::Yes(numbers) = solve(&way.facts) {
                    let when = self.when(&numbers);
                    let when = if when.is_empty() { "always fails".to_string() } else { format!("fails{when}") };
                    self.example(&numbers);
                    self.goes_wrong(
                        format!("this {when}."),
                        stmt.span,
                        "change the code it calls, or add a needs line that rules those values out.".to_string(),
                    );
                }
            }
        }
        next
    }

    fn keeps_promises(&mut self, f: &'a Function) -> bool {
        self.unshown = false;
        let mut told = Vec::new();
        let kept = self.looked_through(f, &mut told);
        if self.unshown {
            self.trying = true;
            self.looked_through(f, &mut told);
            self.trying = false;
        }
        kept
    }

    /// `told`: the promises an example was shown for.
    fn looked_through(&mut self, f: &'a Function, told: &mut Vec<(usize, usize)>) -> bool {
        let Some(ways) = self.ways(f) else {
            self.unshown = true;
            return false;
        };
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
            let here = key(stmt.span);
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
                    } else if way.exact && !told.contains(&here) {
                        if let Solved::Yes(numbers) = solve(&way.facts) {
                            told.push(here);
                            self.broken(f, stmt, &way, &result, &numbers);
                        }
                    }
                }
            }
            self.unshown |= !kept && !told.contains(&here);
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
                Val::List(at) => Some(format!("{name} has {}", items(self.lengths[*at].at(numbers)))),
                _ => None,
            })
            .collect();
        match &each[..] {
            [] => String::new(),
            [one] => format!(" when {one}"),
            [all @ .., last] => format!(" when {} and {last}", all.join(", ")),
        }
    }

    /// Keep the values that go wrong, when they're all numbers.
    fn example(&mut self, numbers: &[(usize, i64)]) {
        let one = |(_, value): &(String, Val)| if let Val::Whole(sum) = value { Some(sum.at(numbers)) } else { None };
        if let Some(values) = self.given.iter().map(one).collect() {
            self.examples.push((self.inside[0].name.text.clone(), values));
        }
    }

    fn broken(&mut self, f: &Function, promise: &Stmt, way: &Way, result: &Val, numbers: &[(usize, i64)]) {
        let gives = match result {
            Val::Whole(sum) => sum.at(numbers).to_string(),
            Val::Bool(b) => b.to_string(),
            Val::Nothing => "nothing".to_string(),
            Val::List(at) => format!("a list with {}", items(way.lists[*at].length.at(numbers))),
            _ => return,
        };
        let when = self.when(numbers);
        self.example(numbers);
        self.goes_wrong(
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
                if self.trying && !way.exact {
                    continue;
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
        let mut ends = self.line_itself(stmt, way);
        ends.gives.append(&mut self.passed_up);
        ends
    }

    fn line_itself(&mut self, stmt: &'a Stmt, way: Way) -> Ends {
        let mut ends = Ends::default();
        match &stmt.kind {
            StmtKind::Let { name, value, can_change, kind, maybe } => {
                let kind = kind.as_ref().map(|kind| kind.text.as_str()).filter(|kind| *kind != "any");
                match kind {
                    Some(kind) => self.kinds.insert(&name.text, (kind, *maybe)),
                    None => self.kinds.remove(name.text.as_str()),
                };
                for (way, value) in self.value(value, way) {
                    let mut way = self.keeping_kind(&name.text, &value, way);
                    let value = Self::named(&mut way, value, *can_change);
                    way.names.push((name.text.clone(), value));
                    ends.next.push(way);
                }
            }
            StmtKind::Assign { target, op, value } => {
                if let ExprKind::Index { target: list, index } = &target.kind {
                    for (way, _) in self.value(value, way) {
                        if let ExprKind::Name(name) = &list.kind {
                            let held = way.names.iter().rev().find(|(with, _)| with == name).map(|(_, value)| value);
                            if matches!(held, Some(Val::List(at)) if way.lists[*at].held == Held::Locked) {
                                self.stuck = true;
                                continue;
                            }
                        }
                        if *op == AssignOp::Set {
                            if let Some(ways) = self.new_key(list, index, &way) {
                                ends.next.extend(ways);
                                continue;
                            }
                        }
                        // It has to be there to change, and that leaves the
                        // list as long as it was.
                        for (way, _) in self.value(target, way) {
                            ends.next.push(if *op == AssignOp::Set { way } else { way.vaguely() });
                        }
                    }
                    return ends;
                }
                let ExprKind::Name(name) = &target.kind else {
                    ends.next.push(self.unfollowed(&[value, target], way));
                    return ends;
                };
                for (way, value) in self.value(value, way) {
                    let Some(at) = way.names.iter().rposition(|(with, _)| with == name) else {
                        ends.next.push(way); // it's outside the function
                        continue;
                    };
                    let old = way.names[at].1.clone();
                    let new = match op {
                        AssignOp::Set => {
                            let mut way = way;
                            let value = Self::named(&mut way, value, true);
                            vec![(way, value)]
                        }
                        AssignOp::Add => self.worked_out(BinaryOp::Add, old, value, way),
                        AssignOp::Subtract => self.worked_out(BinaryOp::Subtract, old, value, way),
                        AssignOp::Multiply => self.worked_out(BinaryOp::Multiply, old, value, way),
                        AssignOp::Divide => self.worked_out(BinaryOp::Divide, old, value, way),
                    };
                    for (way, value) in new {
                        let mut way = self.keeping_kind(name, &value, way);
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
                    for (mut way, items) in self.value(items, way) {
                        // It walks through the items there are at the start.
                        let (round, counter) = match items {
                            Val::List(at) => {
                                (Round::UpTo(count, way.lists[at].length.clone()), Val::Whole(Sum::just(1)))
                            }
                            _ => (Round::Any, Val::Nothing),
                        };
                        way.names.push((String::new(), counter));
                        ends.add(self.rounds(round, Some((&name.text, Val::Unknown)), body, way));
                    }
                    ends.forget_past(count);
                    return ends;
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
                    self.stuck |= !left.is_empty();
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
            StmtKind::Expect { condition } if self.rule => ends.next = self.expected(stmt, condition, way),
            StmtKind::Expect { condition } => ends.next = self.where_true(condition, way),
            StmtKind::Using { body: Some(body), settings, .. } => {
                let settings: Vec<&Expr> = settings.iter().map(|s| &s.value).collect();
                let way = self.unfollowed(&settings, way);
                ends = self.block(body, way);
            }
            StmtKind::Expr(expr) => {
                let ways = self.value(expr, way);
                ends.next.extend(ways.into_iter().map(|(way, _)| way));
            }
            // A function inside can change any name, whenever it's called.
            StmtKind::Function(_) => self.steps = STEPS + 1,
            _ => {
                let mut way = way.vaguely();
                self.loosen(&mut way, |_, held| held != Held::Locked);
                ends.next.push(way);
            }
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
        if self.trying {
            return self.first_rounds(&round, item, body, start);
        }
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
        // Nothing here says that a `while` ever ends.
        self.stuck |= matches!(round, Round::While(_));
        let grown = self.changed_lists(body, &start);
        'again: loop {
            if self.steps > STEPS {
                return Ends::default();
            }
            // Any round: what changes could be anything the facts allow.
            let mut any = start.clone().loosely();
            for at in &unknown {
                any.names[*at].1 = Val::Unknown;
            }
            let mut first = Vec::new();
            for at in &counts {
                let open = self.open();
                if let Val::Whole(was) = &start.names[*at].1 {
                    first.push((self.met, was.clone()));
                }
                any.names[*at].1 = Val::Whole(open);
            }
            for at in &grown {
                let open = self.open();
                first.push((self.met, start.lists[*at].length.clone()));
                any.lists[*at].length = open;
            }
            let mut stay: Vec<Sum> = Vec::new();
            for fact in self.likely(&round, &any, &first, &grown) {
                if fact.with(&first).is_some_and(|at_first| sure(&start.facts, &at_first)) {
                    stay.push(fact);
                }
            }
            loop {
                let Some(known) = any.knowing(&stay) else { return Ends::default() };
                let mut out = Ends::default();
                let mut ends = self.one_round(&round, &item, body, known, &mut out);
                if self.steps > STEPS {
                    return Ends::default();
                }
                let lasts = std::mem::take(&mut ends.next);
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
                        for ((id, _), at) in first.iter().zip(&counts) {
                            if let Val::Whole(value) = &way.names[*at].1 {
                                then.push((*id, value.clone()));
                            }
                        }
                        for ((id, _), at) in first[counts.len()..].iter().zip(&grown) {
                            then.push((*id, way.lists[*at].length.clone()));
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

    /// One time round. The ways that leave before it are added to `out`, and
    /// the ones that get to the next round are in `next`.
    fn one_round(
        &mut self,
        round: &Round<'a>,
        item: &Option<(&str, Val)>,
        body: &'a [Stmt],
        way: Way,
        out: &mut Ends,
    ) -> Ends {
        let count = way.names.len();
        let mut ends = Ends::default();
        for (mut way, goes_on) in self.goes_on(round, way) {
            if !goes_on {
                out.next.push(way);
                continue;
            }
            if let Some((name, value)) = item {
                let value = match round {
                    Round::UpTo(at, _) if *value == Val::Nothing => way.names[*at].1.clone(),
                    _ => value.clone(),
                };
                way.names.push((name.to_string(), value));
            }
            ends.add(self.lines(body, vec![way]));
        }
        ends.forget_past(count);
        let again = std::mem::take(&mut ends.again);
        ends.next.extend(again);
        if let Round::UpTo(at, _) = round {
            for way in &mut ends.next {
                if let Val::Whole(counter) = &way.names[*at].1 {
                    way.names[*at].1 = counter.plus(1).map_or(Val::Unknown, Val::Whole);
                }
            }
        }
        ends
    }

    /// The ways out of a loop that take a few rounds or fewer.
    fn first_rounds(&mut self, round: &Round<'a>, item: Option<(&str, Val)>, body: &'a [Stmt], start: Way) -> Ends {
        let mut out = Ends::default();
        let mut now = vec![start];
        for _ in 0..=ROUNDS {
            let mut next = Vec::new();
            for way in now {
                if self.steps > STEPS {
                    return Ends::default();
                }
                if !way.exact {
                    continue;
                }
                let mut ends = self.one_round(round, &item, body, way, &mut out);
                next.append(&mut ends.next);
                out.next.append(&mut ends.breaks);
                out.gives.append(&mut ends.gives);
            }
            now = next;
        }
        out
    }

    fn goes_on(&mut self, round: &Round<'a>, way: Way) -> Vec<(Way, bool)> {
        match round {
            Round::While(condition) => self.whether(condition, way),
            Round::UpTo(at, end) => {
                let counter = way.names[*at].1.clone();
                self.compared(BinaryOp::LessOrEqual, &counter, &Val::Whole(end.clone()), way)
            }
            Round::Any => vec![(way.clone().vaguely(), true), (way.vaguely(), false)],
        }
    }

    /// Facts that may hold each time round.
    fn likely(&mut self, round: &Round<'a>, any: &Way, first: &[(usize, Sum)], grown: &[usize]) -> Vec<Sum> {
        let mut out: Vec<Option<Sum>> = Vec::new();
        for (id, was) in first {
            let now = Sum::open(*id);
            out.push(now.and(-1, was));
            out.push(was.and(-1, &now));
            out.push(Some(now.clone()));
            out.push(now.plus(-1));
            let named = any.names.iter().filter_map(|(_, value)| match value {
                Val::Whole(sum) => Some(sum),
                _ => None,
            });
            for other in named.chain(any.lists.iter().map(|l| &l.length)) {
                if *other != now {
                    out.push(now.and(-1, other));
                    out.push(other.and(-1, &now));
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
                let wholes = first.len() - grown.len();
                for (i, (id, _)) in first.iter().enumerate() {
                    asked.names = self.given.clone();
                    let result = if i < wholes { Val::Whole(Sum::open(*id)) } else { Val::List(grown[i - wholes]) };
                    asked.names.push(("result".to_string(), result));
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
        let before = (std::mem::replace(&mut self.telling, false), self.stuck);
        let mut ways = self.where_true(condition, way);
        (self.telling, self.stuck) = before;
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
                        _ => out.push((self.unfollowed(&[right], way), Val::Unknown)),
                    }
                }
                out
            }
            ExprKind::Binary { op: BinaryOp::OrElse, left, right } => {
                let mut out = Vec::new();
                for (way, value) in self.value(left, way) {
                    match value {
                        Val::Err | Val::Nothing => out.extend(self.value(right, way)),
                        Val::Ok(value) => out.push((way, *value)),
                        Val::Unknown => {
                            let way = way.vaguely();
                            out.push((way.clone(), Val::Unknown));
                            out.extend(self.value(right, way));
                        }
                        value => out.push((way, value)),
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
                        // These end the function here. In a test, they end that.
                        Val::Err | Val::Nothing => {
                            self.stuck |= value == Val::Err || self.inside.len() == 1;
                            self.passed_up.push((way, value));
                        }
                        Val::Ok(value) => out.push((way, *value)),
                        Val::Unknown => {
                            let way = way.vaguely();
                            self.passed_up.push((way.clone(), Val::Unknown));
                            out.push((way, Val::Unknown));
                        }
                        value => out.push((way, value)),
                    }
                }
                out
            }
            ExprKind::Call { func, args } => self.call(expr, func, args, way),
            ExprKind::List(items) if self.lists => {
                let ways = self.values(items, way);
                let made = |(mut way, values): (Way, Vec<Val>)| {
                    let list = way.list(Sum::just(values.len() as i64), Held::Here);
                    (way, list)
                };
                ways.into_iter().map(made).collect()
            }
            ExprKind::Index { target, index } => {
                let mut out = Vec::new();
                for (way, list) in self.value(target, way) {
                    for (way, place) in self.value(index, way) {
                        match (&list, place) {
                            (Val::List(at), Val::Whole(place)) => out.extend(self.item(expr, *at, &place, way)),
                            _ => out.push((way.vaguely(), Val::Unknown)),
                        }
                    }
                }
                out
            }
            ExprKind::Field { target, name } if name.text == "length" => {
                let mut out = Vec::new();
                for (way, value) in self.value(target, way) {
                    out.push(match value {
                        Val::List(at) => {
                            let length = way.lists[at].length.clone();
                            (way, Val::Whole(length))
                        }
                        _ => (way.vaguely(), Val::Unknown),
                    });
                }
                out
            }
            _ => vec![(self.unfollowed(&[expr], way), Val::Unknown)],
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
        // `xs + ys` is a new list.
        if let (BinaryOp::Add, Val::List(a), Val::List(b)) = (op, &left, &right) {
            let mut way = way;
            let Some(length) = way.lists[*a].length.and(1, &way.lists[*b].length) else {
                return vec![self.some_list(way, None, Held::Here)];
            };
            let list = way.list(length, Held::Here);
            return vec![(way, list)];
        }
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
        let mut way = way.loosely();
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
            way = way.loosely();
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
        // It stops when b is 0.
        self.stuck |= b.times(-1).is_none_or(|less| way.knowing(&[b.clone(), less]).is_some());
        let left = self.open();
        let mut out = Vec::new();
        for side in [1, -1] {
            // By more than 0 it's from 0 up, and by less from 0 down.
            let size = b.times(side).and_then(|b| b.plus(-1));
            let part = left.times(side);
            let room = size.as_ref().zip(part.as_ref()).and_then(|(size, part)| size.and(-1, part));
            if let (Some(size), Some(part), Some(room)) = (size, part, room) {
                if let Some(way) = way.knowing(&[size, part, room]) {
                    out.push((way.loosely(), Val::Whole(left.clone())));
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
                (_, Val::List(_), Val::List(_)) => unsure(way),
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

    /// `xs[i]`: it stops unless i is one of the places in the list, which
    /// from the end are -1, -2 and so on.
    fn item(&mut self, all: &Expr, at: usize, place: &Sum, way: Way) -> Vec<(Way, Val)> {
        let length = way.lists[at].length.clone();
        let mut out = Vec::new();
        let place = Val::Whole(place.clone());
        let first = length.times(-1).map_or(Val::Unknown, Val::Whole);
        for (way, past) in self.compared(BinaryOp::GreaterOrEqual, &place, &Val::Whole(length), way) {
            if past {
                self.not_there(all, at, &way);
                continue;
            }
            for (way, before) in self.compared(BinaryOp::Less, &place, &first, way) {
                if before {
                    self.not_there(all, at, &way);
                } else {
                    out.push((way, Val::Unknown));
                }
            }
        }
        out
    }

    /// There's no item there, on this way.
    fn not_there(&mut self, all: &Expr, at: usize, way: &Way) {
        self.stuck = true;
        let ExprKind::Index { target, index } = &all.kind else { return };
        if !self.telling || self.inside.len() > 1 || self.told_at(all.span) {
            return;
        }
        let mut facts = way.facts.clone();
        if !way.lists[at].sure {
            // A dictionary can have any key, but not when it's empty.
            facts.extend(way.lists[at].length.times(-1));
        }
        let solved = if way.exact { solve(&facts) } else { Solved::Unsure };
        let Solved::Yes(numbers) = solved else {
            self.unshown = true;
            return;
        };
        let when = self.when(&numbers);
        let here = self.here();
        self.note(
            format!("there's no item at {}[{}]{when}, so this can stop the program.", written(target), written(index)),
            all.span,
            format!("check that it's there first, or add a needs line to {here} that rules those values out."),
        );
    }

    /// What to call the function being looked at.
    fn here(&self) -> String {
        if self.rule { "the test".to_string() } else { self.inside[0].name.text.clone() }
    }

    fn told_at(&self, span: Span) -> bool {
        self.notes.iter().any(|note| note.span.is_some_and(|with| key(with) == key(span)))
    }

    // ---- Calls ----

    fn call(&mut self, call: &'a Expr, func: &'a Expr, args: &'a [Expr], way: Way) -> Vec<(Way, Val)> {
        if args.iter().any(|a| matches!(a.kind, ExprKind::Named { .. })) {
            return vec![(self.unfollowed(&[call], way), Val::Unknown)];
        }
        match self.info.calls.get(&key(call.span)) {
            Some(Callee::Builtin(b)) => {
                let of_math = rove_library::catalog::module_of(b).is_some_and(|m| m.name == "math");
                let plain = rove_library::catalog::module_of(b).is_none();
                match b.name {
                    "stop" if plain => {
                        self.stuck = true;
                        Vec::new()
                    }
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
                    "map" | "filter" if plain && args.len() == 2 && self.quiet(call, &mut |_| false) => {
                        let mut out = Vec::new();
                        for (mut way, value) in self.value(&args[0], way) {
                            let Val::List(at) = value else {
                                out.push((way.vaguely(), Val::Unknown));
                                continue;
                            };
                            let length = way.lists[at].length.clone();
                            if b.name == "filter" {
                                out.push(self.some_list(way, Some(&length), Held::Here));
                            } else {
                                // What it does with each item can stop it.
                                let list = way.list(length, Held::Here);
                                out.push((way.vaguely(), list));
                            }
                        }
                        out
                    }
                    "min" | "max" if plain && args.len() == 1 => match &args[0].kind {
                        ExprKind::List(items) if !items.is_empty() => self.picked(b.name == "min", items, way),
                        _ => vec![(self.unfollowed(&[call], way), Val::Unknown)],
                    },
                    _ => vec![(self.unfollowed(&[call], way), Val::Unknown)],
                }
            }
            Some(Callee::User(at)) => {
                let Some(f) = self.functions.iter().find(|f| key(f.name.span) == *at).copied() else {
                    return vec![(self.unfollowed(&[call], way), Val::Unknown)];
                };
                let plain = f.settings.is_empty() && f.params.len() == args.len();
                if !plain {
                    return vec![(self.unfollowed(&[call], way), Val::Unknown)];
                }
                let mut out = Vec::new();
                for (way, values) in self.values(args, way) {
                    out.extend(self.called(call, f, values, way));
                }
                out
            }
            None => match &func.kind {
                ExprKind::Field { target, name } => self.action(call, target, &name.text, args, way),
                _ => vec![(self.unfollowed(&[call], way), Val::Unknown)],
            },
            _ => vec![(self.unfollowed(&[call], way), Val::Unknown)],
        }
    }

    /// `target.name(args)`: only what's done with a list is followed.
    fn action(&mut self, call: &'a Expr, target: &'a Expr, name: &str, args: &'a [Expr], way: Way) -> Vec<(Way, Val)> {
        let mut out = Vec::new();
        for (way, target) in self.value(target, way) {
            let Val::List(at) = target else {
                out.push((self.unfollowed(&[call], way), Val::Unknown));
                continue;
            };
            for (mut way, _) in self.values(args, way) {
                let locked = way.lists[at].held == Held::Locked;
                match (name, args.len()) {
                    ("add", 1) if !locked => {
                        self.resized(&mut way, at, 1);
                        out.push((way, Val::Nothing));
                    }
                    ("pop", 0) | ("remove", 1) if !locked => {
                        // It stops when there's nothing to take.
                        let one = way.lists[at].length.plus(-1);
                        self.stuck |= !one.as_ref().is_some_and(|one| sure(&way.facts, one));
                        let Some(mut way) = one.map_or(Some(way.clone()), |one| way.knowing(&[one])) else { continue };
                        self.resized(&mut way, at, -1);
                        way.exact &= name == "pop";
                        way.sure &= name == "pop";
                        out.push((way, if name == "pop" { Val::Unknown } else { Val::Nothing }));
                    }
                    ("add" | "pop" | "remove", _) if locked => self.stuck = true,
                    ("slice", _) => {
                        let most = way.lists[at].length.clone();
                        out.push(self.some_list(way, Some(&most), Held::Here));
                    }
                    ("contains" | "find", 1) => out.push((way.vaguely(), Val::Unknown)),
                    _ => out.push((self.unfollowed(&[call], way), Val::Unknown)),
                }
            }
        }
        out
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
        let right = |(value, takes): (&Val, Takes)| match takes {
            Takes::Whole => matches!(value, Val::Whole(_)),
            Takes::List => matches!(value, Val::List(_)),
            Takes::Other => false,
        };
        let expected = values.iter().zip(self.takes(f)).all(right);
        let handed: Vec<usize> = values.iter().filter_map(|v| if let Val::List(at) = v { Some(*at) } else { None }).collect();
        let names: Vec<(String, Val)> =
            f.params.iter().map(|p| p.name.text.clone()).zip(values).collect();
        // A kind that isn't sure to fit can stop it.
        let of_items = |p: &Param| p.kind.as_ref().is_some_and(|k| list_of(&k.text).is_some());
        let kinds = f.params.iter().any(Param::checks) && (!expected || f.params.iter().any(of_items));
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
        // What the caller's line passed up is the caller's.
        let passed_up = std::mem::take(&mut self.passed_up);
        self.inside.push(f);
        let follow = self.trying || (self.rule && !around);
        if follow && (makes_promises(f) || around) && !deep {
            // What it really gives back, when that keeps its promises.
            for mut way in ways {
                way.exact &= !kinds;
                way.sure &= !kinds;
                way.names = names.clone();
                let ends = self.lines(&f.body, vec![way]);
                let nothing = ends.next.into_iter().map(|way| (way, Val::Nothing));
                for (way, given) in ends.gives.into_iter().chain(nothing) {
                    let result = match &given {
                        Val::Err => {
                            out.push((way, given));
                            continue;
                        }
                        Val::Ok(value) => (**value).clone(),
                        value => value.clone(),
                    };
                    let kept = self.keeping(f, &names, &result, way);
                    out.extend(kept.into_iter().map(|way| (way, given.clone())));
                }
            }
        } else if makes_promises(f) || around || deep {
            let quiet = self.quiet.contains(&f.name.text);
            let gives_whole = expected && self.give_whole.contains(&f.name.text);
            let gives_list = expected && self.give_list.contains(&f.name.text);
            let given = self.open();
            for mut way in ways {
                if !quiet {
                    self.loosen(&mut way, |_, held| held != Held::Locked);
                }
                // It may give back, or keep, a list it was handed.
                for list in &mut way.lists {
                    if list.held == Held::Here {
                        list.held = Held::Outside;
                    }
                }
                let mut result = Val::Unknown;
                if gives_whole {
                    result = Val::Whole(given.clone());
                } else if gives_list {
                    way.facts.push(given.clone());
                    result = way.list(given.clone(), Held::Outside);
                    let sure = handed.iter().all(|at| way.lists[*at].sure);
                    if let Some(new) = way.lists.last_mut() {
                        new.sure = sure;
                    }
                }
                let kept = self.keeping(f, &names, &result, way);
                out.extend(kept.into_iter().map(|way| (way.vaguely(), result.clone())));
            }
        } else {
            for mut way in ways {
                way.exact &= !kinds;
                way.sure &= !kinds;
                way.names = names.clone();
                let ends = self.lines(&f.body, vec![way]);
                out.extend(ends.gives);
                out.extend(ends.next.into_iter().map(|way| (way, Val::Nothing)));
            }
        }
        self.inside.pop();
        self.passed_up = passed_up;
        for (way, _) in &mut out {
            way.names = outside.clone();
        }
        out
    }

    /// The ways on which this result keeps what the function promises.
    fn keeping(&mut self, f: &'a Function, names: &[(String, Val)], result: &Val, way: Way) -> Vec<Way> {
        let mut ways = vec![way];
        for stmt in self.promises_of(f) {
            let StmtKind::Promise { condition, .. } = &stmt.kind else { continue };
            let mut kept = Vec::new();
            for mut way in ways {
                way.names = names.to_vec();
                way.names.push(("result".to_string(), result.clone()));
                let ways = self.whether(condition, way);
                self.stuck |= ways.iter().any(|(_, yes)| !yes);
                kept.extend(ways.into_iter().filter(|(_, yes)| *yes).map(|(way, _)| way));
            }
            ways = kept;
        }
        ways
    }

    /// A call that can't go on, because of what the function needs.
    fn not_met(&mut self, call: &Expr, f: &Function, condition: &Expr, way: &Way) {
        self.stuck = true;
        if !self.telling || self.inside.len() > 1 || self.told_at(call.span) {
            return;
        }
        let solved = if way.exact { solve(&way.facts) } else { Solved::Unsure };
        let Solved::Yes(numbers) = solved else {
            self.unshown = true;
            return;
        };
        let when = self.when(&numbers);
        let isnt = if when.is_empty() { ", which isn't so here".to_string() } else { format!(", which isn't so{when}") };
        let here = self.here();
        self.note(
            format!("{} needs {}{isnt}, so this call can stop the program.", f.name.text, written(condition)),
            call.span,
            format!("check for that before the call, or say what {here} needs too."),
        );
    }

    /// Something that's wrong, with values that show it.
    fn goes_wrong(&mut self, message: String, span: Span, fix: String) {
        self.notes.push(RoveError::new(message, span).with_fix(fix));
    }

    /// Something that can go wrong, when a caller lets it.
    fn note(&mut self, message: String, span: Span, fix: String) {
        let mut note = RoveError::new(message, span).with_fix(fix);
        note.when = When::Note;
        self.notes.push(note);
    }
}

/// "1 item" or "3 items"
fn items(count: i64) -> String {
    format!("{count} item{}", if count == 1 { "" } else { "s" })
}

/// Names these lines make.
fn names_made<'a>(statements: &'a [Stmt], out: &mut HashSet<&'a str>) {
    for stmt in statements {
        match &stmt.kind {
            StmtKind::Let { name, .. } | StmtKind::For { name, .. } => {
                out.insert(&name.text);
            }
            StmtKind::Match { arms, .. } => {
                out.extend(arms.iter().flat_map(|arm| arm.pattern.names()).map(|name| name.text.as_str()));
            }
            _ => {}
        }
        for block in blocks(stmt) {
            names_made(block, out);
        }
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
    let list = |v: &Val| matches!(v, Val::List(_));
    let known = |v: &Val| known(v) || (list(v) && !(list(left) && list(right)));
    wholes || (known(left) && known(right) && matches!(op, BinaryOp::Equal | BinaryOp::NotEqual))
}

#[cfg(test)]
mod tests {
    /// The messages, then the functions that were proved.
    fn found(source: &str) -> (Vec<String>, Vec<String>) {
        let mut program = rove_reader::read(source).unwrap();
        rove_reader::lower::lower(&mut program).unwrap();
        let checked = crate::check(&program).unwrap();
        let super::Found { notes, proved, .. } = super::find_proofs(&program.statements, &checked);
        (notes.into_iter().map(|n| n.message).collect(), proved.into_iter().map(|p| p.name).collect())
    }

    #[test]
    fn what_a_question_mark_hands_back() {
        let room = "fn room(guest: number):\n    if guest > 1000:\n        return nothing\n    return guest\n\n";
        let price = format!("{room}fn price(guest: number):\n    promises result == 50\n    let _room = room(guest)?\n    return 50\n");
        assert_eq!(found(&price).0, ["price doesn't keep this promise when guest is 1001: it gives back nothing."]);
        let rule = format!("{room}fn plain(guest: number):\n    let _room = room(guest)?\n    return 50\n\ntest \"it\" for any guest:\n    expect plain(guest) == 50\n");
        assert_eq!(found(&rule).0, ["this fails when guest is 1001."]);
        // Whether the text has an @ isn't known.
        let at = "fn at(name: text):\n    promises result == 50\n    let _at = name.find(\"@\")?\n    return 50\n";
        assert_eq!(found(at), (vec![], vec![]));
    }

    #[test]
    fn a_number_or_nothing_may_be_nothing() {
        let pages = "fn pages(size: number or nothing):\n    promises result > 0\n    if size == nothing:\n        return 0\n    return 1\n";
        assert!(!found(pages).1.contains(&"pages".to_string()));
    }

    #[test]
    fn a_new_key_may_be_written() {
        let keep = "fn remember(seen, id: number):\n    needs id > 0\n    seen[id] = true\n    return seen.length\n";
        assert_eq!(found(keep).0, Vec::<String>::new());
    }

    #[test]
    fn loops_keep_what_stays_true() {
        let source = "fn f(n):\n    needs n >= 0\n    promises result == n\n    var left = n\n    var count = 0\n    while left > 0:\n        left -= 1\n        count += 1\n    return count\n";
        assert_eq!(found(source), (vec![], vec!["f".to_string()]));
    }

    #[test]
    fn tests_for_any_values() {
        let bigger = "fn bigger(a, b):\n    if a > b:\n        return a\n    return b\n\n";
        let rule = |name: &str, body: &str| format!("{bigger}test \"{name}\" for any a, b:\n    {body}\n");
        let proved = |body: &str| found(&rule("it", body)) == (vec![], vec!["\"it\"".to_string()]);
        assert!(proved("expect bigger(a, b) == bigger(b, a)"));
        assert!(proved("expect a * b == b * a"));
        assert!(proved("needs b > 0\n    expect a % b < b"));
        assert_eq!(found(&rule("it", "expect bigger(a, b) == a")).0, ["this fails when a is -1 and b is 0."]);
        // It isn't enough that every expect it gets to is true.
        assert!(!proved("expect a % b == a % b"));
        assert!(!proved("if a > 5:\n        stop(\"no\")\n    expect true"));
        assert!(!proved("var n = a\n    while n != 0:\n        n -= 1\n    expect n == 0"));
        assert!(!proved("needs a > 0 and a < 0\n    expect true"));
        assert!(!proved("match a:\n        1 => print(1)\n    expect true"));
        assert!(!proved("let c = \"{a}\".upper()\n    expect true"));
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

    #[test]
    fn two_names_for_one_list() {
        // `var` shares a list and `let` copies it.
        let shared = "fn f(n):\n    promises result == 0\n    var a = [n]\n    var b = a\n    b.add(n)\n    return a.length - 1\n";
        assert_eq!(found(shared).0, ["f doesn't keep this promise when n is 0: it gives back 1."]);
        let copied = shared.replace("var b = a\n    b.add", "let b = a\n    a.add").replace("a.length - 1", "b.length - 1");
        assert_eq!(found(&copied), (vec![], vec!["f".to_string()]));
    }

    #[test]
    fn two_values_can_be_one_list() {
        let source = "fn f(xs: list, ys: list):\n    promises result == 0\n    let start = ys.length\n    xs.add(1)\n    return ys.length - start\n";
        assert_eq!(found(source), (vec![], vec![]));
    }

    #[test]
    fn a_list_handed_over_can_come_back() {
        let source = "fn same(xs: list):\n    promises result.length == xs.length\n    return xs\n\nfn f(n):\n    promises result == 1\n    var a = [n]\n    var b = same(a)\n    b.add(n)\n    return a.length\n";
        let note = "f doesn't keep this promise when n is 0: it gives back 2.".to_string();
        assert_eq!(found(source), (vec![note], vec!["same".to_string()]));
    }

    #[test]
    fn or_else_is_only_used_when_its_needed() {
        let source = "fn maybe(n):\n    if n > 9:\n        return n\n    return nothing\n\nfn f(n):\n    promises result > 100\n    let x = maybe(n) or else stop(\"too small\")\n    return x\n";
        assert_eq!(found(source), (vec!["f doesn't keep this promise when n is 10: it gives back 10.".to_string()], vec![]));
    }

    #[test]
    fn places_outside_a_list() {
        let source = "fn next(xs: list, i):\n    needs i >= 0 and i < xs.length\n    return xs[i + 1]\n\nfn last(xs: list):\n    needs xs.length > 0\n    return xs[-1]\n";
        assert_eq!(
            found(source).0,
            ["there's no item at xs[i + 1] when xs has 1 item and i is 0, so this can stop the program."]
        );
        // It could be a dictionary with that key.
        let unsure = "fn last(xs):\n    needs xs.length > 0\n    return xs[xs.length]\n";
        assert_eq!(found(unsure), (vec![], vec![]));
    }

    #[test]
    fn examples_from_the_first_rounds() {
        let source = "fn f(n):\n    promises result < 10\n    var sum = 0\n    for i in 1...n:\n        sum += i\n    return sum\n";
        assert_eq!(found(source).0, ["f doesn't keep this promise when n is 4: it gives back 10."]);
    }
}
