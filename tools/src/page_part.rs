//! What a page gets of a program with `server fn` in it.
//!
//! A file can hold both what the server does and what the page does, like
//! the functions that save notes next to the ones that check them. A page's
//! build takes out every `server fn`, and all that only those use: other
//! functions, values at the top of a file like `let db = cellar.open(...)`,
//! and the C behind them. They are taken out of the text of the files, with
//! the lines left empty, so nothing of them can end up in the page: not in
//! the program, not in its source map, and not in the lines its reports
//! show. The files are then read and checked again, which would notice if
//! something the page needs was gone.
//!
//! A page whose own code uses a `server fn` is a mistake.
//!
//! A program without `server fn` is left as it is.

use std::collections::{BTreeSet, HashMap, VecDeque};

use rove_checker::Reach;
use rove_reader::ast::{ExprKind, Function, Stmt, StmtKind};
use rove_reader::{RoveError, Span};

use crate::compile::{Failure, Report, Source};
use crate::load::{load_all, load_with, Loaded};
use crate::project::each_expr;

/// Something made at the top of a file: which file, and its name.
type Made = (usize, String);

/// The program and its libraries, as [`load_all`] gives them, with only what
/// a page gets.
pub fn load(main: Source) -> Result<Vec<Loaded>, Failure> {
    let loaded = load_all(main.clone())?;
    let servers: Vec<Made> = made_in(&loaded, |s| matches!(&s.kind, StmtKind::Function(Function { server: true, .. })));
    if servers.is_empty() {
        return Ok(loaded);
    }
    let for_server = follow(&loaded, servers.clone()).0;
    // A page starts by running the lines at the top of each file. A value
    // made there only for the server isn't one of them.
    let values = made_in(&loaded, |s| matches!(s.kind, StmtKind::Let { .. }));
    let mut start: Vec<Made> = values.into_iter().filter(|v| !for_server.contains(v)).collect();
    for (unit, l) in loaded.iter().enumerate() {
        start.extend(l.checked.reaches.iter().filter(|r| r.from.is_none()).map(|r| (r.unit.unwrap_or(unit), r.name.clone())));
        for stmt in &l.program.statements {
            // A type's operators are functions its values bring along.
            if let StmtKind::Type(decl) = &stmt.kind {
                start.extend(decl.operators.iter().map(|o| (unit, o.function.text.clone())));
            }
        }
    }
    let (for_page, used_by) = follow(&loaded, start);
    if let Some(server) = servers.iter().find(|s| for_page.contains(s)) {
        return Err(called_from_page(&loaded, server, used_by.get(server)));
    }
    let texts = loaded.iter().enumerate().map(|(unit, l)| (l.source.path.clone(), without(l, unit, &for_page))).collect();
    load_with(main, texts)
}

/// The names these statements at the top of the files make.
fn made_in(loaded: &[Loaded], wanted: impl Fn(&Stmt) -> bool) -> Vec<Made> {
    let mut out = Vec::new();
    for (unit, l) in loaded.iter().enumerate() {
        out.extend(l.program.statements.iter().filter(|s| wanted(s)).filter_map(name_of).map(|n| (unit, n)));
    }
    out
}

fn name_of(stmt: &Stmt) -> Option<String> {
    match &stmt.kind {
        StmtKind::Function(f) => Some(f.name.text.clone()),
        StmtKind::Let { name, .. } => Some(name.text.clone()),
        StmtKind::CFunction(f) => Some(f.rove_name().text.clone()),
        _ => None,
    }
}

/// Everything `start` uses, with what that uses, and so on; and for each,
/// the first thing found that uses it.
fn follow(loaded: &[Loaded], start: Vec<Made>) -> (BTreeSet<Made>, HashMap<Made, Made>) {
    let mut found: BTreeSet<Made> = start.iter().cloned().collect();
    let mut used_by = HashMap::new();
    let mut next: VecDeque<Made> = start.into();
    while let Some((unit, name)) = next.pop_front() {
        for Reach { unit: there, name: to, .. } in
            loaded[unit].checked.reaches.iter().filter(|r| r.from.as_ref() == Some(&name))
        {
            let to = (there.unwrap_or(unit), to.clone());
            if found.insert(to.clone()) {
                used_by.insert(to.clone(), (unit, name.clone()));
                next.push_back(to);
            }
        }
    }
    (found, used_by)
}

