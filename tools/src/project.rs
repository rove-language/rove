//! What can only be told by looking at a whole project: its other files,
//! and its database.
//!
//! - SQL given to cellar is asked of an empty database with the project's
//!   own tables, so a misspelt column is found before the line runs.
//! - Words that go with a key, like the "done" in `{"state": "done"}`, are
//!   often made in one program and looked at in another, like a server and
//!   its page. One that nothing looks at, and that is one slip away from
//!   one that nothing makes, is most likely a typing mistake.
//! - What a key holds is said by its column, by a type with that field, and
//!   by every place that makes it. When they all say text, `row.words - 1`
//!   can't be right.
//!
//! All of these are notes. They keep quiet wherever something is unclear.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use rove_checker::{expressions, key, parts, without_name, Callee, Checked, Shape};
use rove_library::catalog::Returns;
use rove_reader::ast::*;
use rove_reader::error::{did_you_mean, edit_distance, When};
use rove_reader::lower::blocks;
use rove_reader::{Program, RoveError, Span};

use crate::compile::is_rove_file;
use crate::database::{makes_tables, Database, Trouble};
use crate::load::Loaded;

/// Files in the program's folder looked at besides the ones it uses.
const MOST_FILES: usize = 200;

pub fn notes(loaded: &[Loaded]) -> Vec<RoveError> {
    let main = loaded.last().expect("the program itself is last");
    let folder = main.source.path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let beside = files_beside(folder, loaded);

    let askers = Askers::of(loaded);
    // The database's tables: a folder of steps, or SQL written in the code.
    let mut folders = BTreeSet::new();
    let mut tables = Vec::new();
    let every = loaded.iter().filter(|l| l.module != "cellar").map(|l| &l.program).chain(&beside);
    for program in every {
        each_expr(&program.statements, &mut |e| match &e.kind {
            ExprKind::Text(sql) if makes_tables(sql) => tables.push(sql.as_str()),
            ExprKind::Call { func, args } => {
                if matches!(&func.kind, ExprKind::Field { target, name }
                    if name.text == "grow" && matches!(&target.kind, ExprKind::Name(n) if n == "cellar"))
                {
                    folders.extend(args.get(1).and_then(text_of));
                }
            }
            _ => {}
        });
    }
    // The folder can be named by the environment: this is the usual one.
    if loaded.iter().any(|l| l.module == "cellar") && folder.join("schema").is_dir() {
        folders.insert("schema");
    }
    let mut database = Database::of(folder, &folders, &tables);

    let mut out = Vec::new();
    if let Some(database) = &mut database {
        each_expr(&main.program.statements, &mut |e| {
            let Some((sql, at)) = askers.asked(e, loaded.len() - 1, &main.checked) else { return };
            if let Some(Trouble { message, name, near }) = database.trouble(&sql) {
                let found = note(message, place_of(&name, e).unwrap_or(at));
                out.push(match near {
                    Some(near) => found.with_pointer(format!("did you mean \"{near}\"?")),
                    None => found,
                });
            }
        });
    }

    let mut words = Words::default();
    let mut keys = Keys::default();
    if let Some(database) = &database {
        for (name, kind) in database.columns() {
            keys.say(&name, kind);
        }
    }
    for unit in loaded {
        // The words of packages and standard libraries are their own.
        let ours = home(&unit.source.path) == home(&main.source.path);
        if ours {
            words.look_through(&unit.program);
        }
        keys.look_through(&unit.program, Some(&unit.checked), ours);
    }
    for program in &beside {
        words.look_through(program);
        keys.look_through(program, None, true);
    }
    words.slips(&main.program, &mut out);
    keys.wrong(&main.program, &main.checked, &mut out);
    out
}

/// The folder a file is in, however its path is written.
fn home(path: &Path) -> Option<PathBuf> {
    path.canonicalize().ok()?.parent().map(Path::to_path_buf)
}

fn note(message: String, span: Span) -> RoveError {
    let mut note = RoveError::new(message, span);
    note.when = When::Note;
    note
}

