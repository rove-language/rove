//! What the rows of a query hold.
//!
//! The project's own tables say which columns `SELECT id, title FROM chats`
//! gives, so `row.owner` on one of its rows is a mistake, and so is giving
//! the row to something that needs a `Chat` with an owner. A row is followed
//! through names that don't change, loops, `map` and `filter`, and what
//! functions give back. Where it can't be followed, nothing is said.

use std::collections::{HashMap, HashSet};

use rove_checker::{key, parts, without_name, Callee, Checked, FieldInfo, TypeInfo};
use rove_library::catalog::{module_of, Returns};
use rove_reader::ast::*;
use rove_reader::error::did_you_mean;
use rove_reader::lower::blocks;
use rove_reader::{RoveError, Span};

use crate::database::Database;
use crate::load::Loaded;
use crate::project::{named_texts, note, text_of, written_keys, written_out, Holds};
use crate::reads::{may_end};

/// A row, or a list of them.
#[derive(Clone)]
struct Rows {
    list: bool,
    /// Inside an ok(...).
    ok: bool,
    /// They were given to the function that's looked at: see `lacks`.
    given: bool,
    of: Of,
}

#[derive(Clone)]
enum Of {
    /// Each column, and what it holds where the table says so.
    Columns(Vec<(String, Option<Holds>)>),
    /// The SQL is this value of the function it's in.
    Sql(usize),
}

impl Rows {
    fn known(&self) -> Option<&Vec<(String, Option<Holds>)>> {
        match &self.of {
            Of::Columns(columns) if !self.ok => Some(columns),
            _ => None,
        }
    }

    fn one(self) -> Rows {
        Rows { list: false, ..self }
    }

    /// It's either of these: a column can be there when one has it.
    fn or(self, other: Rows) -> Option<Rows> {
        let (Of::Columns(mut columns), Of::Columns(more)) = (self.of, other.of) else { return None };
        if self.list != other.list || self.ok != other.ok {
            return None;
        }
        for (name, holds) in more {
            match columns.iter_mut().find(|c| c.0 == name) {
                Some(known) if known.1 != holds => known.1 = None,
                Some(_) => {}
                None => columns.push((name, holds)),
            }
        }
        Some(Rows { of: Of::Columns(columns), given: self.given && other.given, ..self })
    }
}

/// What's known where a line is.
#[derive(Clone, Default)]
struct Held<'a> {
    rows: HashMap<&'a str, Rows>,
    /// The values of the function, by name, that stay what they were given.
    params: HashMap<&'a str, usize>,
    /// Not every call gets here.
    maybe: bool,
}

pub struct Tables<'a> {
    loaded: &'a [Loaded],
    database: &'a mut Database,
    texts: Vec<HashMap<&'a str, &'a str>>,
    /// What functions give back, by file and name.
    gives: HashMap<(usize, String), Rows>,
    /// Keys that are put in a dictionary somewhere after it's made.
    added: HashSet<&'a str>,
}