/// The text of a file with the lines of everything the page doesn't need
/// left empty, and of the comment right above each.
fn without(l: &Loaded, unit: usize, for_page: &BTreeSet<Made>) -> String {
    let statements = &l.program.statements;
    let calls_c = statements.iter().any(|s| {
        matches!(s.kind, StmtKind::CFunction(_)) && name_of(s).is_some_and(|n| for_page.contains(&(unit, n)))
    });
    // Rove adds statements of its own, at the line of the one they're for.
    let mut keep: HashMap<usize, bool> = HashMap::new();
    for stmt in statements {
        let kept = match &stmt.kind {
            StmtKind::Test { .. } => false,
            StmtKind::UseC { .. } => calls_c,
            _ => name_of(stmt).is_none_or(|name| for_page.contains(&(unit, name))),
        };
        *keep.entry(stmt.span.line).or_insert(false) |= kept;
    }
    let mut starts: Vec<usize> = keep.keys().copied().collect();
    starts.sort_unstable();
    let mut lines: Vec<&str> = l.source.text.split('\n').collect();
    let between = |line: &str| line.trim().is_empty() || line.starts_with('#');
    for (i, start) in starts.iter().enumerate().filter(|(_, start)| !keep[start]) {
        let mut end = starts.get(i + 1).map_or(lines.len(), |next| next - 1);
        while end > *start && between(lines[end - 1]) {
            end -= 1;
        }
        let mut first = start - 1;
        while first > 0 && lines[first - 1].starts_with('#') {
            first -= 1;
        }
        lines[first..end].fill("");
    }
    lines.join("\n")
}

/// The mistake of a page that uses `server`, at the place that does.
fn called_from_page(loaded: &[Loaded], server: &Made, by: Option<&Made>) -> Failure {
    let (home, name) = server;
    // Used by a line at the top of a file when nothing with a name does.
    let places: Vec<(usize, Option<&str>)> = match by {
        Some((unit, by)) => vec![(*unit, Some(by))],
        None => (0..loaded.len()).rev().map(|unit| (unit, None)).collect(),
    };
    let (unit, span) = places
        .iter()
        .find_map(|(unit, by)| Some((*unit, place_of(&loaded[*unit], *unit == *home, *home, name, *by)?)))
        .unwrap_or_else(|| (*home, made_at(&loaded[*home], name)));
    let error = RoveError::new(format!("{name} runs on the server, so a page can't call it."), span).with_fix(
        "give it an address in the server's program, like \"/api/notes\", and ask for that\n  \
         here, as in: wire.ask(\"/api/notes\")",
    );
    Failure::Rove(Report::one(error, &loaded[unit].source))
}

/// Where a function is made.
fn made_at(l: &Loaded, name: &str) -> Span {
    let mut functions = l.program.statements.iter().filter_map(|s| match &s.kind {
        StmtKind::Function(f) => Some(&f.name),
        _ => None,
    });
    functions.find(|n| n.text == name).map_or(Span::new(1, 1, 1), |n| n.span)
}

/// Where the code of `by` (or a line at the top that makes nothing) names
/// `name`, which the file `home` makes.
fn place_of(l: &Loaded, here: bool, home: usize, name: &str, by: Option<&str>) -> Option<Span> {
    let mut found = None;
    for stmt in &l.program.statements {
        let made = name_of(stmt);
        if matches!(stmt.kind, StmtKind::Test { .. }) || by.is_some_and(|by| made.as_deref() != Some(by)) {
            continue;
        }
        // Without `by`, functions don't count, but values do: making them
        // is something the page does.
        if by.is_none() && matches!(stmt.kind, StmtKind::Function(_)) {
            continue;
        }
        each_expr(std::slice::from_ref(stmt), &mut |e| {
            let is_it = match &e.kind {
                ExprKind::Name(n) => here && n == name,
                ExprKind::Field { target, name: field } => {
                    field.text == name && matches!(&target.kind, ExprKind::Name(m) if l.uses.get(m) == Some(&home))
                }
                _ => false,
            };
            if is_it && found.is_none() {
                found = Some(e.span);
            }
        });
        if found.is_some() {
            break;
        }
    }
    found
}