/// The other Rove files in the program's folder, read. One that has a
/// mistake is left out.
fn files_beside(folder: &Path, loaded: &[Loaded]) -> Vec<Program> {
    let known: HashSet<_> = loaded.iter().filter_map(|l| l.source.path.canonicalize().ok()).collect();
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut paths: Vec<_> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| is_rove_file(p) && p.canonicalize().is_ok_and(|p| !known.contains(&p)))
        .collect();
    paths.sort();
    paths.truncate(MOST_FILES);
    paths
        .iter()
        .filter_map(|p| {
            let mut program = rove_reader::read(&std::fs::read_to_string(p).ok()?).ok()?;
            rove_reader::lower::lower(&mut program).ok()?;
            Some(program)
        })
        .collect()
}

/// Every expression in these lines, the ones inside others too.
fn each_expr<'a>(statements: &'a [Stmt], see: &mut impl FnMut(&'a Expr)) {
    for stmt in statements {
        for expr in expressions(stmt) {
            inside(expr, see);
        }
        for block in blocks(stmt) {
            each_expr(block, see);
        }
    }
}

fn inside<'a>(expr: &'a Expr, see: &mut impl FnMut(&'a Expr)) {
    see(expr);
    if let ExprKind::Lambda { body, .. } = &expr.kind {
        inside(body, see);
    }
    for part in parts(expr) {
        inside(part, see);
    }
}

fn text_of(expr: &Expr) -> Option<&str> {
    match &without_name(expr).kind {
        ExprKind::Text(text) => Some(text),
        _ => None,
    }
}

/// The key in `row.state` or `row["state"]`.
fn key_read(expr: &Expr) -> Option<&str> {
    match &expr.kind {
        ExprKind::Field { name, .. } => Some(&name.text),
        ExprKind::Index { index, .. } => text_of(index),
        _ => None,
    }
}

// ---- What cellar is asked ----

/// Where a name is written in a call that asks something: a key of the row,
/// or a word of the SQL.
fn place_of(name: &str, call: &Expr) -> Option<Span> {
    if name.is_empty() {
        return None;
    }
    let mut found = None;
    inside(call, &mut |e| match &e.kind {
        ExprKind::Text(text) if text == name && e.span.len == name.chars().count() + 2 => found = found.or(Some(e.span)),
        // With an escape in it, the letters aren't where they seem.
        ExprKind::Text(sql) if e.span.len == sql.chars().count() + 2 => {
            let whole = |at: usize| {
                let part = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
                !part(sql[..at].chars().next_back()) && !part(sql[at + name.len()..].chars().next())
            };
            if let Some((at, _)) = sql.match_indices(name).find(|(at, _)| whole(*at)) {
                let before = sql[..at].chars().count();
                found = found.or(Some(Span::new(e.span.line, e.span.col + 1 + before, name.chars().count())));
            }
        }
        _ => {}
    });
    found
}