impl<'a> Tables<'a> {
    pub fn of(loaded: &'a [Loaded], database: &'a mut Database) -> Tables<'a> {
        let mut added = HashSet::new();
        for unit in loaded {
            keys_added(&unit.program.statements, &mut added);
        }
        let texts = loaded.iter().map(|l| named_texts(&l.program)).collect();
        let mut tables = Tables { loaded, database, texts, gives: HashMap::new(), added };
        for (at, unit) in loaded.iter().enumerate() {
            if unit.module == "cellar" {
                for (name, list) in [("query", true), ("first", false), ("only", false)] {
                    tables.gives.insert((at, name.to_string()), Rows { list, ok: false, given: false, of: Of::Sql(1) });
                }
                continue;
            }
            // One can give back what another that's further down gives.
            for _ in 0..3 {
                for stmt in &unit.program.statements {
                    let StmtKind::Function(function) = &stmt.kind else { continue };
                    let mut returned = Some(None);
                    tables.function(function, at, &Held::default(), &mut |tables, e, held| {
                        if let Seen::Returned(value) = e {
                            tables.also(value, at, held, &mut returned);
                        }
                    });
                    if let Some(Some(rows)) = returned {
                        tables.gives.insert((at, function.name.text.clone()), rows);
                    }
                }
            }
        }
        tables
    }

    /// Mistakes in the last file, the program itself.
    pub fn wrong(&mut self, out: &mut Vec<RoveError>) {
        let at = self.loaded.len() - 1;
        let main = &self.loaded[at];
        let before = out.len();
        self.block(&main.program.statements, at, &mut Held::default(), &mut |tables, seen, held| match seen {
            Seen::Expr(e) => tables.look(e, at, held, out),
            Seen::Kept(kind, maybe, value) => {
                let unit = main.checked.kind_units.get(&key(kind.span)).copied();
                let info = FieldInfo { name: String::new(), kind: Some(kind.text.clone()), has_default: false, or_nothing: maybe, unit };
                if let Some(rows) = tables.rows(value, at, held) {
                    tables.fits(&rows, &info, value.span, out);
                }
            }
            Seen::Returned(_) => {}
        });
        // One query can be used in many places: the first is enough.
        let mut said = HashSet::new();
        let found = out.split_off(before);
        out.extend(found.into_iter().filter(|note| said.insert(note.message.clone())));
    }

    fn look(&mut self, e: &'a Expr, at: usize, held: &Held<'a>, out: &mut Vec<RoveError>) {
        let main = &self.loaded[at];
        match &e.kind {
            ExprKind::Field { target, name } if name.text != "length" => self.read(target, &name.text, name.span, at, held, out),
            ExprKind::Index { target, index } => {
                if let Some(name) = text_of(index) {
                    self.read(target, name, index.span, at, held, out);
                }
            }
            ExprKind::Call { args, .. } => {
                let Some(callee) = main.checked.calls.get(&key(e.span)) else { return };
                match callee {
                    Callee::User(_) | Callee::Module { .. } => {
                        for (arg, place) in args.iter().zip(main.checked.slots(callee, args)) {
                            if let Some(rows) = self.rows(without_name(arg), at, held) {
                                self.given_to(callee, place, rows, without_name(arg).span, out);
                            }
                        }
                    }
                    Callee::From { kind, list } => {
                        let rows = if *list { self.each_of(&args[0], at, held) } else { self.rows(&args[0], at, held) };
                        let (Some(info), Some(rows)) = (main.checked.type_info(kind), rows) else { return };
                        self.dict_fits(&rows, &info.clone(), true, args[0].span, out);
                    }
                    // map(rows, shown)
                    Callee::Builtin(b) if module_of(b).is_none() && ["map", "filter"].contains(&b.name) => {
                        if let (Some(rows), Some(callee)) = (self.each_of(&args[0], at, held), self.named(&args[1], at)) {
                            self.given_to(&callee, 0, rows, args[1].span, out);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// The function in this file that a plain name is.
    fn named(&self, e: &Expr, at: usize) -> Option<Callee> {
        let ExprKind::Name(name) = &e.kind else { return None };
        self.loaded[at].program.statements.iter().find_map(|s| match &s.kind {
            StmtKind::Function(f) if f.name.text == *name => Some(Callee::User(key(f.name.span))),
            _ => None,
        })
    }

    /// `row.owner`: is there such a column?
    fn read(&mut self, target: &'a Expr, name: &str, span: Span, at: usize, held: &Held<'a>, out: &mut Vec<RoveError>) {
        let Some(rows) = self.rows(target, at, held).filter(|r| !r.list) else { return };
        let Some(columns) = rows.known() else { return };
        if self.has(columns, name) {
            return;
        }
        let found = note(format!("the query this row comes from has no \"{name}\"."), span);
        out.push(match did_you_mean(name, columns.iter().map(|c| c.0.as_str())) {
            Some(guess) => found.with_pointer(format!("did you mean \"{guess}\"?")),
            None => found.with_fix(format!("add it to the SELECT, which gives: {}", names(columns))),
        });
    }

    fn has(&self, columns: &[(String, Option<Holds>)], name: &str) -> bool {
        self.added.contains(name) || columns.iter().any(|c| c.0 == name)
    }

    /// Rows given to a function: does it read something they don't have?
    fn given_to(&mut self, callee: &Callee, place: usize, rows: Rows, span: Span, out: &mut Vec<RoveError>) {
        let at = self.loaded.len() - 1;
        let function = self.loaded[at].checked.function(callee);
        if function.kinds.get(place).is_some_and(|takes| self.fits(&rows, takes, span, out)) {
            return;
        }
        let these = if rows.list { "these rows" } else { "this row" };
        let Some(columns) = rows.known().cloned() else { return };
        if let Some(lacks) = self.lacks(callee, at, place, rows, 0) {
            out.push(
                note(format!("{} reads \"{lacks}\" from {these}, but the query doesn't give it.", function.name), span)
                    .with_fix(format!("add it to the SELECT, which gives: {}", names(&columns))),
            );
        }
    }

    /// A key that a function reads from the rows it's given, whatever else
    /// happens, and that they don't have.
    fn lacks(&mut self, callee: &Callee, from: usize, place: usize, rows: Rows, deep: usize) -> Option<String> {
        const DEEPEST: usize = 4;
        let loaded = self.loaded;
        let (at, name) = match callee {
            Callee::Module { unit, name } => (*unit, name.as_str()),
            Callee::User(place) => (from, loaded[from].checked.functions.get(place)?.name.as_str()),
            _ => return None,
        };
        let function = loaded[at].program.statements.iter().find_map(|s| match &s.kind {
            StmtKind::Function(f) if f.name.text == name => Some(f),
            _ => None,
        })?;
        let param = function.params.get(place).filter(|p| p.kind.is_none())?;
        let mut changed = HashSet::new();
        names_changed(&function.body, &mut changed);
        if deep == DEEPEST || changed.contains(param.name.text.as_str()) {
            return None;
        }
        let mut held = Held::default();
        hold(&mut held, &param.name.text, Some(Rows { given: true, ..rows }));
        let mut found = None;
        self.block(&function.body, at, &mut held, &mut |tables, seen, held| {
            let Seen::Expr(e) = seen else { return };
            if found.is_some() || held.maybe {
                return;
            }
            match &e.kind {
                ExprKind::Field { target, .. } | ExprKind::Index { target, .. } => {
                    let Some(name) = crate::project::key_read(e).filter(|name| *name != "length") else { return };
                    let Some(rows) = tables.rows(target, at, held).filter(|r| r.given && !r.list) else { return };
                    if rows.known().is_some_and(|columns| !tables.has(columns, name)) {
                        found = Some(name.to_string());
                    }
                }
                ExprKind::Call { args, .. } => {
                    let checked = &loaded[at].checked;
                    let Some(callee) = checked.calls.get(&key(e.span)) else { return };
                    match callee {
                        Callee::User(_) | Callee::Module { .. } => {
                            for (arg, place) in args.iter().zip(checked.slots(callee, args)) {
                                if let Some(rows) = tables.rows(without_name(arg), at, held).filter(|r| r.given) {
                                    found = found.take().or_else(|| tables.lacks(callee, at, place, rows, deep + 1));
                                }
                            }
                        }
                        Callee::Builtin(b) if module_of(b).is_none() && ["map", "filter"].contains(&b.name) => {
                            let rows = tables.each_of(&args[0], at, held).filter(|r| r.given);
                            if let (Some(rows), Some(callee)) = (rows, tables.named(&args[1], at)) {
                                found = tables.lacks(&callee, at, 0, rows, deep + 1);
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        });
        found
    }

    /// Rows go where something says what it holds. True when a `dict` said so.
    fn fits(&self, rows: &Rows, wants: &FieldInfo, span: Span, out: &mut Vec<RoveError>) -> bool {
        let Some(kind) = wants.kind.as_deref() else { return false };
        let kind = if rows.list { list_of(kind) } else { Some(kind) };
        let Some(info) = kind.and_then(|kind| self.dict_called(kind, wants.unit)) else { return false };
        self.dict_fits(rows, &info, false, span, out);
        true
    }

    fn dict_fits(&self, rows: &Rows, want: &TypeInfo, may_lack: bool, span: Span, out: &mut Vec<RoveError>) {
        let Some(columns) = rows.known().filter(|_| !(may_lack && rows.list)) else { return };
        let these = if rows.list { "these rows" } else { "this row" };
        let a = rove_checker::described(&want.name);
        for field in want.fields.iter().filter(|f| !self.added.contains(f.name.as_str())) {
            let Some((name, holds)) = columns.iter().find(|c| c.0 == field.name) else {
                if may_lack && (field.or_nothing || field.has_default) {
                    continue;
                }
                out.push(
                    note(format!("{a} needs \"{}\", but the query {these} came from doesn't give it.", field.name), span)
                        .with_fix(format!("add it to the SELECT, which gives: {}", names(columns))),
                );
                return;
            };
            let (Some(holds), Some(needs)) = (holds, field.kind.as_deref().and_then(Holds::of_kind)) else { continue };
            if *holds != needs {
                out.push(note(
                    format!("{a} needs {} for {name}, but in {these} it's {}.", needs.described(), holds.described()),
                    span,
                ));
                return;
            }
        }
    }

    fn dict_called(&self, kind: &str, unit: Option<usize>) -> Option<TypeInfo> {
        let main = self.loaded.last()?;
        let name = kind.rsplit('.').next()?;
        let checked: &Checked = &main.checked;
        let info = match unit {
            Some(unit) => checked.dicts.get(&(unit, name.to_string())),
            None => checked.types.values().find(|t| t.name == name),
        };
        info.filter(|info| info.dict).cloned()
    }

    // ---- Following rows ----

    /// The rows that `e` gives, if it surely gives some, or nothing.
    fn rows(&mut self, e: &Expr, at: usize, held: &Held<'a>) -> Option<Rows> {
        match &e.kind {
            ExprKind::Name(name) => held.rows.get(name.as_str()).cloned(),
            ExprKind::Tagged { expr, .. } => self.rows(expr, at, held),
            ExprKind::Try(inner) => {
                let rows = self.rows(inner, at, held)?;
                Some(Rows { ok: false, ..rows })
            }
            ExprKind::Index { target, index } if text_of(index).is_none() => {
                self.rows(target, at, held).filter(|r| r.list && !r.ok).map(Rows::one)
            }
            ExprKind::IfValue { yes, no, .. } => {
                let mut either = Some(None);
                self.also(yes, at, held, &mut either);
                self.also(no, at, held, &mut either);
                either?
            }
            ExprKind::Binary { op: BinaryOp::OrElse, left, right } => {
                let mut either = Some(None);
                self.also(left, at, held, &mut either);
                self.also(right, at, held, &mut either);
                either?
            }
            // `row + {"mine": true}`, or two lists.
            ExprKind::Binary { op: BinaryOp::Add, left, right } => {
                let left = self.rows(left, at, held)?;
                if let ExprKind::Dict(pairs) = &right.kind {
                    if left.list || left.ok || !pairs.iter().all(|(k, _)| text_of(k).is_some()) {
                        return None;
                    }
                    let mut keys = Vec::new();
                    written_keys(right, &mut keys);
                    let Of::Columns(mut columns) = left.of else { return None };
                    columns.retain(|c| !keys.contains(&c.0));
                    columns.extend(keys.into_iter().map(|k| (k, None)));
                    return Some(Rows { of: Of::Columns(columns), ..left });
                }
                self.rows(right, at, held)?.or(left)
            }
            ExprKind::Call { args, .. } => {
                let checked = &self.loaded[at].checked;
                let callee = checked.calls.get(&key(e.span))?;
                let known = match callee {
                    Callee::Module { unit, name } => self.gives.get(&(*unit, name.clone())),
                    Callee::User(place) => self.gives.get(&(at, checked.functions.get(place)?.name.clone())),
                    Callee::Builtin(b) if module_of(b).is_none() => {
                        let first = without_name(args.first()?);
                        return match b.name {
                            "ok" => self.rows(first, at, held).filter(|r| !r.ok).map(|r| Rows { ok: true, ..r }),
                            "filter" => self.rows(first, at, held),
                            _ if matches!(b.returns, Returns::SameList | Returns::SameKind) => self.rows(first, at, held),
                            _ => None,
                        };
                    }
                    _ => None,
                }?;
                let rows = known.clone();
                let Of::Sql(place) = rows.of else { return Some(rows) };
                let slots = checked.slots(callee, args);
                let sql = without_name(&args[slots.iter().position(|s| *s == place)?]);
                let of = match (&sql.kind, written_out(sql, &self.texts[at], true)) {
                    (_, Some(sql)) => Of::Columns(self.database.gives(&sql)?),
                    (ExprKind::Name(name), None) => Of::Sql(*held.params.get(name.as_str())?),
                    _ => return None,
                };
                Some(Rows { of, ..rows })
            }
            _ => None,
        }
    }

    /// `value` is one more thing that something can be. `so_far` is
    /// Some(None) before any rows, and None once it can be something else.
    fn also(&mut self, value: &Expr, at: usize, held: &Held<'a>, so_far: &mut Option<Option<Rows>>) {
        let empty = match &value.kind {
            ExprKind::Nothing => true,
            ExprKind::List(items) => items.is_empty(),
            ExprKind::Call { func, .. } => matches!(&func.kind, ExprKind::Name(name) if name == "stop" || name == "err"),
            _ => false,
        };
        if empty || so_far.is_none() {
            return;
        }
        *so_far = match (self.rows(value, at, held), so_far.take().flatten()) {
            (Some(rows), None) => Some(Some(rows)),
            (Some(rows), Some(before)) => rows.or(before).map(Some),
            (None, _) => None,
        };
    }

    fn function(&mut self, function: &'a Function, at: usize, around: &Held<'a>, see: &mut See<'a, '_>) {
        let mut held = around.clone();
        held.params.clear();
        for (i, param) in function.params.iter().enumerate() {
            held.rows.remove(param.name.text.as_str());
            held.params.insert(&param.name.text, i);
        }
        let mut changed = HashSet::new();
        names_changed(&function.body, &mut changed);
        held.params.retain(|name, _| !changed.contains(name));
        self.block(&function.body, at, &mut held, see);
    }

    fn block(&mut self, statements: &'a [Stmt], at: usize, held: &mut Held<'a>, see: &mut See<'a, '_>) {
        let mut changed = HashSet::new();
        names_changed(statements, &mut changed);
        for stmt in statements {
            match &stmt.kind {
                StmtKind::Let { value, kind: Some(kind), maybe, .. } => see(self, Seen::Kept(kind, *maybe, value), held),
                StmtKind::Return { value: Some(value) } => see(self, Seen::Returned(value), held),
                _ => {}
            }
            for expr in rove_checker::expressions(stmt) {
                self.expr(expr, None, at, held, see);
            }
            match &stmt.kind {
                StmtKind::Let { name, value, .. } => {
                    let rows = self.rows(value, at, held).filter(|_| !changed.contains(name.text.as_str()));
                    hold(held, &name.text, rows);
                }
                // It may never be called.
                StmtKind::Function(function) => {
                    let inner = Held { maybe: true, ..held.clone() };
                    self.function(function, at, &inner, see);
                }
                StmtKind::For { name, items, body } => {
                    let row = self.rows(items, at, held).filter(|r| r.list && !r.ok).map(Rows::one);
                    let mut inner = held.clone();
                    hold(&mut inner, &name.text, row);
                    self.block(body, at, &mut inner, see);
                }
                StmtKind::Match { subject, arms } => {
                    let rows = self.rows(subject, at, held);
                    for arm in arms {
                        let mut inner = Held { maybe: true, ..held.clone() };
                        for name in arm.pattern.names() {
                            hold(&mut inner, &name.text, None);
                        }
                        match (&arm.pattern.kind, &rows) {
                            (PatternKind::Bind(name), Some(rows)) => hold(&mut inner, &name.text, Some(rows.clone())),
                            (PatternKind::Record { module: None, type_name, fields }, Some(rows)) if rows.ok && type_name.text == "ok" => {
                                if let [(_, Pattern { kind: PatternKind::Bind(name), .. })] = &fields[..] {
                                    hold(&mut inner, &name.text, Some(Rows { ok: false, ..rows.clone() }));
                                }
                            }
                            _ => {}
                        }
                        self.block(&arm.body, at, &mut inner, see);
                    }
                }
                _ => {
                    for block in blocks(stmt) {
                        let maybe = held.maybe || !matches!(stmt.kind, StmtKind::Section { .. });
                        self.block(block, at, &mut Held { maybe, ..held.clone() }, see);
                    }
                }
            }
            held.maybe |= may_end(std::slice::from_ref(stmt));
        }
    }

    /// `row`: what a function with no name in here is given, if that's rows.
    fn expr(&mut self, e: &'a Expr, row: Option<Rows>, at: usize, held: &Held<'a>, see: &mut See<'a, '_>) {
        see(self, Seen::Expr(e), held);
        match &e.kind {
            ExprKind::Lambda { params, body } => {
                // What's done with each row is done, if there are any.
                let mut inner = Held { maybe: held.maybe || row.is_none(), ..held.clone() };
                for (i, param) in params.iter().enumerate() {
                    hold(&mut inner, &param.name.text, row.clone().filter(|_| i == 0));
                }
                self.expr(body, None, at, &inner, see);
            }
            ExprKind::Call { func, args } => {
                match &func.kind {
                    // The name of an action isn't a key.
                    ExprKind::Field { target, .. } => self.expr(target, None, at, held, see),
                    _ => self.expr(func, None, at, held, see),
                }
                let each = matches!(&func.kind, ExprKind::Name(name) if name == "map" || name == "filter");
                for (i, arg) in args.iter().enumerate() {
                    let row = if each && i == 1 { self.each_of(&args[0], at, held) } else { None };
                    self.expr(arg, row, at, held, see);
                }
            }
            // sort(rows) <by: fn(row) = row.changed>
            ExprKind::Tagged { expr, settings } => {
                self.expr(expr, None, at, held, see);
                let row = match &expr.kind {
                    ExprKind::Call { func, args } if matches!(&func.kind, ExprKind::Name(name) if name == "sort") => {
                        args.first().and_then(|rows| self.each_of(rows, at, held))
                    }
                    _ => None,
                };
                for setting in settings {
                    self.expr(&setting.value, row.clone(), at, held, see);
                }
            }
            ExprKind::IfValue { condition: first, .. }
            | ExprKind::Binary { op: BinaryOp::And | BinaryOp::Or | BinaryOp::OrElse, left: first, .. } => {
                self.expr(first, None, at, held, see);
                let inner = Held { maybe: true, ..held.clone() };
                for part in parts(e).into_iter().skip(1) {
                    self.expr(part, None, at, &inner, see);
                }
            }
            _ => {
                for part in parts(e) {
                    self.expr(part, None, at, held, see);
                }
            }
        }
    }

    fn each_of(&mut self, list: &Expr, at: usize, held: &Held<'a>) -> Option<Rows> {
        self.rows(list, at, held).filter(|r| r.list && !r.ok).map(Rows::one)
    }
}

enum Seen<'a> {
    Expr(&'a Expr),
    /// `let chat: Chat = value`
    Kept(&'a Name, bool, &'a Expr),
    Returned(&'a Expr),
}

type See<'a, 's> = dyn FnMut(&mut Tables<'a>, Seen<'a>, &Held<'a>) + 's;

fn hold<'a>(held: &mut Held<'a>, name: &'a str, rows: Option<Rows>) {
    held.params.remove(name);
    match rows {
        Some(rows) => held.rows.insert(name, rows),
        None => held.rows.remove(name),
    };
}

fn names(columns: &[(String, Option<Holds>)]) -> String {
    columns.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join(", ")
}

/// Names given another value, or a list that gets something else added.
fn names_changed<'a>(statements: &'a [Stmt], out: &mut HashSet<&'a str>) {
    for stmt in statements {
        if let StmtKind::Assign { target: Expr { kind: ExprKind::Name(name), .. }, .. } = &stmt.kind {
            out.insert(name);
        }
        if let StmtKind::Assign { target: Expr { kind: ExprKind::Index { target, index }, .. }, .. } = &stmt.kind {
            if let (ExprKind::Name(name), None) = (&target.kind, text_of(index)) {
                out.insert(name);
            }
        }
        for expr in rove_checker::expressions(stmt) {
            crate::project::inside(expr, &mut |e| {
                let ExprKind::Call { func, .. } = &e.kind else { return };
                let ExprKind::Field { target, name: action } = &func.kind else { return };
                if let (ExprKind::Name(name), "add" | "insert") = (&target.kind, action.text.as_str()) {
                    out.insert(name);
                }
            });
        }
        for block in blocks(stmt) {
            names_changed(block, out);
        }
    }
}

/// The keys in `row["words"] = ...` and `row.words = ...`.
fn keys_added<'a>(statements: &'a [Stmt], out: &mut HashSet<&'a str>) {
    for stmt in statements {
        if let StmtKind::Assign { target, .. } = &stmt.kind {
            out.extend(crate::project::key_read(target));
        }
        for block in blocks(stmt) {
            keys_added(block, out);
        }
    }
}