/// Functions that ask a database something: cellar's own, and the ones a
/// project makes of them, like `fn first(sql, values = []) =
/// cellar.first(db, sql, values)`. For each, by its file and name: which of
/// cellar's it comes down to, and where the values for that one's second,
/// third and fourth place are given.
#[derive(Default)]
struct Askers(HashMap<(usize, String), (&'static str, [Option<usize>; 4])>);

const ASKING: [&str; 8] = ["run", "query", "first", "only", "value", "insert", "update", "delete"];

impl Askers {
    fn of(loaded: &[Loaded]) -> Askers {
        let mut askers = Askers::default();
        for (at, unit) in loaded.iter().enumerate() {
            if unit.module == "cellar" {
                for name in ASKING {
                    askers.0.insert((at, name.to_string()), (name, [Some(0), Some(1), Some(2), Some(3)]));
                }
                continue;
            }
            // One of these can use another that's further down.
            for _ in 0..3 {
                for stmt in &unit.program.statements {
                    if let StmtKind::Function(function) = &stmt.kind {
                        askers.look_at(function, at, &unit.checked);
                    }
                }
            }
        }
        askers
    }

    fn look_at(&mut self, function: &Function, at: usize, checked: &Checked) {
        let mut changed = Params::new();
        forget_changed(&function.body, &mut changed);
        let mut found = None;
        each_expr(&function.body, &mut |e| {
            let ExprKind::Call { args, .. } = &e.kind else { return };
            let Some((name, places, slots)) = self.call(e, args, at, checked) else { return };
            let given = places.map(|place| {
                let arg = without_name(&args[slots.iter().position(|s| Some(*s) == place)?]);
                let ExprKind::Name(name) = &arg.kind else { return None };
                function.params.iter().position(|p| p.name.text == *name).filter(|_| !changed.contains_key(name))
            });
            if given[1].is_some() {
                found = Some((name, given));
            }
        });
        if let Some(found) = found {
            self.0.insert((at, function.name.text.clone()), found);
        }
    }

    /// If this call asks something: what, and where its values are.
    fn call(&self, e: &Expr, args: &[Expr], at: usize, checked: &Checked) -> Option<(&'static str, [Option<usize>; 4], Vec<usize>)> {
        let callee = checked.calls.get(&key(e.span))?;
        let known = match callee {
            Callee::Module { unit, name } => self.0.get(&(*unit, name.clone())),
            Callee::User(place) => self.0.get(&(at, checked.functions.get(place)?.name.clone())),
            _ => None,
        };
        let (name, places) = known?;
        Some((name, *places, checked.slots(callee, args)))
    }

    fn asked(&self, expr: &Expr, at: usize, checked: &Checked) -> Option<(String, Span)> {
        let ExprKind::Call { args, .. } = &expr.kind else { return None };
        let (name, places, slots) = self.call(expr, args, at, checked)?;
        let arg = |place: usize| slots.iter().position(|s| Some(*s) == places[place]).map(|i| without_name(&args[i]));
        let second = arg(1)?;
        let named = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        match name {
            "run" | "query" | "first" | "only" | "value" => {
                Some((text_of(second)?.to_string(), second.span))
            }
            "insert" | "update" => {
                let table = text_of(second).filter(|t| named(t))?;
                let row = arg(2)?;
                let mut columns = Vec::new();
                written_keys(row, &mut columns);
                columns.retain(|c| named(c));
                if name == "update" {
                    let set: Vec<String> = columns.iter().map(|c| format!("\"{c}\" = ?")).collect();
                    let set = if set.is_empty() { "rowid = rowid".to_string() } else { set.join(", ") };
                    let place = arg(3).and_then(text_of).unwrap_or("1");
                    return Some((format!("UPDATE \"{table}\" SET {set} WHERE {place}"), row.span));
                }
                let quoted: Vec<String> = columns.iter().map(|c| format!("\"{c}\"")).collect();
                // An INSERT that leaves some out is fine to prepare.
                let sql = if quoted.is_empty() {
                    format!("INSERT INTO \"{table}\" DEFAULT VALUES")
                } else {
                    format!("INSERT INTO \"{table}\" ({}) VALUES ({})", quoted.join(", "), vec!["?"; quoted.len()].join(", "))
                };
                Some((sql, row.span))
            }
            "delete" => {
                let table = text_of(second).filter(|t| named(t))?;
                let place = arg(2)?;
                Some((format!("DELETE FROM \"{table}\" WHERE {}", text_of(place)?), place.span))
            }
            _ => None,
        }
    }
}

/// The keys written out in `{"a": 1} + more`.
fn written_keys(expr: &Expr, out: &mut Vec<String>) {
    match &expr.kind {
        ExprKind::Dict(pairs) => {
            for name in pairs.iter().filter_map(|(k, _)| text_of(k)) {
                if !out.iter().any(|o| o == name) {
                    out.push(name.to_string());
                }
            }
        }
        ExprKind::Binary { op: BinaryOp::Add, left, right } => {
            written_keys(left, out);
            written_keys(right, out);
        }
        _ => {}
    }
}

// ---- Words that go with a key ----

#[derive(Default)]
struct Words<'a> {
    /// For each key, the words made for it, and the ones it's compared with.
    made: HashMap<String, BTreeSet<String>>,
    looked_for: HashMap<String, BTreeSet<String>>,
    /// Where each is written, in the program itself.
    places: Vec<(String, &'a str, Span, bool)>,
    /// Text in SQL, where a word can be made and looked for.
    others: HashSet<String>,
}

impl<'a> Words<'a> {
    fn look_through(&mut self, program: &'a Program) {
        self.places.clear();
        self.block(&program.statements, &mut HashMap::new());
    }

    /// `held`: the text each name in this function can be.
    fn block(&mut self, statements: &'a [Stmt], held: &mut HashMap<&'a str, Vec<&'a Expr>>) {
        for stmt in statements {
            match &stmt.kind {
                StmtKind::Let { name, value, .. } => {
                    held.insert(&name.text, vec![value]);
                }
                StmtKind::Assign { target, value, .. } => match &target.kind {
                    ExprKind::Name(name) => held.entry(name).or_default().push(value),
                    _ => {
                        if let Some(key) = key_read(target) {
                            self.makes(key, value, held);
                        }
                    }
                },
                StmtKind::Match { subject, arms } => {
                    if let Some(key) = key_read(subject) {
                        for arm in arms {
                            self.pattern(key, &arm.pattern);
                        }
                    }
                }
                _ => {}
            }
            for expr in expressions(stmt) {
                let mut found = Vec::new();
                inside(expr, &mut |e| found.push(e));
                for expr in found {
                    self.expr(expr, held);
                }
            }
            if let StmtKind::Function(function) = &stmt.kind {
                self.block(&function.body, &mut held.clone());
            } else {
                for block in blocks(stmt) {
                    self.block(block, held);
                }
            }
        }
    }

    fn pattern(&mut self, key: &str, pattern: &'a Pattern) {
        match &pattern.kind {
            PatternKind::Value(value) => self.looks_for(key, value),
            PatternKind::Either(several) => several.iter().for_each(|p| self.pattern(key, p)),
            _ => {}
        }
    }

    fn expr(&mut self, expr: &'a Expr, held: &HashMap<&'a str, Vec<&'a Expr>>) {
        match &expr.kind {
            ExprKind::Dict(pairs) => {
                for (key, value) in pairs {
                    if let Some(key) = text_of(key) {
                        self.makes(key, value, held);
                    }
                }
            }
            ExprKind::Binary { op: BinaryOp::Equal | BinaryOp::NotEqual, left, right } => {
                for (one, other) in [(left, right), (right, left)] {
                    if let Some(key) = key_read(one) {
                        self.looks_for(key, other);
                    }
                }
            }
            ExprKind::Named { name, value } => self.makes(&name.text, value, held),
            ExprKind::Text(text) if text.contains(' ') => {
                self.others.extend(text.split('\'').skip(1).step_by(2).map(str::to_string));
            }
            _ => {}
        }
    }

    fn makes(&mut self, key: &str, value: &'a Expr, held: &HashMap<&'a str, Vec<&'a Expr>>) {
        match &value.kind {
            ExprKind::Text(word) => {
                self.made.entry(key.to_string()).or_default().insert(word.clone());
                self.places.push((key.to_string(), word, value.span, true));
            }
            ExprKind::IfValue { yes, no, .. } => {
                self.makes(key, yes, held);
                self.makes(key, no, held);
            }
            ExprKind::Name(name) => {
                for value in held.get(name.as_str()).into_iter().flatten() {
                    // Only one step: `a = b` and `b = a` would go round.
                    if !matches!(value.kind, ExprKind::Name(_)) {
                        self.makes(key, value, held);
                    }
                }
            }
            _ => {}
        }
    }

    fn looks_for(&mut self, key: &str, value: &'a Expr) {
        if let ExprKind::Text(word) = &value.kind {
            self.looked_for.entry(key.to_string()).or_default().insert(word.clone());
            self.places.push((key.to_string(), word, value.span, false));
        }
    }

    fn slips(&mut self, main: &'a Program, out: &mut Vec<RoveError>) {
        // Once more, for where they are in this file.
        self.look_through(main);
        let none = BTreeSet::new();
        let mut told = HashSet::new();
        for (name, word, span, is_made) in &self.places {
            let made = self.made.get(name).unwrap_or(&none);
            let looked_for = self.looked_for.get(name).unwrap_or(&none);
            let (mine, theirs) = if *is_made { (made, looked_for) } else { (looked_for, made) };
            if theirs.contains(*word) || self.others.contains(*word) || !told.insert(key(*span)) {
                continue;
            }
            let near = theirs.iter().find(|other| {
                !mine.contains(*other) && !self.others.contains(*other) && word.len().min(other.len()) >= 3
                    && edit_distance(word, other) == 1
            });
            if let Some(near) = near {
                let message = if *is_made {
                    format!("nothing looks for \"{word}\" in {name}, and nothing makes the \"{near}\" that is looked for.")
                } else {
                    format!("nothing makes {name} \"{word}\", and nothing looks for the \"{near}\" that is made.")
                };
                out.push(note(message, *span).with_pointer(format!("did you mean \"{near}\"?")));
            }
        }
    }
}

// ---- What a key holds ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Holds {
    Number,
    Text,
    Bool,
    List,
    Named,
}

impl Holds {
    fn of_kind(kind: &str) -> Option<Holds> {
        match kind {
            "number" => Some(Holds::Number),
            "text" => Some(Holds::Text),
            "bool" => Some(Holds::Bool),
            "list" => Some(Holds::List),
            "function" | "any" => None,
            _ => Some(Holds::Named),
        }
    }

    fn of_shape(shape: Shape) -> Option<Holds> {
        match shape {
            Shape::Number => Some(Holds::Number),
            Shape::Text => Some(Holds::Text),
            Shape::Bool => Some(Holds::Bool),
            Shape::List => Some(Holds::List),
            Shape::Named => Some(Holds::Named),
            Shape::Function => None,
        }
    }

    fn described(self) -> &'static str {
        match self {
            Holds::Number => "a number",
            Holds::Text => "text",
            Holds::Bool => "true or false",
            Holds::List => "a list",
            Holds::Named => "a dictionary or a record",
        }
    }
}

/// What each key is known to hold. None once something about it is unclear.
#[derive(Default)]
struct Keys {
    known: BTreeMap<String, Option<BTreeSet<Holds>>>,
    /// Looking at the project's own files. In a package's, a value that
    /// isn't clear says nothing: most of them never get here.
    ours: bool,
}

type Params = HashMap<String, Option<Holds>>;

impl Keys {
    fn say(&mut self, name: &str, holds: Option<Holds>) {
        let known = self.known.entry(name.to_string()).or_insert_with(|| Some(BTreeSet::new()));
        match (known.as_mut(), holds) {
            (Some(known), Some(holds)) => {
                known.insert(holds);
            }
            _ => *known = None,
        }
    }

    fn look_through(&mut self, program: &Program, checked: Option<&Checked>, ours: bool) {
        self.ours = ours;
        self.block(&program.statements, checked, &mut Params::new());
    }

    fn block(&mut self, statements: &[Stmt], checked: Option<&Checked>, params: &mut Params) {
        for stmt in statements {
            match &stmt.kind {
                StmtKind::Type(made) => {
                    for field in &made.fields {
                        match &field.kind {
                            Some(kind) if kind.text != "any" => self.say(&field.name.text, Holds::of_kind(&kind.text)),
                            _ => self.say(&field.name.text, None),
                        }
                    }
                }
                StmtKind::Assign { target, op, value } => {
                    if let Some(name) = key_read(target) {
                        let adds = !matches!(op, AssignOp::Set);
                        if !adds {
                            self.given(name, value, checked, params);
                        }
                    }
                }
                StmtKind::Let { name, value, can_change: false } => {
                    params.insert(name.text.clone(), holds(value, checked, params));
                }
                _ => {}
            }
            for expr in expressions(stmt) {
                inside(expr, &mut |e| match &e.kind {
                    ExprKind::Dict(pairs) => {
                        for (name, value) in pairs {
                            if let Some(name) = text_of(name) {
                                self.given(name, value, checked, params);
                            }
                        }
                    }
                    ExprKind::Text(sql) if self.ours => self.renamed(sql),
                    ExprKind::TextWithSlots(parts) if self.ours => {
                        for part in parts {
                            if let TextPart::Plain(sql) = part {
                                self.renamed(sql);
                            }
                        }
                    }
                    _ => {}
                });
            }
            if let StmtKind::Function(function) = &stmt.kind {
                let mut inner = params.clone();
                for param in &function.params {
                    let kind = param.kind.as_ref().filter(|_| !param.or_nothing());
                    inner.insert(param.name.text.clone(), kind.and_then(|k| Holds::of_kind(&k.text)));
                }
                forget_changed(&function.body, &mut inner);
                self.block(&function.body, checked, &mut inner);
            } else {
                for block in blocks(stmt) {
                    self.block(block, checked, params);
                }
            }
        }
    }

    /// `count(*) AS words`: a column can be called anything there.
    fn renamed(&mut self, sql: &str) {
        let mut after = false;
        for word in sql.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|w| !w.is_empty()) {
            if after {
                self.known.insert(word.to_string(), None);
            }
            after = word.eq_ignore_ascii_case("as");
        }
    }

    fn given(&mut self, name: &str, value: &Expr, checked: Option<&Checked>, params: &Params) {
        match &value.kind {
            // Handed on, or not there: nothing new.
            ExprKind::Nothing => {}
            ExprKind::IfValue { yes, no, .. } => {
                self.given(name, yes, checked, params);
                self.given(name, no, checked, params);
            }
            _ if key_read(value) == Some(name) => {}
            _ => {
                let holds = holds(value, checked, params);
                if self.ours || holds.is_some() {
                    self.say(name, holds);
                }
            }
        }
    }

    fn wrong(&self, main: &Program, checked: &Checked, out: &mut Vec<RoveError>) {
        let known = |e: &Expr| -> Option<(String, Holds)> {
            let e = without_name(e);
            let ExprKind::Field { name, .. } = &e.kind else { return None };
            // A library's value, like math.pi, isn't in a dictionary.
            if matches!(&e.kind, ExprKind::Field { target, .. } if matches!(&target.kind, ExprKind::Name(n) if checked_module(n, main))) {
                return None;
            }
            let holds = self.known.get(&name.text)?.as_ref()?;
            // Text and numbers both: it depends on the row.
            (holds.len() == 1).then(|| (name.text.clone(), *holds.first().unwrap()))
        };
        let any = |e: &Expr| -> Option<(String, &BTreeSet<Holds>)> {
            let ExprKind::Field { name, target } = &without_name(e).kind else { return None };
            if matches!(&target.kind, ExprKind::Name(n) if checked_module(n, main)) {
                return None;
            }
            self.known.get(&name.text)?.as_ref().filter(|h| !h.is_empty()).map(|h| (name.text.clone(), h))
        };
        each_expr(&main.statements, &mut |e| match &e.kind {
            ExprKind::Binary { op: op @ (BinaryOp::Subtract | BinaryOp::Multiply | BinaryOp::Divide), left, right }
                if !checked.operators =>
            {
                for side in [left, right] {
                    if let Some((name, holds)) = known(side).filter(|(_, h)| *h != Holds::Number) {
                        let sign = match op {
                            BinaryOp::Subtract => "-",
                            BinaryOp::Multiply => "*",
                            _ => "/",
                        };
                        out.push(
                            note(format!("{sign} needs numbers, but {name} is {} everywhere else.", holds.described()), side.span)
                                .with_pointer(format!("{name} is {}", holds.described())),
                        );
                    }
                }
            }
            ExprKind::Call { args, .. } => {
                let Some(callee @ (Callee::User(_) | Callee::Module { .. })) = checked.calls.get(&key(e.span)) else { return };
                let function = checked.function(callee);
                for (arg, place) in args.iter().zip(checked.slots(callee, args)) {
                    let Some(takes) = function.kinds.get(place) else { continue };
                    let Some(want) = takes.kind.as_deref().and_then(Holds::of_kind) else { continue };
                    if let Some((name, holds)) = any(arg).filter(|(_, h)| !h.contains(&want)) {
                        let is: Vec<&str> = holds.iter().map(|h| h.described()).collect();
                        let is = is.join(" or ");
                        out.push(note(
                            format!("{} needs {} for {}, but {name} is {is} everywhere else.", function.name, want.described(), takes.name),
                            without_name(arg).span,
                        ));
                    }
                }
            }
            _ => {}
        });
    }
}

/// Is this name a library the file uses?
fn checked_module(name: &str, main: &Program) -> bool {
    main.statements.iter().any(|s| matches!(&s.kind, StmtKind::Use { module } if module.text == name))
}

/// A parameter that gets another value later can hold something else.
fn forget_changed(statements: &[Stmt], params: &mut Params) {
    for stmt in statements {
        match &stmt.kind {
            StmtKind::Assign { target: Expr { kind: ExprKind::Name(name), .. }, .. } => {
                params.insert(name.clone(), None);
            }
            StmtKind::Let { name, .. } | StmtKind::For { name, .. } => {
                params.insert(name.text.clone(), None);
            }
            _ => {}
        }
        for block in blocks(stmt) {
            forget_changed(block, params);
        }
    }
}

/// What a value surely is, or None.
fn holds(expr: &Expr, checked: Option<&Checked>, params: &Params) -> Option<Holds> {
    match &expr.kind {
        ExprKind::Whole(_) | ExprKind::Decimal(_) => Some(Holds::Number),
        ExprKind::Text(_) | ExprKind::TextWithSlots(_) => Some(Holds::Text),
        ExprKind::Bool(_) => Some(Holds::Bool),
        ExprKind::List(_) => Some(Holds::List),
        ExprKind::Dict(_) => Some(Holds::Named),
        ExprKind::Name(name) => params.get(name).copied().flatten(),
        ExprKind::Unary { op: UnaryOp::Not, .. } => Some(Holds::Bool),
        ExprKind::Unary { .. } => Some(Holds::Number),
        ExprKind::Binary { op, left, right } => match op {
            BinaryOp::Equal | BinaryOp::NotEqual => Some(Holds::Bool),
            BinaryOp::Add => {
                let left = holds(left, checked, params)?;
                (holds(right, checked, params)? == left).then_some(left)
            }
            _ => None,
        },
        ExprKind::Tagged { expr, .. } => holds(expr, checked, params),
        ExprKind::Call { func, args } => {
            if let Some(callee) = checked.and_then(|c| c.calls.get(&key(expr.span))) {
                return match callee {
                    // Part of some text is text, and part of a list a list.
                    Callee::Builtin(b) if b.name == "take" => holds(without_name(args.first()?), checked, params),
                    Callee::Builtin(b) => match b.returns {
                        Returns::Number => Some(Holds::Number),
                        Returns::Text => Some(Holds::Text),
                        Returns::Bool => Some(Holds::Bool),
                        Returns::List => Some(Holds::List),
                        Returns::Dict => Some(Holds::Named),
                        _ => None,
                    },
                    Callee::Type(_) | Callee::ModuleType { .. } => Some(Holds::Named),
                    Callee::User(_) | Callee::Module { .. } => {
                        checked.and_then(|c| c.function(callee).gives).and_then(Holds::of_shape)
                    }
                    Callee::C(_) => None,
                };
            }
            match &func.kind {
                // Only text has these.
                ExprKind::Field { name, .. } if ["trim", "upper", "lower", "repeat"].contains(&name.text.as_str()) => Some(Holds::Text),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The name closest to a misspelt one.
pub fn closest(word: &str, names: &BTreeSet<String>) -> Option<String> {
    did_you_mean(word, names.iter().map(String::as_str))
}
