//! The translator's second target: a checked Rove program as JavaScript.
//!
//! The JavaScript is the runtime in `library/runtime/rove.js` followed by
//! the program, the same way the C file is rove.c followed by the program.
//! The shape follows the C translator in `lib.rs` closely, so the two stay
//! easy to compare; JavaScript makes some of it simpler:
//!
//! - Inner functions are JavaScript functions written where they are, so
//!   they see the variables around them without cells.
//! - JavaScript works out a call's values left to right, as Rove does.
//! - `value?` inside a function throws the value to the top of the
//!   function, which hands it back (RvPassUp).
//!
//! What JavaScript can't do, like calling C, is reported as a mistake with
//! the line it's on, before anything runs.

use std::collections::HashMap;

use rove_checker::{key, Callee, Checked, Key, Kind, SettingInfo, TypeInfo};
use rove_library::catalog::TO_THE_END;
use rove_library::{SettingKind, SettingSpec, FORMAT_SETTINGS};
use rove_reader::ast::*;
use rove_reader::Span;
use rove_settings::{Chosen, Value};

use crate::c::{ident, Code};
use crate::captures::{self, settings_decl, Captures, DeclId};
use crate::likely::{self, Place};
use crate::numbers::{self, Holds};
use crate::expressions::numbers_only;
use crate::{called, changes_in_place, lock_for, unlock_for, stand_ins, Tests, Unit};

/// Something in the program that can't be built as JavaScript.
#[derive(Debug, Clone)]
pub struct Problem {
    /// Which unit (file) it's in, as a position in the list given.
    pub file: usize,
    pub span: Span,
    pub message: String,
    pub fix: String,
}

/// Translate a program and its libraries into one JavaScript file. Under
/// node it runs straight away; in a page, rove-web.js starts it.
pub fn translate_all_js(units: &[Unit]) -> Result<String, Problem> {
    Ok(translate_all_js_mapped(units, "", Tests::Keep, false)?.0)
}

/// The same, with a source map (version 3) that leads each line of the
/// program back to the .rv line it came from, so a browser's developer
/// tools show Rove lines in an error's stack and can stop on them.
/// `file` is the JavaScript file's name, written into the map. With `small`
/// the JavaScript has no comments or indentation, to load quicker.
pub fn translate_all_js_mapped(units: &[Unit], file: &str, tests: Tests, small: bool) -> Result<(String, String), Problem> {
    let mut tags: Vec<String> = Vec::new();
    for u in units {
        let tag = if u.module.is_empty() {
            String::new()
        } else {
            let base = ident(&u.module);
            let mut tag = format!("{base}__");
            let mut n = 2;
            while tags.contains(&tag) {
                tag = format!("{base}{n}__");
                n += 1;
            }
            tag
        };
        tags.push(tag);
    }
    let stand_ins = match units.last() {
        Some(program) if tests == Tests::Keep => program.checked.stand_ins.clone(),
        _ => Vec::new(),
    };
    let mut parts = Vec::new();
    for (file_id, unit) in units.iter().enumerate() {
        let captures = captures::find(unit.program, unit.resolved);
        let builtin_uses = unit
            .program
            .statements
            .iter()
            .filter_map(|s| match &s.kind {
                StmtKind::Use { module } if !unit.uses.contains_key(&module.text) => Some(module.text.clone()),
                _ => None,
            })
            .collect();
        // What a library's functions are handed depends on other files.
        let holds = if file_id + 1 == units.len() {
            numbers::find(unit.program, unit.resolved).1
        } else {
            HashMap::new()
        };
        let mut gen = Gen {
            unit,
            captures: &captures,
            tag: tags[file_id].clone(),
            tags: tags.clone(),
            file_id,
            tests,
            stand_ins: stand_ins.clone(),
            is_library: file_id + 1 < units.len(),
            builtin_uses,
            wheres: Vec::new(),
            where_index: HashMap::new(),
            declarations: Vec::new(),
            functions: Vec::new(),
            types: Vec::new(),
            type_kinds: Vec::new(),
            keeps: HashMap::new(),
            in_place: false,
            scopes: Vec::new(),
            bindings: HashMap::new(),
            contexts: vec![Context { section: None, passes_up: false, tasks: false, promises: None }],
            counter: 0,
            problem: None,
            likely: likely::find(units, &tags, file_id),
            holds,
            ready: HashMap::new(),
        };
        gen.own_js();
        let top = gen.top_block(&unit.program.statements);
        if let Some(problem) = gen.problem {
            return Err(problem);
        }
        parts.push(gen.finish(top));
    }
    let mut marked = assemble(units, &tags, parts);
    if small {
        marked = crate::js_small::smaller(&marked);
    }
    let sources: Vec<(&str, &str)> = units.iter().map(|u| (u.filename.as_str(), u.source)).collect();
    Ok(source_map(&marked, &sources, file))
}

/// One file's JavaScript, before it is put together with the others.
struct Part {
    tag: String,
    file_id: usize,
    wheres: Vec<(usize, usize, usize)>,
    /// Everything at the top but the `W_` list and the top-level functions.
    declarations: String,
    functions: Vec<TopFunction>,
    /// The file's own top-level code, which goes after the functions are
    /// made in its start function.
    top: String,
}

/// A top-level function: `let g_X;` at the top, `g_X = rv_closure(...)` in
/// the file's start, and `function fn_X(...) { ... }` at the top.
struct TopFunction {
    code: String,
    value: String,
    make: String,
    body: String,
}

#[derive(Clone, Copy)]
enum Module {
    Builtin(&'static rove_library::BuiltinModule),
    Rove(usize),
}

#[derive(Debug, Clone)]
enum Storage {
    /// A variable of the whole program (a top-level `let`/`var`).
    Global(String),
    /// A variable of a function or block.
    Local(String),
    /// A top-level function: the JavaScript function, and the global holding it.
    TopFn { code: String, value: String },
    /// A function's `settings`: the array holding them.
    Settings { owner: Key, array: String },
}

#[derive(Debug, Clone)]
struct Binding {
    depth: usize,
    storage: Storage,
}

/// The function being written.
struct Context {
    /// For a named section: the name of its timing record.
    section: Option<String>,
    /// A `value?` inside it may hand a value straight back.
    passes_up: bool,
    /// It starts tasks, so it waits for them before it ends.
    tasks: bool,
    /// Its name and parameters, when it makes promises.
    promises: Option<(String, Vec<String>)>,
}

/// The JavaScript that ends a function.
fn leave(context: &Context) -> String {
    let wait = if context.tasks { "rv_tasks_end(_tasks); " } else { "" };
    match &context.section {
        Some(record) => format!("{wait}rv_section_leave({record}); rv_leave();"),
        None => format!("{wait}rv_leave();"),
    }
}

pub(crate) struct Gen<'a> {
    unit: &'a Unit<'a>,
    pub(crate) captures: &'a Captures,
    tag: String,
    tags: Vec<String>,
    file_id: usize,
    is_library: bool,
    tests: Tests,
    /// What the program's tests stand in for (see stand_ins.rs).
    stand_ins: Vec<Callee>,
    builtin_uses: Vec<String>,
    /// Places in the file reports can point at: (line, col, len).
    wheres: Vec<(usize, usize, usize)>,
    where_index: HashMap<(usize, usize, usize), usize>,
    /// Lines for the top of the program: globals, sections, built-in values.
    declarations: Vec<String>,
    /// The file's top-level functions, kept apart so the ones nothing
    /// calls can be left out (see `assemble`).
    functions: Vec<TopFunction>,
    types: Vec<String>,
    type_kinds: Vec<String>,
    /// The kinds of the names that say what they hold, as code.
    pub(crate) keeps: HashMap<DeclId, String>,
    /// The next call is a line of its own that changes its list.
    in_place: bool,
    pub(crate) scopes: Vec<HashMap<String, DeclId>>,
    bindings: HashMap<DeclId, Binding>,
    contexts: Vec<Context>,
    counter: usize,
    problem: Option<Problem>,
    /// Where each field most likely is (see likely.rs).
    pub(crate) likely: HashMap<String, Place>,
    /// What each name holds, when that's certain. Nothing for a library.
    pub(crate) holds: HashMap<DeclId, Holds>,
    /// Locals that js_straight.rs has made, for their `let` lines.
    pub(crate) ready: HashMap<DeclId, String>,
}

impl<'a> Gen<'a> {
    /// The program's own tests, when they're wanted. Never a library's.
    fn writes_tests(&self) -> bool {
        self.tests == Tests::Keep && !self.is_library
    }

    pub(crate) fn checked(&self) -> &'a Checked {
        self.unit.checked
    }

    pub(crate) fn rw(&mut self, span: Span) -> String {
        self.rw_len(span, span.len)
    }

    pub(crate) fn rw_len(&mut self, span: Span, len: usize) -> String {
        let place = (span.line, span.col, len);
        let index = match self.where_index.get(&place) {
            Some(&i) => i,
            None => {
                self.wheres.push(place);
                self.where_index.insert(place, self.wheres.len() - 1);
                self.wheres.len() - 1
            }
        };
        format!("W_{}[{index}]", self.tag)
    }

    pub(crate) fn depth(&self) -> usize {
        self.contexts.len() - 1
    }

    pub(crate) fn fresh(&mut self, stem: &str) -> String {
        self.counter += 1;
        format!("{stem}{}{}", self.tag, self.counter)
    }

    fn not_here(&mut self, span: Span, message: &str, fix: &str) {
        if self.problem.is_none() {
            self.problem =
                Some(Problem { file: self.file_id, span, message: message.to_string(), fix: fix.to_string() });
        }
    }

    /// The JavaScript that stands in for this file's C, as an object with
    /// each `c fn` in it. Its other names stay its own.
    fn own_js(&mut self) {
        if self.unit.web.is_empty() {
            return;
        }
        let names: Vec<&str> = self.unit.web.iter().map(|(name, _)| name.as_str()).collect();
        let text: Vec<&str> = self.unit.web.iter().map(|(_, text)| text.as_str()).collect();
        let text = text.join("\n");
        let mut functions = Vec::new();
        for stmt in &self.unit.program.statements {
            let StmtKind::CFunction(f) = &stmt.kind else { continue };
            let name = &f.name.text;
            if f.params.iter().any(|(_, t)| t.text == "pointer") || f.returns.as_ref().is_some_and(|t| t.text == "pointer") {
                self.not_here(
                    stmt.span,
                    &format!("{name} takes or gives a C pointer, which JavaScript doesn't have."),
                    "keep what it points to in a list on the C side (and the JavaScript side), and give Rove its number.",
                );
            }
            let made = [format!("function {name}("), format!("const {name} ="), format!("let {name} =")];
            if !made.iter().any(|m| text.contains(m.as_str())) {
                self.not_here(
                    stmt.span,
                    &format!("{} has no function called {name}.", names.join(" and ")),
                    &format!("add it there: function {name}(...) {{ ... }}"),
                );
            }
            functions.push(name.clone());
        }
        self.declarations.push(format!("const C_{} = (function () {{\n{text}\nreturn {{ {} }};\n}})();", self.tag, functions.join(", ")));
    }

    // ---- Names ----

    fn bind(&mut self, name: &str, decl: DeclId, storage: Storage) {
        let depth = self.depth();
        self.bindings.insert(decl, Binding { depth, storage });
        self.scopes.last_mut().unwrap().insert(name.to_string(), decl);
    }

    pub(crate) fn lookup(&self, name: &str) -> Option<DeclId> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name)).copied()
    }

    /// Where a name's value is, when it's a plain JavaScript variable. One
    /// that hasn't been made yet holds undefined.
    pub(crate) fn place_of_value(&self, name: &str) -> Option<String> {
        let decl = self.lookup(name)?;
        matches!(self.bindings[&decl].storage, Storage::Local(_) | Storage::Global(_)).then(|| self.place(decl))
    }

    fn place(&self, decl: DeclId) -> String {
        match &self.bindings[&decl].storage {
            Storage::Global(g) | Storage::Local(g) => g.clone(),
            Storage::TopFn { value, .. } => value.clone(),
            Storage::Settings { .. } => unreachable!("settings are read with a field, like settings.style"),
        }
    }

    /// Reading a name. Values that may not have been made yet (a global read
    /// from inside a function, or a variable from around a function) are
    /// checked, as in C.
    fn read_name(&mut self, name: &str, span: Span) -> String {
        let Some(decl) = self.lookup(name) else {
            return self.builtin_value(name);
        };
        let place = self.place(decl);
        let binding = &self.bindings[&decl];
        let may_be_unset = match &binding.storage {
            Storage::Global(_) => self.depth() > 0,
            Storage::TopFn { .. } => false,
            _ => binding.depth < self.depth(),
        };
        let read = if may_be_unset {
            let w = self.rw(span);
            format!("rv_read({place}, {}, {w})", js_string(name))
        } else {
            place
        };
        if self.captures.collected.contains(&decl) {
            // What grows in place must not grow under anyone else.
            format!("rv_shared({read})")
        } else {
            read
        }
    }

    /// The code for a value that's only looked into, like `xs` in `xs.length`
    /// and `xs[0]`: nobody else gets hold of it.
    fn looked_into(&mut self, expr: &Expr) -> String {
        let read = self.expr(expr);
        let alone = match expr.kind {
            ExprKind::Name(_) => read.strip_prefix("rv_shared(").and_then(|c| c.strip_suffix(')')),
            _ => None,
        };
        alone.map_or_else(|| read.clone(), str::to_string)
    }

    fn builtin_value(&mut self, name: &str) -> String {
        let b = rove_library::builtin(name)
            .unwrap_or_else(|| panic!("translator bug: \"{name}\" isn't a name or a built-in"));
        let var = format!("B_{}{}", self.tag, b.name);
        let code = match stand_ins::of_builtin(&self.stand_ins, b) {
            Some(_) => format!("(a) => {}", self.may_pretend(b, "...a", "RV_NOWHERE", format!("rvb_{}(a)", b.name))),
            None => format!("rvb_{}", b.name),
        };
        let line = format!(
            "const {var} = rv_builtin({code}, {}, {}, {}, {});",
            js_string(b.name),
            js_string(&b.param_names()),
            b.max_args().map_or(-1, |m| m as i64),
            b.required_args()
        );
        if !self.declarations.contains(&line) {
            self.declarations.push(line);
        }
        var
    }

    /// Note where the lines that follow came from, for the source map.
    /// The note is taken out again before the JavaScript is given back.
    fn mark(&self, span: Span, out: &mut Code) {
        out.line(format!("{MARK_START}{},{},{}{MARK_END}", self.file_id, span.line, span.col));
    }

    // ---- Blocks ----

    fn top_block(&mut self, statements: &[Stmt]) -> String {
        let mut out = Code { indent: 1, ..Code::default() };
        self.scopes.push(HashMap::new());
        for stmt in statements {
            if let StmtKind::Type(decl) = &stmt.kind {
                self.type_forward(decl);
            }
        }
        let mut functions = Vec::new();
        for stmt in statements {
            if let StmtKind::Function(function) = &stmt.kind {
                let id = ident(&function.name.text);
                let tag = &self.tag;
                let storage = Storage::TopFn { code: format!("fn_{tag}{id}"), value: format!("g_{tag}{id}") };
                self.bind(&function.name.text, key(function.name.span), storage);
                functions.push(function);
            }
        }
        let mut made = Vec::new();
        for function in &functions {
            let id = ident(&function.name.text);
            let tag = self.tag.clone();
            let code = format!("fn_{tag}{id}");
            let make = self.make_function_value(function, &code);
            made.push(TopFunction { code, value: format!("g_{tag}{id}"), make, body: String::new() });
        }
        for stmt in statements {
            self.statement(stmt, &mut out);
        }
        for stmt in statements {
            if let StmtKind::Type(decl) = &stmt.kind {
                self.type_decl(decl);
            }
        }
        // Top-level functions go at the top of the program, so every file
        // can call them.
        for (function, mut top_fn) in functions.into_iter().zip(made) {
            let mut body = Code { indent: 0, ..Code::default() };
            self.function(function, top_fn.code.clone(), &mut body);
            top_fn.body = body.text;
            self.functions.push(top_fn);
        }
        self.scopes.pop();
        out.text
    }

    fn type_forward(&mut self, decl: &TypeDecl) {
        let id = format!("{}{}", self.tag, ident(&decl.name.text));
        let names: Vec<String> = decl.fields.iter().map(|f| js_string(&f.name.text)).collect();
        let described = rove_checker::described(&decl.name.text);
        self.types.push(format!(
            "const T_{id} = new RvType({}, {}, [{}], null{});",
            js_string(&decl.name.text),
            js_string(&described),
            names.join(", "),
            if decl.dict { ", true" } else { "" }
        ));
        let kinds: Vec<String> = decl
            .fields
            .iter()
            .map(|f| self.kind_in(f.kind.as_ref(), f.or_nothing(), true))
            .collect();
        self.type_kinds.push(format!("T_{id}.kinds = [{}];", kinds.join(", ")));
        if !decl.dict {
            // For `Order.from(value)`.
            self.type_kinds.push(format!("T_{id}.make = make_{id};"));
            if let Some(defaults) = decl.defaults() {
                self.type_kinds.push(format!("T_{id}.defaults = {};", js_string(&defaults)));
            }
        }
        if !decl.operators.is_empty() {
            let codes: Vec<String> = decl
                .operators
                .iter()
                .map(|o| {
                    let code = format!("fn_{}{}", self.tag, ident(&o.function.text));
                    format!("{}: (a, s) => {code}(a, s)", js_string(o.op.symbol()))
                })
                .collect();
            self.type_kinds.push(format!("T_{id}.operators = {{{}}};", codes.join(", ")));
        }
    }

    /// The kind of value a field or a parameter says it holds; in a list,
    /// when it can be nothing too.
    fn kind(&self, kind: Option<&Name>, or_nothing: bool) -> String {
        self.kind_in(kind, or_nothing, false)
    }

    /// `in_type`: for a field of a `type` or a key of a `dict`, which say
    /// what is in a list too. Only `Message.from(value)` looks at that.
    fn kind_in(&self, kind: Option<&Name>, or_nothing: bool, in_type: bool) -> String {
        let code = match kind.map(|k| (k.text.as_str(), k.span)) {
            Some((k @ ("number" | "text" | "bool" | "list" | "dict" | "function"), _)) => js_string(k),
            Some(("any", _)) | None => "\"any\"".to_string(),
            Some((k, span)) if list_of(k).is_some() => {
                if !in_type {
                    return self.kind(Some(&Name { text: "list".into(), span }), or_nothing);
                }
                // Its kinds are filled in once every type is there.
                let of = Name { text: list_of(k).unwrap_or_default().to_string(), span };
                format!("new RvListOf({})", self.kind(Some(&of), false))
            }
            Some((k, _)) if kind_words(k).is_some() => {
                let words: Vec<String> = kind_words(k).unwrap_or_default().into_iter().map(js_string).collect();
                format!("rv_words({})", js_string(&words.join(", ")))
            }
            Some((other, span)) => match other.split_once('.') {
                Some((_, name)) => format!("T_{}{}", self.tags[self.checked().kind_units[&key(span)]], ident(name)),
                None => format!("T_{}{}", self.tag, ident(other)),
            },
        };
        if or_nothing { format!("[{code}]") } else { code }
    }

    /// The function that fills in defaults for fields that weren't given.
    fn type_decl(&mut self, decl: &TypeDecl) {
        if decl.dict {
            return;
        }
        let id = format!("{}{}", self.tag, ident(&decl.name.text));
        let mut body = Code { indent: 1, ..Code::default() };
        body.line("const f = [];");
        self.scopes.push(HashMap::new());
        for (i, field) in decl.fields.iter().enumerate() {
            let default = match &field.default {
                Some(default) => self.expr(default),
                None => "null".into(),
            };
            body.line(format!("f[{i}] = argv[{i}] === undefined ? {default} : argv[{i}];"));
            self.bind(&field.name.text, key(field.name.span), Storage::Local(format!("f[{i}]")));
        }
        self.scopes.pop();
        body.line(format!("return rv_record_new(T_{id}, f, w);"));
        self.declarations.push(format!("// type {}\nfunction make_{id}(argv, w) {{\n{}}}", decl.name.text, body.text));
    }

    fn block(&mut self, statements: &[Stmt], out: &mut Code, setup: impl FnOnce(&mut Self, &mut Code)) {
        self.scopes.push(HashMap::new());
        setup(self, out);
        self.block_in_scope(statements, out);
        self.scopes.pop();
    }

    fn block_in_scope(&mut self, statements: &[Stmt], out: &mut Code) {
        // Variables a function written in this block uses are made first, so
        // the function can be called before their line runs (and then says so).
        let mut early: HashMap<DeclId, String> = HashMap::new();
        for stmt in statements {
            if let StmtKind::Let { name, .. } = &stmt.kind {
                let decl = key(name.span);
                if self.captures.captured.contains(&decl) {
                    let local = self.fresh(&format!("v_{}_", ident(&name.text)));
                    out.line(format!("let {local};"));
                    early.insert(decl, local);
                }
            }
        }
        // Functions can be called above where they're written.
        let mut functions = Vec::new();
        for stmt in statements {
            if let StmtKind::Function(function) = &stmt.kind {
                let decl = key(function.name.span);
                let id = ident(&function.name.text);
                let local = self.fresh(&format!("v_{id}_"));
                out.line(format!("let {local};"));
                self.bind(&function.name.text, decl, Storage::Local(local));
                let code = self.fresh(&format!("fn_{id}_"));
                functions.push((function, code));
            }
        }
        for (function, code) in &functions {
            let make = self.make_function_value(function, code);
            let place = self.place(key(function.name.span));
            out.line(format!("{place} = {make};"));
        }
        let mut rest = statements;
        while !rest.is_empty() {
            let (count, written) = self.straight_lines(rest, out, &early);
            let (now, later) = rest.split_at(count.max(1));
            if !written {
                now.iter().for_each(|stmt| self.statement_with(stmt, out, &early));
            }
            rest = later;
        }
        for (function, code) in functions {
            self.function(function, code, out);
        }
    }

    fn statement(&mut self, stmt: &Stmt, out: &mut Code) {
        self.statement_with(stmt, out, &HashMap::new());
    }

    pub(crate) fn statement_with(&mut self, stmt: &Stmt, out: &mut Code, early: &HashMap<DeclId, String>) {
        self.mark(stmt.span, out);
        match &stmt.kind {
            StmtKind::Let { name, value, can_change, kind, maybe } => {
                let literal = matches!(value.kind, ExprKind::List(_) | ExprKind::Dict(_));
                let mut code = if literal { self.container(value, !*can_change) } else { self.expr(value) };
                if *can_change {
                    code = called(unlock_for(value, self.checked()), code);
                } else if literal {
                    code = format!("rv_lock({code})");
                } else {
                    let lock = lock_for(value, self.checked().operators);
                    code = format!("{lock}({code})");
                }
                let decl = key(name.span);
                if let Some(kind) = kind.as_ref().filter(|kind| kind.text != "any") {
                    let kind = format!("{}, {}", self.kind(Some(kind), *maybe), js_string(&name.text));
                    code = format!("rv_keeps_kind({code}, {kind}, {})", self.rw(name.span));
                    self.keeps.insert(decl, kind);
                }
                if self.scopes.len() == 1 && self.depth() == 0 {
                    let global = format!("g_{}{}", self.tag, ident(&name.text));
                    let line = format!("let {global};");
                    if !self.declarations.contains(&line) {
                        self.declarations.push(line);
                    }
                    out.line(format!("{global} = {code};"));
                    self.bind(&name.text, decl, Storage::Global(global));
                } else if let Some(local) = early.get(&decl) {
                    out.line(format!("{local} = {code};"));
                    self.bind(&name.text, decl, Storage::Local(local.clone()));
                } else if let Some(local) = self.ready.remove(&decl) {
                    out.line(format!("{local} = {code};"));
                    self.bind(&name.text, decl, Storage::Local(local));
                } else {
                    let local = self.fresh(&format!("v_{}_", ident(&name.text)));
                    out.line(format!("let {local} = {code};"));
                    self.bind(&name.text, decl, Storage::Local(local));
                }
            }
            StmtKind::Assign { target, op, value } => self.assign(target, *op, value, out),
            StmtKind::If { condition, body, else_body } => {
                let condition = self.yes_or_no(condition);
                out.open(format!("if ({condition}) {{"));
                self.block(body, out, |_, _| {});
                match else_body {
                    Some(else_body) => {
                        out.indent -= 1;
                        out.open("} else {");
                        self.block(else_body, out, |_, _| {});
                        out.close("}");
                    }
                    None => out.close("}"),
                }
            }
            StmtKind::While { condition, body } => {
                out.open("for (;;) {");
                let condition = self.yes_or_no(condition);
                out.line(format!("if (!({condition})) break;"));
                if self.tests == Tests::Keep && self.unit.program.has_promises() {
                    out.line("rv_still_trying();");
                }
                self.block(body, out, |_, _| {});
                out.close("}");
            }
            StmtKind::For { name, items, body } => self.for_loop(name, items, body, out),
            StmtKind::Match { subject, arms } => self.match_statement(subject, arms, stmt.span, out),
            StmtKind::Section { .. } => unreachable!("sections are lowered to functions first"),
            StmtKind::Test { .. } | StmtKind::TryPromises { .. } if !self.writes_tests() => {}
            StmtKind::Test { name, body, .. } => {
                out.open(format!("if (rv_testing && rv_test_begin({})) {{", js_string(name)));
                out.open("try {");
                self.block(body, out, |_, _| {});
                if let Some(at) = crate::functions::first_expect(body) {
                    out.line(format!("rv_test_expected({});", self.rw_len(at, 6)));
                }
                out.line("rv_test_pass();");
                out.indent -= 1;
                out.open("} catch (e) {");
                out.line("rv_test_caught(e);");
                out.close("}");
                out.close("}");
            }
            StmtKind::Expect { condition } => self.expect(condition, stmt.span, out),
            StmtKind::Promise { needs, function, condition } => {
                self.promise(*needs, function, condition, stmt.span, out)
            }
            StmtKind::TryPromises { function, params, promises } => {
                let why = rove_checker::why_not_try(self.unit.program, &function.text);
                let value = self.read_name(&function.text, function.span);
                out.line(format!(
                    "if (rv_testing) rv_try_promises({}, {value}, {}, {}, {promises}, {}, {});",
                    js_string(&function.text),
                    params.len(),
                    js_string(&params.join(", ")),
                    why.map_or("null".into(), |why| js_string(&why)),
                    self.rw(function.span)
                ));
            }
            StmtKind::Pretend { .. } if !self.writes_tests() => {}
            StmtKind::Pretend { target, stand_in, .. } => {
                let callee = &self.checked().pretended[&key(stmt.span)];
                let slot = self.stand_ins.iter().position(|c| c == callee).expect("the checker listed it");
                let value = self.read_name(&stand_in.text, stand_in.span);
                out.line(format!("rv_start_pretending({slot}, {}, {value});", js_string(&target.text)));
            }
            StmtKind::Type(_) => {}
            StmtKind::Function(_) => {}
            StmtKind::Return { value } => {
                let value = match value {
                    Some(value) => self.expr(value),
                    None => "null".into(),
                };
                out.line(format!("{{ const _r = {value}; {} return _r; }}", self.leave()));
            }
            StmtKind::Use { .. } => {}
            // The C has a JavaScript twin, written by `own_js`.
            StmtKind::UseC { .. } if !self.unit.web.is_empty() => {}
            StmtKind::UseC { .. } => self.not_here(
                stmt.span,
                "a program built as JavaScript can't use C or C++ code.",
                "build it without --js (or --web as WebAssembly), or give the same functions in JavaScript: use c \"draw.h\" <web: \"draw.js\">.",
            ),
            StmtKind::CFunction(_) => {}
            StmtKind::Break => out.line("break;"),
            StmtKind::Continue => out.line("continue;"),
            StmtKind::Using { body, .. } => {
                if let Some(body) = body {
                    out.open("{");
                    self.block(body, out, |_, _| {});
                    out.close("}");
                }
            }
            StmtKind::Expr(expr) => {
                let unseen = self.checked().result_unseen(expr);
                let waits = crate::blocks::waits(expr);
                let maps = self.checked().maps(expr);
                let w = self.rw(expr.span);
                self.in_place = changes_in_place(expr, self.checked());
                let expr = self.expr(expr);
                if waits {
                    out.line(format!("rv_await_line({expr}, {w});"));
                } else if maps {
                    out.line(format!("rv_heard_each({expr}, {w});"));
                } else if unseen {
                    out.line(format!("rv_heard({expr}, {w});"));
                } else {
                    out.line(format!("{expr};"));
                }
            }
        }
    }

    fn assign(&mut self, target: &Expr, op: AssignOp, value: &Expr, out: &mut Code) {
        let unlock = if op == AssignOp::Set { unlock_for(value, self.checked()) } else { "" };
        let value = self.expr(value);
        let w = self.rw(target.span);
        let combine = |place: &str, value: &str| match op {
            AssignOp::Set => value.to_string(),
            AssignOp::Add => format!("rv_add({place}, {value}, {w})"),
            AssignOp::Subtract => format!("rv_sub({place}, {value}, {w})"),
            AssignOp::Multiply => format!("rv_mul({place}, {value}, {w})"),
            AssignOp::Divide => format!("rv_div({place}, {value}, {w})"),
        };
        match &target.kind {
            ExprKind::Name(name) => {
                let decl = self.lookup(name).expect("the checker makes sure assigned names exist");
                let place = self.place(decl);
                if op == AssignOp::Set {
                    let value = called(unlock, value);
                    let new = match self.keeps.get(&decl) {
                        Some(kind) => format!("rv_keeps_kind({value}, {kind}, {w})"),
                        None => value,
                    };
                    out.line(format!("{place} = {new};"));
                } else {
                    out.open("{");
                    out.line(format!("const _v = {value};"));
                    if op == AssignOp::Add && self.captures.collected.contains(&decl) {
                        out.line(format!("{place} = rv_add_to({place}, _v, {w});"));
                    } else {
                        out.line(format!("{place} = {};", combine(&place, "_v")));
                    }
                    out.close("}");
                }
                if let Some(kind) = self.keeps.get(&decl).filter(|_| op != AssignOp::Set) {
                    out.line(format!("rv_keeps_kind({place}, {kind}, {w});"));
                }
            }
            ExprKind::Index { target: items, index } => {
                out.open("{");
                out.line(format!("const _v = {value};"));
                let items = self.expr(items);
                out.line(format!("const _items = {items};"));
                let index = self.expr(index);
                out.line(format!("const _at = {index};"));
                let current = format!("rv_index(_items, _at, {w})");
                out.line(format!("rv_set_index(_items, _at, {}, {w});", combine(&current, "_v")));
                out.close("}");
            }
            ExprKind::Field { target: record, name } => {
                out.open("{");
                out.line(format!("const _v = {value};"));
                let record = self.expr(record);
                out.line(format!("const _rec = {record};"));
                let field = js_string(&name.text);
                let w = self.rw(name.span);
                let current = self.read_field("_rec", name, &w);
                let combined = match op {
                    AssignOp::Set => "_v".to_string(),
                    AssignOp::Add => format!("rv_add({current}, _v, {w})"),
                    AssignOp::Subtract => format!("rv_sub({current}, _v, {w})"),
                    AssignOp::Multiply => format!("rv_mul({current}, _v, {w})"),
                    AssignOp::Divide => format!("rv_div({current}, _v, {w})"),
                };
                out.line(match self.likely.get(&name.text).filter(|place| place.takes_numbers) {
                    Some(place) => {
                        format!("rv_set_field_at(_rec, {}, {}, {field}, {combined}, {w});", place.c_type, place.index)
                    }
                    None => format!("rv_set_field(_rec, {field}, {combined}, {w});"),
                });
                out.close("}");
            }
            _ => unreachable!("the checker only allows names, positions and fields on the left of ="),
        }
    }

    fn match_statement(&mut self, subject: &Expr, arms: &[MatchArm], span: Span, out: &mut Code) {
        let value = self.expr(subject);
        let subj = self.fresh("_m");
        let done = self.fresh("match_done");
        out.open(format!("{done}: {{"));
        out.line(format!("const {subj} = {value};"));
        for arm in arms {
            let mut binds = Vec::new();
            let test = self.pattern_test(&arm.pattern, &subj, &mut binds);
            out.open(format!("if ({test}) {{"));
            self.scopes.push(HashMap::new());
            for (name, code) in binds {
                let local = self.fresh(&format!("v_{}_", ident(&name.text)));
                out.line(format!("let {local} = {code};"));
                self.bind(&name.text, key(name.span), Storage::Local(local));
            }
            let guard = arm.guard.as_ref().map(|g| self.yes_or_no(g));
            if let Some(guard) = &guard {
                out.open(format!("if ({guard}) {{"));
            }
            self.block_in_scope(&arm.body, out);
            out.line(format!("break {done};"));
            if guard.is_some() {
                out.close("}");
            }
            self.scopes.pop();
            out.close("}");
        }
        let w = self.rw_len(span, 5);
        out.line(format!("rv_no_match({subj}, {w});"));
        out.close("}");
    }

    fn pattern_test<'p>(&mut self, pattern: &'p Pattern, at: &str, binds: &mut Vec<(&'p Name, String)>) -> String {
        match &pattern.kind {
            PatternKind::Anything => "true".into(),
            PatternKind::Bind(name) => {
                binds.push((name, at.to_string()));
                "true".into()
            }
            PatternKind::Value(value) => format!("rv_equal({at}, {})", self.expr(value)),
            PatternKind::Range(low, high) => {
                format!("rv_in_range({at}, {}, {})", self.expr(low), self.expr(high))
            }
            PatternKind::List { items, rest } => {
                let n = items.len();
                let mut tests = vec![format!("rv_is_list_of({at}, {n}, {})", rest.is_some())];
                for (i, item) in items.iter().enumerate() {
                    tests.push(self.pattern_test(item, &format!("{at}.items[{i}]"), binds));
                }
                if let Some(Some(name)) = rest {
                    binds.push((name, format!("rv_list_rest({at}, {n})")));
                }
                format!("({})", tests.join(" && "))
            }
            PatternKind::Record { type_name, fields, .. }
                if !self.checked().patterns.contains_key(&key(pattern.span)) =>
            {
                let ok = type_name.text == "ok";
                let inner = self.pattern_test(&fields[0].1, &format!("{at}.value"), binds);
                format!("(rv_is_result({at}, {ok}) && {inner})")
            }
            PatternKind::Record { fields, .. } => {
                let callee = self.checked().patterns[&key(pattern.span)].clone();
                let (js_type, info) = self.type_js_name(&callee);
                let mut tests = vec![format!("rv_is_type({at}, {js_type})")];
                for (field, inner) in fields {
                    let i = info.fields.iter().position(|f| f.name == field.text).expect("checked");
                    tests.push(self.pattern_test(inner, &format!("{at}.fields[{i}]"), binds));
                }
                format!("({})", tests.join(" && "))
            }
            PatternKind::Either(options) => {
                let tests: Vec<String> = options.iter().map(|o| self.pattern_test(o, at, binds)).collect();
                format!("({})", tests.join(" || "))
            }
        }
    }

    fn type_js_name(&self, callee: &Callee) -> (String, TypeInfo) {
        let info = self.checked().type_info(callee).expect("checked").clone();
        let name = match callee {
            Callee::Type(_) => format!("T_{}{}", self.tag, ident(&info.name)),
            Callee::ModuleType { unit, name } => format!("T_{}{}", self.tags[*unit], ident(name)),
            _ => unreachable!(),
        };
        (name, info)
    }

    fn for_loop(&mut self, name: &Name, items: &Expr, body: &[Stmt], out: &mut Code) {
        let decl = key(name.span);
        let id = ident(&name.text);
        let bind_item = |gen: &mut Self, out: &mut Code, item: &str| {
            let local = gen.fresh(&format!("v_{id}_"));
            out.line(format!("let {local} = {item};"));
            gen.bind(&name.text, decl, Storage::Local(local));
        };
        if let ExprKind::Range { start, end } = &items.kind {
            let start = self.expr(start);
            let end = self.expr(end);
            let w = self.rw_len(items.span, 3);
            let k = self.fresh("_k");
            out.open(format!(
                "for (let [{k}, _step, _n] = rv_range_count({start}, {end}, {w}); _n > 0; _n--, {k} += _step) {{"
            ));
            let item = format!("rv_norm({k})");
            self.block(body, out, |gen, out| bind_item(gen, out, &item));
            out.close("}");
        } else {
            let items_code = self.expr(items);
            let w = self.rw(items.span);
            let item = self.fresh("_item");
            out.open(format!("for (const {item} of rv_iterate({items_code}, {w})) {{"));
            self.block(body, out, |gen, out| bind_item(gen, out, &item));
            out.close("}");
        }
    }

    // ---- Functions ----

    fn make_function_value(&mut self, function: &Function, code: &str) -> String {
        let params: Vec<&str> = function.params.iter().map(|p| p.name.text.as_str()).collect();
        let required = function.params.iter().filter(|p| p.default.is_none()).count();
        format!(
            "rv_closure({code}, {}, {}, {}, {required})",
            js_string(&function.name.text),
            js_string(&params.join(", ")),
            params.len()
        )
    }

    /// A function written in Rove, as a JavaScript function, into `out`.
    fn function(&mut self, function: &Function, code: String, out: &mut Code) {
        let id = key(function.name.span);
        let section = function.name.text.starts_with('<').then(|| {
            let record = self.fresh("SEC_");
            self.declarations.push(format!(
                "const {record} = new RvSection({}, {}, {});",
                js_string(&function.name.text),
                self.file_id,
                function.name.span.line
            ));
            record
        });
        let tasks = rove_checker::starts_tasks(&function.body);
        self.contexts.push(Context { section: section.clone(), passes_up: false, tasks, promises: crate::promises_of(function) });
        self.scopes.push(HashMap::new());
        let mut body = Code { indent: out.indent + 2, ..Code::default() };
        let w = self.rw(function.name.span);
        let enter = format!("rv_enter({w}, {});", js_string(&function.name.text));
        if let Some(record) = &section {
            body.line(format!("rv_section_enter({record});"));
        }
        if function.has_needs() {
            body.line("const _from = rv_take_call();");
        }
        self.params(&function.params, &mut body);
        for param in function.params.iter().filter(|p| p.checks()) {
            let place = self.place(key(param.name.span));
            let kind = self.kind(param.kind.as_ref(), param.or_nothing());
            // The two most common kinds are asked for right here.
            let quick = match kind.as_str() {
                "\"number\"" => format!("typeof {place} !== \"number\" && "),
                t if t.starts_with("T_") => format!("!({place} instanceof RvRecord && {place}.type === {t}) && "),
                _ => String::new(),
            };
            body.line(format!(
                "if ({quick}!rv_fits_kind({place}, {kind})) rv_wrong_kind({}, {}, {kind}, {place}, _from, {});",
                js_string(&function.name.text),
                js_string(&param.name.text),
                self.rw(param.name.span)
            ));
        }
        if self.contexts.len() == 2 && self.scopes.len() == 2 {
            let unit = self.is_library.then_some(self.file_id);
            if let Some(slot) = stand_ins::of_function(&self.stand_ins, id, unit, &function.name.text) {
                let values: Vec<String> =
                    function.params.iter().map(|p| self.place(key(p.name.span))).collect();
                body.line(format!("if (rv_pretends({slot})) return rv_stand_in({slot}, [{}], '-', {w});", values.join(", ")));
            }
        }
        if !function.settings.is_empty() {
            let defaults: Vec<String> = function
                .settings
                .iter()
                .map(|s| match &s.kind {
                    DeclaredKind::Choice { default, .. } => js_string(&default.text),
                    DeclaredKind::Number { default } => self.expr(default),
                    DeclaredKind::Text { default } => js_string(default),
                })
                .collect();
            let array = self.fresh("S");
            body.line(format!("const {array} = settings ? settings : [{}];", defaults.join(", ")));
            self.bind("settings", settings_decl(function), Storage::Settings { owner: id, array });
        }
        self.block_in_scope(&function.body, &mut body);
        body.line(self.leave());
        body.line("return null;");
        self.scopes.pop();
        let context = self.contexts.pop().unwrap();
        self.mark(function.name.span, out);
        out.line(format!("// fn {}", function.name.text));
        out.open(format!("function {code}(argv, settings) {{"));
        out.line(enter);
        if tasks {
            out.line("const _tasks = rv_task_mark();");
        }
        self.wrap_body(&context, body.text, out);
        out.close("}");
    }

    /// A function's body; with `value?` in it, inside a try that hands back
    /// what `?` passed up.
    fn wrap_body(&self, context: &Context, body: String, out: &mut Code) {
        if !context.passes_up {
            out.text.push_str(&dedent(&body));
            return;
        }
        let leave = leave(context);
        out.open("try {");
        out.text.push_str(&body);
        out.indent -= 1;
        out.open("} catch (e) {");
        out.line(format!("if (e instanceof RvPassUp) {{ {leave} return e.value; }}"));
        out.line("throw e;");
        out.close("}");
    }

    fn params(&mut self, params: &[Param], out: &mut Code) {
        for (i, param) in params.iter().enumerate() {
            let value = match &param.default {
                Some(default) => {
                    let default = self.expr(default);
                    format!("argv[{i}] !== undefined ? argv[{i}] : {default}")
                }
                None => format!("argv[{i}]"),
            };
            let local = self.fresh(&format!("v_{}_", ident(&param.name.text)));
            out.line(format!("let {local} = {value};"));
            self.bind(&param.name.text, key(param.name.span), Storage::Local(local));
        }
    }

    fn expect(&mut self, condition: &Expr, span: Span, out: &mut Code) {
        let w = self.rw_len(span, 6);
        out.line("rv_expects++;");
        self.condition(condition, ("rv_expect_compare_failed", "rv_expect_check"), "", &w, out);
    }

    /// A `needs` or `promises` line. The report about a `needs` points at
    /// the call, which `_from` holds.
    fn promise(&mut self, needs: bool, function: &str, condition: &Expr, span: Span, out: &mut Code) {
        let from = if needs { "_from" } else { "RV_NOWHERE" };
        let lead = format!("{needs}, {}, ", js_string(function));
        let tail = format!("{from}, {}", self.rw_len(span, if needs { 5 } else { 8 }));
        self.condition(condition, ("rv_promise_compare_failed", "rv_promise_check"), &lead, &tail, out);
    }

    /// Check a condition: when it isn't true, call the first of `failing`
    /// for a comparison and the second for anything else, with `lead`
    /// before the condition's text and `tail` after everything.
    fn condition(
        &mut self,
        condition: &Expr,
        (compare_failed, check): (&str, &str),
        lead: &str,
        tail: &str,
        out: &mut Code,
    ) {
        let shown = rove_reader::show::show_expr(condition);
        let shown = shown.strip_prefix('(').and_then(|t| t.strip_suffix(')')).unwrap_or(&shown).to_string();
        out.open("{");
        if let ExprKind::Binary {
            op:
                op @ (BinaryOp::Equal
                | BinaryOp::NotEqual
                | BinaryOp::Less
                | BinaryOp::LessOrEqual
                | BinaryOp::Greater
                | BinaryOp::GreaterOrEqual),
            left,
            right,
        } = &condition.kind
        {
            let function = match op {
                BinaryOp::Equal => "rv_eq",
                BinaryOp::NotEqual => "rv_not_eq",
                BinaryOp::Less => "rv_less",
                BinaryOp::LessOrEqual => "rv_less_eq",
                BinaryOp::Greater => "rv_greater",
                _ => "rv_greater_eq",
            };
            let compare = if matches!(op, BinaryOp::Equal | BinaryOp::NotEqual) {
                format!("{function}(_l, _r)")
            } else {
                format!("{function}(_l, _r, {})", self.rw(condition.span))
            };
            let left_code = self.expr(left);
            out.line(format!("const _l = {left_code};"));
            let right_code = self.expr(right);
            out.line(format!("const _r = {right_code};"));
            let side = |e: &Expr| {
                let plain = matches!(
                    &e.kind,
                    ExprKind::Whole(_) | ExprKind::Decimal(_) | ExprKind::Text(_) | ExprKind::Bool(_) | ExprKind::Nothing
                ) || matches!(&e.kind, ExprKind::Unary { op: UnaryOp::Negative, operand } if matches!(operand.kind, ExprKind::Whole(_) | ExprKind::Decimal(_)));
                if plain {
                    "null".to_string()
                } else {
                    js_string(&rove_reader::show::show_expr(e))
                }
            };
            out.line(format!(
                "if (!{compare}) {compare_failed}({lead}{}, {}, _l, {}, _r, {tail});",
                js_string(&shown),
                side(left),
                side(right)
            ));
        } else {
            let value = self.expr(condition);
            out.line(format!("const _v = {value};"));
            out.line(format!("{check}({lead}{}, _v, {tail});", js_string(&shown)));
        }
        out.close("}");
    }

    fn leave(&self) -> String {
        leave(self.contexts.last().unwrap())
    }

    fn lambda(&mut self, params: &[Param], body: &Expr, span: Span) -> String {
        self.contexts.push(Context { section: None, passes_up: false, tasks: false, promises: None });
        self.scopes.push(HashMap::new());
        let mut out = Code { indent: 2, ..Code::default() };
        let w = self.rw_len(span, 2);
        self.params(params, &mut out);
        let value = self.expr(body);
        out.line(format!("const _r = {value};"));
        out.line("rv_leave();");
        out.line("return _r;");
        self.scopes.pop();
        let context = self.contexts.pop().unwrap();
        let mut code = Code { indent: 1, ..Code::default() };
        code.line(format!("rv_enter({w}, \"fn\");"));
        self.wrap_body(&context, out.text, &mut code);
        let names: Vec<&str> = params.iter().map(|p| p.name.text.as_str()).collect();
        let required = params.iter().filter(|p| p.default.is_none()).count();
        format!(
            "rv_closure(function (argv, settings) {{\n{}}}, \"fn\", {}, {}, {required})",
            code.text,
            js_string(&names.join(", ")),
            names.len()
        )
    }

    // ---- Expressions ----

    fn container(&mut self, expr: &Expr, for_let: bool) -> String {
        match &expr.kind {
            ExprKind::List(items) => {
                let parts: Vec<String> = items.iter().map(|item| self.part(item, for_let)).collect();
                format!("rv_list_of([{}])", parts.join(", "))
            }
            ExprKind::Dict(pairs) => {
                let w = self.rw(expr.span);
                let parts: Vec<String> = pairs
                    .iter()
                    .flat_map(|(key, value)| {
                        let k = self.expr(key);
                        let v = self.part(value, for_let);
                        [k, v]
                    })
                    .collect();
                format!("rv_dict_of([{}], {w})", parts.join(", "))
            }
            _ => unreachable!("only lists and dictionaries are containers"),
        }
    }

    fn part(&mut self, item: &Expr, for_let: bool) -> String {
        if !for_let {
            return self.expr(item);
        }
        if matches!(item.kind, ExprKind::List(_) | ExprKind::Dict(_)) {
            return self.container(item, true);
        }
        let value = self.expr(item);
        match lock_for(item, self.checked().operators) {
            "rv_lock" => value,
            lock => format!("{lock}({value})"),
        }
    }

    fn expr(&mut self, expr: &Expr) -> String {
        match &expr.kind {
            ExprKind::Whole(n) => js_whole(*n),
            ExprKind::Decimal(n) => js_decimal(*n),
            ExprKind::Text(text) => js_string(text),
            ExprKind::Bool(b) => b.to_string(),
            ExprKind::Nothing => "null".into(),
            ExprKind::Name(name) | ExprKind::Word(name) => self.read_name(name, expr.span),
            ExprKind::TextWithSlots(parts) => self.text_with_slots(parts),
            ExprKind::List(_) | ExprKind::Dict(_) => self.container(expr, false),
            ExprKind::Try(inner) => {
                let value = self.expr(inner);
                let w = self.rw(expr.span);
                if self.contexts.len() == 1 {
                    return format!("rv_try_top({value}, {w})");
                }
                self.contexts.last_mut().unwrap().passes_up = true;
                match self.contexts.last().unwrap().promises.clone() {
                    // Handing back nothing has to keep the promises too.
                    Some((name, params)) => {
                        let checks = self.read_name(&name, expr.span);
                        let values: Vec<String> = params.iter().map(|p| self.read_name(p, expr.span)).collect();
                        format!("rv_try_kept({value}, () => rv_call_with({checks}, [null, {}], null, {w}))", values.join(", "))
                    }
                    None => format!("rv_try({value})"),
                }
            }
            ExprKind::Unary { op, operand } => {
                match op {
                    UnaryOp::Negative => {
                        let operand = self.expr(operand);
                        let w = self.rw(expr.span);
                        format!("rv_neg({operand}, {w})")
                    }
                    UnaryOp::Not => format!("!({})", self.yes_or_no(operand)),
                }
            }
            ExprKind::Binary { op, left, right } => self.binary(*op, left, right, expr.span),
            ExprKind::IfValue { condition, yes, no } => {
                let condition = self.yes_or_no(condition);
                let yes = self.expr(yes);
                let no = self.expr(no);
                format!("({condition} ? {yes} : {no})")
            }
            ExprKind::Range { start, end } => {
                let start = self.expr(start);
                let end = self.expr(end);
                let w = self.rw_len(expr.span, 3);
                format!("rv_range({start}, {end}, {w})")
            }
            ExprKind::Call { func, args } => self.call(expr, func, args),
            ExprKind::Tagged { expr: inner, .. } => match &inner.kind {
                ExprKind::Call { func, args } => self.call(inner, func, args),
                _ => self.expr(inner),
            },
            ExprKind::Index { target, index } => {
                let target = self.looked_into(target);
                let index = self.expr(index);
                let w = self.rw(expr.span);
                format!("rv_index({target}, {index}, {w})")
            }
            ExprKind::Field { target, name } => self.field(target, name),
            ExprKind::Named { value, .. } => self.expr(value),
            ExprKind::Lambda { params, body } => self.lambda(params, body, expr.span),
        }
    }

    /// JavaScript that is true or false for an expression used as a
    /// question: after `if`, `while`, `not`, and around `and` and `or` there.
    fn yes_or_no(&mut self, expr: &Expr) -> String {
        match &expr.kind {
            ExprKind::Binary { op: op @ (BinaryOp::And | BinaryOp::Or), left, right } => {
                let left = self.yes_or_no(left);
                let right = self.yes_or_no(right);
                format!("({left} {} {right})", if *op == BinaryOp::And { "&&" } else { "||" })
            }
            ExprKind::Binary { op: BinaryOp::Equal | BinaryOp::NotEqual, .. } | ExprKind::Unary { op: UnaryOp::Not, .. } => {
                self.expr(expr)
            }
            _ => format!("rv_truthy({})", self.expr(expr)),
        }
    }

    fn binary(&mut self, op: BinaryOp, left: &Expr, right: &Expr, span: Span) -> String {
        match op {
            BinaryOp::And | BinaryOp::Or => {
                let left = self.expr(left);
                let right = self.expr(right);
                let t = self.fresh("_t");
                if op == BinaryOp::And {
                    format!("(({t}) => (rv_truthy({t}) ? {right} : {t}))({left})")
                } else {
                    format!("(({t}) => (rv_truthy({t}) ? {t} : {right}))({left})")
                }
            }
            BinaryOp::OrElse => {
                let left = self.expr(left);
                let right = self.expr(right);
                let t = self.fresh("_t");
                format!("(({t}) => (rv_passes_up({t}) ? {right} : rv_inside({t})))({left})")
            }
            _ => {
                let function = match op {
                    BinaryOp::Add => "rv_add",
                    BinaryOp::Subtract => "rv_sub",
                    BinaryOp::Multiply => "rv_mul",
                    BinaryOp::Divide => "rv_div",
                    BinaryOp::Remainder => "rv_rem",
                    BinaryOp::Equal => "rv_eq",
                    BinaryOp::NotEqual => "rv_not_eq",
                    BinaryOp::Less => "rv_less",
                    BinaryOp::LessOrEqual => "rv_less_eq",
                    BinaryOp::Greater => "rv_greater",
                    BinaryOp::GreaterOrEqual => "rv_greater_eq",
                    BinaryOp::And | BinaryOp::Or | BinaryOp::OrElse => unreachable!(),
                };
                // Nothing else is equal to a text or to nothing, so for those
                // JavaScript's own comparison is right, and quicker.
                let simple = |e: &Expr| matches!(e.kind, ExprKind::Text(_) | ExprKind::Nothing);
                let plain = simple(left) || simple(right);
                let left = self.expr(left);
                let right = self.expr(right);
                if plain && op == BinaryOp::Equal {
                    format!("({left} === {right})")
                } else if plain && op == BinaryOp::NotEqual {
                    format!("({left} !== {right})")
                } else if matches!(op, BinaryOp::Equal | BinaryOp::NotEqual) {
                    format!("{function}({left}, {right})")
                } else {
                    let w = self.rw_len(span, op.symbol().len());
                    format!("{function}({left}, {right}, {w})")
                }
            }
        }
    }

    fn module_named(&self, name: &str) -> Option<Module> {
        if self.lookup(name).is_some() {
            return None;
        }
        if let Some(&unit) = self.unit.uses.get(name) {
            return Some(Module::Rove(unit));
        }
        if self.builtin_uses.contains(&name.to_string()) {
            return rove_library::builtin_module(name).map(Module::Builtin);
        }
        None
    }

    fn module_member(&mut self, module: Module, module_name: &str, name: &Name) -> String {
        match module {
            Module::Builtin(m) => {
                if let Some(value) = m.constant(&name.text) {
                    return js_number(value);
                }
                let f = m.function(&name.text).expect("the checker found it");
                let var = format!("B_{}{}_{}", self.tag, m.name, f.name);
                // The function, called with the defaults for its settings.
                let mut args: Vec<String> = (0..f.params.len()).map(|i| format!("a[{i}]")).collect();
                args.extend(self.settings_args(&[], f.settings, name.span));
                args.push("RV_NOWHERE".into());
                let real = format!("rv_{}_{}({})", m.name, f.name, args.join(", "));
                let code = self.may_pretend(f, "...a", "RV_NOWHERE", real);
                let line = format!(
                    "const {var} = rv_builtin((a) => {code}, {}, {}, {}, {});",
                    js_string(&format!("{}.{}", m.name, f.name)),
                    js_string(&f.param_names()),
                    f.params.len(),
                    f.required_args()
                );
                if !self.declarations.contains(&line) {
                    self.declarations.push(line);
                }
                var
            }
            Module::Rove(unit) => {
                let global = format!("g_{}{}", self.tags[unit], ident(&name.text));
                let shown = format!("{module_name}.{}", name.text);
                let w = self.rw(name.span);
                format!("rv_read({global}, {}, {w})", js_string(&shown))
            }
        }
    }

    fn field(&mut self, target: &Expr, name: &Name) -> String {
        if let ExprKind::Name(target_name) = &target.kind {
            if let Some(module) = self.module_named(target_name) {
                return self.module_member(module, target_name, name);
            }
            if let Some(decl) = self.lookup(target_name) {
                if let Storage::Settings { owner, array } = self.bindings[&decl].storage.clone() {
                    let index = self.checked().functions[&owner]
                        .settings
                        .iter()
                        .position(|s| s.name == name.text)
                        .expect("the checker makes sure the setting exists");
                    return format!("{array}[{index}]");
                }
            }
        }
        let w = self.rw(name.span);
        if name.text == "length" {
            return format!("rv_length({}, {w})", self.looked_into(target));
        }
        let target = self.expr(target);
        self.read_field(&target, name, &w)
    }

    /// A field, looked for first where it most likely is (see likely.rs).
    fn read_field(&self, record: &str, name: &Name, w: &str) -> String {
        let field = js_string(&name.text);
        match self.likely.get(&name.text) {
            Some(place) => format!("rv_field_at({record}, {}, {}, {field}, {w})", place.c_type, place.index),
            None => format!("rv_get_field({record}, {field}, {w})"),
        }
    }

    fn text_with_slots(&mut self, parts: &[TextPart]) -> String {
        let mut pieces = vec!["\"\"".to_string()];
        for part in parts {
            match part {
                TextPart::Plain(text) => pieces.push(js_string(text)),
                TextPart::Slot { expr, .. } => {
                    let value = self.expr(expr);
                    let chosen = self.unit.resolved.slot(key(expr.span)).to_vec();
                    let defaults = chosen.iter().all(|c| matches!(c.value, Value::Default(_)));
                    if defaults {
                        pieces.push(format!("rv_show({value}, false)"));
                    } else {
                        let settings = self.settings_args(&chosen, FORMAT_SETTINGS, expr.span);
                        let w = self.rw(expr.span);
                        pieces.push(format!(
                            "rv_slot({value}, {}, {}, {}, {}, {}, {w})",
                            settings[0], settings[1], settings[2], settings[3], numbers_only(&chosen)
                        ));
                    }
                }
            }
        }
        format!("({})", pieces.join(" + "))
    }

    fn settings_args(&mut self, chosen: &[Chosen], specs: &[SettingSpec], span: Span) -> Vec<String> {
        specs
            .iter()
            .map(|spec| {
                let chosen = chosen.iter().find(|c| c.name == spec.name);
                match spec.kind {
                    SettingKind::Choice(choices) => {
                        let at = |word: &str| choices.iter().position(|c| *c == word).expect("the checker checks choices").to_string();
                        if let Some(picks) = chosen.and_then(Chosen::picks) {
                            return self.picked(picks, &at);
                        }
                        at(chosen.and_then(Chosen::word).or(spec.default).unwrap())
                    }
                    _ => match chosen.map(|c| &c.value) {
                        Some(Value::Word(name)) => self.read_name(name, span),
                        Some(Value::Expr(expr)) => self.expr(expr),
                        Some(Value::Default(Some(_))) | None if spec.default.is_some() => {
                            default_value(spec, default_or(chosen, spec))
                        }
                        _ => "null".to_string(),
                    },
                }
            })
            .collect()
    }

    /// An `if` that picks a choice word, with the code for each word.
    fn picked(&mut self, value: &Expr, code: &dyn Fn(&str) -> String) -> String {
        match &value.kind {
            ExprKind::IfValue { condition, yes, no } => {
                format!("({} ? {} : {})", self.yes_or_no(condition), self.picked(yes, code), self.picked(no, code))
            }
            _ => code(rove_settings::choice_word(value)),
        }
    }

    fn user_setting(&mut self, setting: &SettingInfo, chosen: &Chosen, span: Span) -> String {
        match (&setting.kind, &chosen.value) {
            (Kind::Choice(_), _) if chosen.picks().is_some() => self.picked(chosen.picks().unwrap(), &js_string),
            (Kind::Choice(_), _) => js_string(chosen.word().expect("choice settings are words")),
            (_, Value::Word(name)) => self.read_name(name, span),
            (_, Value::Expr(expr)) => self.expr(expr),
            (_, Value::Default(None)) => "null".to_string(),
            (Kind::Text, Value::Default(Some(text))) => {
                let text = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(text);
                js_string(text)
            }
            (_, Value::Default(Some(number))) => js_number_text(number),
        }
    }

    // ---- Calls ----

    fn call(&mut self, call: &Expr, func: &Expr, args: &[Expr]) -> String {
        let callee = match &func.kind {
            ExprKind::Name(_) | ExprKind::Field { .. } => self.checked().calls.get(&key(call.span)).cloned(),
            _ => None,
        };
        let (name_span, shown) = match &func.kind {
            ExprKind::Name(name) => (Span::new(func.span.line, func.span.col, name.chars().count()), name.clone()),
            ExprKind::Field { name, .. } => (name.span, name.text.clone()),
            _ => (func.span, String::new()),
        };
        let w = self.rw(name_span);

        match callee {
            Some(callee @ (Callee::Type(_) | Callee::ModuleType { .. })) => {
                let (js_type, info) = self.type_js_name(&callee);
                let n = info.fields.len();
                let slots = self.checked().slots(&callee, args);
                let values: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
                let make = js_type.replacen("T_", "make_", 1);
                in_places(&slots, values, n, |argv| format!("{make}([{argv}], {w})"))
            }
            Some(Callee::From { kind, list }) => {
                format!("rv_from_outside({}, {}, {list}, {w})", self.expr(&args[0]), self.type_js_name(&kind).0)
            }
            Some(Callee::Builtin(b)) => {
                if let Some(m) = rove_library::catalog::module_of(b) {
                    if let Some((left, right)) = crate::calls::rounded_division(b, args) {
                        let at = self.rw_len(args[0].span, 1);
                        let (left, right) = (self.expr(left), self.expr(right));
                        return format!("rv_math_{}_of({left}, {right}, {at}, {w})", b.name);
                    }
                    let in_place = std::mem::take(&mut self.in_place);
                    let mut values: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
                    if in_place {
                        values[0] = format!("rv_in_place({}, \"random.shuffle\", \"shuffled\", {w})", values[0]);
                    }
                    let chosen = self.unit.resolved.call(key(call.span)).to_vec();
                    values.extend(self.settings_args(&chosen, b.settings, func.span));
                    let given = values[..args.len()].join(", ");
                    values.push(w.clone());
                    let real = format!("rv_{}_{}({})", m.name, b.name, values.join(", "));
                    return self.may_pretend(b, &given, &w, real);
                }
                self.builtin_call(b.name, args, key(call.span), func.span, &w)
            }
            Some(Callee::C(k)) if !self.unit.web.is_empty() => {
                let info = self.checked().c_functions[&k].clone();
                let values: Vec<String> = args
                    .iter()
                    .zip(&info.params)
                    .map(|(arg, (param, c_type))| {
                        let what = js_string(&format!("{param} in {}", info.rove_name));
                        let (value, at) = (self.expr(arg), self.rw(arg.span));
                        match c_type.as_str() {
                            "double" | "float" => format!("rv_c_double({value}, {what}, {at})"),
                            "bool" => format!("rv_c_bool({value}, {what}, {at})"),
                            "text" => format!("rv_c_text({value}, {what}, {at})"),
                            whole => format!("rv_c_whole({value}, \"{whole}\", {what}, {at})"),
                        }
                    })
                    .collect();
                let call = format!("C_{}.{}({})", self.tag, info.name, values.join(", "));
                match info.returns.as_deref() {
                    None => format!("({call}, null)"),
                    Some("double" | "float") => format!("rv_dec({call})"),
                    Some("bool") => format!("!!{call}"),
                    Some("text") => format!("rv_from_js_text({call})"),
                    Some(_) => call,
                }
            }
            Some(Callee::C(_)) => {
                self.not_here(
                    name_span,
                    "a program built as JavaScript can't call C functions.",
                    "build it without --js (or --web as WebAssembly), or give the same functions in JavaScript: use c \"draw.h\" <web: \"draw.js\">.",
                );
                "null".into()
            }
            Some(callee @ (Callee::User(_) | Callee::Module { .. })) => {
                let info = self.checked().function(&callee);
                let settings = if info.settings.is_empty() {
                    "null".to_string()
                } else {
                    let chosen = self.unit.resolved.call(key(call.span)).to_vec();
                    let values: Vec<String> = info
                        .settings
                        .iter()
                        .zip(&chosen)
                        .map(|(setting, c)| self.user_setting(setting, c, call.span))
                        .collect();
                    format!("[{}]", values.join(", "))
                };
                let (direct, target) = match &callee {
                    Callee::Module { unit, name } => {
                        (Some(format!("fn_{}{}", self.tags[*unit], ident(name))), String::new())
                    }
                    _ => {
                        let decl = self.lookup(&shown).expect("the checker found this function");
                        let direct = match &self.bindings[&decl].storage {
                            Storage::TopFn { code, .. } => Some(code.clone()),
                            _ => None,
                        };
                        (direct, self.read_name(&shown, func.span))
                    }
                };
                let values: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
                let into_library = matches!(callee, Callee::Module { .. });
                let slots = self.checked().slots(&callee, args);
                let n = slots.iter().map(|s| s + 1).max().unwrap_or(0);
                in_places(&slots, values, n, |argv| {
                    let mut argv = format!("[{argv}]");
                    if info.needs || info.kinds.iter().any(|k| k.checks()) {
                        argv = format!("rv_called({argv}, {w})");
                    }
                    match &direct {
                        Some(code) if into_library => format!("rv_in_library({w}, {code}, {argv}, {settings})"),
                        Some(code) => format!("{code}({argv}, {settings})"),
                        None => format!("rv_call_with({target}, {argv}, {settings}, {w})"),
                    }
                })
            }
            None => {
                if let ExprKind::Field { target, name } = &func.kind {
                    return self.method(target, name, args);
                }
                let f = self.expr(func);
                let values: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
                format!("rv_call({f}, [{}], {w})", values.join(", "))
            }
        }
    }

    /// A call to a function that comes with Rove, which something may be
    /// standing in for.
    fn may_pretend(&self, b: &'static rove_library::Builtin, given: &str, w: &str, real: String) -> String {
        match stand_ins::of_builtin(&self.stand_ins, b) {
            Some(slot) => {
                let gives = stand_ins::gives(b);
                format!("(rv_pretends({slot}) ? rv_stand_in({slot}, [{given}], '{gives}', {w}) : {real})")
            }
            None => real,
        }
    }

    fn method(&mut self, target: &Expr, name: &Name, args: &[Expr]) -> String {
        let target = self.expr(target);
        let values: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
        let w = self.rw(name.span);
        let method = name.text.as_str();
        let known = rove_library::catalog::is_action(method, args.len());
        if known {
            let mut all = vec![target];
            all.extend(values);
            all.push(w);
            let to_the_end = if TO_THE_END.contains(&method) && args.len() == 1 { "_from" } else { "" };
            format!("rv_m_{method}{to_the_end}({})", all.join(", "))
        } else {
            let get = if rove_library::catalog::is_action_name(method) { "rv_action_field" } else { "rv_get_field" };
            format!("rv_call({get}({target}, {}, {w}), [{}], {w})", js_string(method), values.join(", "))
        }
    }

    fn builtin_call(&mut self, name: &str, args: &[Expr], call: Key, span: Span, w: &str) -> String {
        let b = rove_library::builtin(name).unwrap();
        let chosen = self.unit.resolved.call(call).to_vec();
        let in_place = std::mem::take(&mut self.in_place);
        let mut a: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
        if in_place {
            a[0] = format!("rv_in_place({}, \"sort\", \"sorted\", {w})", a[0]);
        }
        let n = a.len();
        let s = self.settings_args(&chosen, b.settings, span);
        match name {
            "print" => format!("rv_print([{}], {}, {})", a.join(", "), s[0], s[1]),
            "sort" => format!("rv_sort({}, {}, {}, {}, {}, {w})", a[0], s[0], s[1], s[2], s[3]),
            "average" => format!("rv_average({}, {w})", a[0]),
            "sum" => format!("rv_sum({}, {w})", a[0]),
            "min" => format!("rv_min({}, {w})", a[0]),
            "max" => format!("rv_max({}, {w})", a[0]),
            "round" => format!("rv_round({}, {}, {w})", a[0], s[0]),
            "filter" => format!("rv_filter({}, {}, {w})", a[0], a[1]),
            "map" => format!("rv_map({}, {}, {w})", a[0], a[1]),
            "take" => format!("rv_take({}, {}, {}, {w})", a[0], a[1], s[0]),
            "join" => format!("rv_join({}, {}, {w})", a[0], s[0]),
            "text" => format!("rv_to_text({})", a[0]),
            "kind" => format!("rv_kind({})", a[0]),
            "number" => format!("rv_to_number({}, {w})", a[0]),
            "character" => format!("rv_character({}, {w})", a[0]),
            "ok" => format!("rv_ok({})", a[0]),
            "err" => format!("rv_err({})", a[0]),
            "attempt" => format!("rv_attempt({}, {}, {w})", a[0], s[0]),
            "spawn" => format!("rv_spawn({}, {w})", a[0]),
            "await" => format!("rv_await({}, {w})", a[0]),
            "await first" => format!("rv_await_first({}, {w})", a[0]),
            "stop" => format!("rv_stop_with({}, {w})", a[0]),
            "input" => {
                let prompt = a.first().cloned().unwrap_or_else(|| "null".into());
                self.may_pretend(b, &a.join(", "), w, format!("rv_input({n}, {prompt})"))
            }
            other => unreachable!("no translation for the built-in {other}"),
        }
    }

    // ---- This file's part ----

    fn finish(self, top: String) -> Part {
        let mut declarations = String::new();
        for line in self.types.iter().chain(&self.type_kinds).chain(&self.declarations) {
            declarations.push_str(&unmapped());
            declarations.push_str(line);
            declarations.push('\n');
        }
        Part { tag: self.tag, file_id: self.file_id, wheres: self.wheres, declarations, functions: self.functions, top }
    }
}

/// Each of `values` in its own place among the `n` a call hands over. They
/// are worked out in the order they're written, wherever they go.
fn in_places(slots: &[usize], values: Vec<String>, n: usize, call: impl FnOnce(&str) -> String) -> String {
    let mut argv = vec!["undefined".to_string(); n];
    if slots.windows(2).all(|p| p[0] < p[1]) {
        for (value, slot) in values.into_iter().zip(slots) {
            argv[*slot] = value;
        }
        return call(&argv.join(", "));
    }
    let names: Vec<String> = (0..values.len()).map(|i| format!("_a{i}")).collect();
    for (name, slot) in names.iter().zip(slots) {
        argv[*slot] = name.clone();
    }
    format!("(({}) => {})({})", names.join(", "), call(&argv.join(", ")), values.join(", "))
}

fn assemble(units: &[Unit], tags: &[String], parts: Vec<Part>) -> String {
    let kept = reached_functions(&parts);
    // Each file's start: the functions it keeps, made into values, then
    // its own top-level code.
    let mut starts = Vec::new();
    for (part, keep) in parts.iter().zip(&kept) {
        let mut start = format!("{}function start_{}() {{\n", unmapped(), part.tag);
        for (f, k) in part.functions.iter().zip(keep) {
            if *k {
                start.push_str(&format!("    {} = {};\n", f.value, f.make));
            }
        }
        start.push_str(&part.top);
        start.push_str(&unmapped());
        start.push_str("}\n");
        starts.push(start);
    }
    let mut code = String::new();
    for (part, keep) in parts.iter().zip(&kept) {
        code.push_str(&part.declarations);
        for (f, k) in part.functions.iter().zip(keep) {
            if *k {
                code.push_str(&unmapped());
                code.push_str(&format!("let {};\n", f.value));
            }
        }
        for (f, k) in part.functions.iter().zip(keep) {
            if *k {
                code.push_str(&unmapped());
                code.push_str(&f.body);
                code.push('\n');
            }
        }
        code.push('\n');
    }
    for start in &starts {
        code.push_str(start);
        code.push('\n');
    }
    // The places reports can point at, and the lines of each file they
    // show: only the ones the code that stayed can reach.
    let mut used_lines: Vec<std::collections::BTreeSet<usize>> = vec![Default::default(); units.len()];
    let mut where_lists = String::new();
    for part in &parts {
        let used = used_wheres(&code, &part.tag, part.wheres.len());
        let list: Vec<String> = part
            .wheres
            .iter()
            .zip(&used)
            .map(|(&(line, col, len), &u)| {
                if u {
                    used_lines[part.file_id].insert(line);
                    format!("[{}, {line}, {col}, {len}]", part.file_id)
                } else {
                    "0".to_string()
                }
            })
            .collect();
        where_lists.push_str(&format!("const W_{} = [{}];\n", part.tag, list.join(", ")));
    }
    let mut out = String::new();
    out.push_str("\n// ================================================== the program\n\n");
    // The program's own file is kept whole; a library's lines that no
    // report can show are left empty (the numbering stays the same).
    let files: Vec<String> = units
        .iter()
        .enumerate()
        .map(|(i, u)| {
            let source = if u.module.is_empty() { u.source.to_string() } else { only_lines(u.source, &used_lines[i]) };
            format!("[{}, {}]", js_string(&u.filename), js_string(&source))
        })
        .collect();
    out.push_str(&format!("const RV_FILES = [\n    {},\n];\n\n", files.join(",\n    ")));
    out.push_str(&unmapped());
    out.push_str(&where_lists);
    out.push_str(&code);
    out.push_str(&unmapped());
    out.push_str("function rove_main() {\n");
    for tag in tags {
        out.push_str(&format!("    start_{tag}();\n"));
    }
    out.push_str("}\n\n");
    out.push_str(
        "// Under node the program runs now; a web page (rove-web.js) starts it.\n\
         if (rv_node && typeof module !== \"undefined\" && require.main === module) rv_main(RV_FILES, rove_main);\n\
         else if (rv_node && typeof module !== \"undefined\" && require(\"worker_threads\").workerData === \"rove\") rv_main(RV_FILES, rove_main);\n\
         else globalThis.RoveProgram = {\n    \
             start: (host) => rv_web_start(RV_FILES, rove_main, host),\n    \
             call: rv_web_call,\n    \
             release: rv_web_release,\n    \
             view: rv_web_view,\n    \
             hear: rv_web_hear,\n\
         };\n",
    );
    out.push_str("})();\n");
    // Only the runtime pieces this program uses go in front of it.
    let runtime = crate::js_trim::trimmed_runtime(&out);
    format!("(function () {{\n{runtime}{out}")
}

// A note of where code came from looks like "\u{1}file,line,col\u{2}". No
// JavaScript the translator writes holds those two characters (js_string
// writes them as \x01 and \x02), so the notes can't be mistaken.
const MARK_START: char = '\u{1}';
const MARK_END: char = '\u{2}';

/// Which top-level functions the program can reach, for each part: the
/// ones its code names (`fn_X` or `g_X`), and the ones those name, and so
/// on. Words are read as in `js_trim`, so a name in a string keeps its
/// function too: a doubt keeps it.
fn reached_functions(parts: &[Part]) -> Vec<Vec<bool>> {
    let mut by_name: HashMap<&str, (usize, usize)> = HashMap::new();
    for (p, part) in parts.iter().enumerate() {
        for (i, f) in part.functions.iter().enumerate() {
            by_name.insert(f.code.as_str(), (p, i));
            by_name.insert(f.value.as_str(), (p, i));
        }
    }
    let mut kept: Vec<Vec<bool>> = parts.iter().map(|p| vec![false; p.functions.len()]).collect();
    let mut todo: Vec<(usize, usize)> = Vec::new();
    let reach = |text: &str, kept: &mut Vec<Vec<bool>>, todo: &mut Vec<(usize, usize)>| {
        for word in crate::js_trim::words(text) {
            if let Some(&(p, i)) = by_name.get(word) {
                if !kept[p][i] {
                    kept[p][i] = true;
                    todo.push((p, i));
                }
            }
        }
    };
    for part in parts {
        reach(&part.declarations, &mut kept, &mut todo);
        reach(&part.top, &mut kept, &mut todo);
    }
    while let Some((p, i)) = todo.pop() {
        let f = &parts[p].functions[i];
        reach(&f.make, &mut kept, &mut todo);
        reach(&f.body, &mut kept, &mut todo);
    }
    kept
}

/// Which of a part's `W_` places the code uses (as `W_tag[n]`).
fn used_wheres(code: &str, tag: &str, count: usize) -> Vec<bool> {
    let mut used = vec![false; count];
    let needle = format!("W_{tag}[");
    let mut from = 0;
    while let Some(at) = code[from..].find(&needle) {
        let start = from + at;
        from = start + needle.len();
        let before = code[..start].chars().next_back();
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$') {
            continue;
        }
        let digits: String = code[from..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<usize>() {
            if n < count {
                used[n] = true;
            }
        }
    }
    used
}

/// `source` with every line not in `keep` (counted from 1) left empty.
fn only_lines(source: &str, keep: &std::collections::BTreeSet<usize>) -> String {
    let mut out = String::with_capacity(source.len() / 4);
    for (i, line) in source.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if keep.contains(&(i + 1)) {
            out.push_str(line);
        }
    }
    out
}

/// A note that the lines after it come from no line of Rove (the runtime,
/// and the code that holds the program's parts together).
fn unmapped() -> String {
    format!("{MARK_START}-{MARK_END}\n")
}

/// Take the notes out of the marked JavaScript, and make the source map
/// from where they were. A line holding only notes is dropped; a note
/// counts from its own line if code follows it there, else from the next.
fn source_map(marked: &str, files: &[(&str, &str)], file: &str) -> (String, String) {
    let mut js = String::with_capacity(marked.len());
    let mut mappings = String::new();
    let mut at: Option<(usize, usize, usize)> = None;
    let mut last = (0i64, 0i64, 0i64);
    let mut first_line = true;
    let mut any = false;
    for line in marked.split_inclusive('\n') {
        let mut text = String::with_capacity(line.len());
        let mut rest = line;
        let mut had_mark = false;
        while let Some(start) = rest.find(MARK_START) {
            let Some(len) = rest[start..].find(MARK_END) else { break };
            text.push_str(&rest[..start]);
            let note: Vec<usize> = rest[start + 1..start + len].split(',').filter_map(|n| n.parse().ok()).collect();
            at = match note[..] {
                [f, l, c] => Some((f, l, c)),
                _ => None,
            };
            had_mark = true;
            rest = &rest[start + len + 1..];
        }
        text.push_str(rest);
        if had_mark && text.trim().is_empty() {
            continue;
        }
        if !first_line {
            mappings.push(';');
        }
        first_line = false;
        if let Some((f, l, c)) = at {
            let column = text.len() - text.trim_start().len();
            let now = (f as i64, l.saturating_sub(1) as i64, c.saturating_sub(1) as i64);
            for n in [column as i64, now.0 - last.0, now.1 - last.1, now.2 - last.2] {
                vlq(n, &mut mappings);
            }
            last = now;
            any = true;
        } else if any {
            // Says outright that this line has no Rove line, or tools
            // would lead it to the last one that had.
            vlq(0, &mut mappings);
        }
        js.push_str(&text);
    }
    let sources: Vec<String> = files.iter().map(|(name, _)| json_string(name)).collect();
    let contents: Vec<String> = files.iter().map(|(_, text)| json_string(text)).collect();
    let map = format!(
        "{{\"version\":3,\"file\":{},\"sources\":[{}],\"sourcesContent\":[{}],\"names\":[],\"mappings\":\"{mappings}\"}}\n",
        json_string(file),
        sources.join(","),
        contents.join(",")
    );
    (js, map)
}

/// A number as source-map base 64 VLQ.
fn vlq(n: i64, out: &mut String) {
    const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut v = if n < 0 { ((-n) << 1) | 1 } else { n << 1 } as u64;
    loop {
        let mut digit = (v & 31) as usize;
        v >>= 5;
        if v > 0 {
            digit |= 32;
        }
        out.push(DIGITS[digit] as char);
        if v == 0 {
            break;
        }
    }
}

/// A JSON string holding exactly this text.
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Remove one level of indent (four spaces) from each line.
fn dedent(text: &str) -> String {
    text.lines().map(|l| format!("{}\n", l.strip_prefix("    ").unwrap_or(l))).collect()
}

/// A JavaScript string literal holding exactly this text.
pub fn js_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A decimal as a JavaScript number that reads back exactly.
/// A whole number: a plain JavaScript number while it fits exactly, and
/// a BigInt past that (see "Numbers" at the top of rove.js).
fn js_whole(n: i64) -> String {
    const SAFE: i64 = (1 << 53) - 1;
    if (-SAFE..=SAFE).contains(&n) {
        if n < 0 { format!("({n})") } else { n.to_string() }
    } else if n < 0 {
        format!("({n}n)")
    } else {
        format!("{n}n")
    }
}

/// A number written in a setting's default, like "0" or "0.5".
fn js_number_text(number: &str) -> String {
    match number.parse::<i64>() {
        Ok(n) => js_whole(n),
        Err(_) => js_decimal(number.parse().unwrap_or(0.0)),
    }
}

/// A decimal: a plain number, or boxed when it's whole, like 2.0, so it
/// stays a decimal.
fn js_decimal(n: f64) -> String {
    if n.is_finite() && n.fract() == 0.0 {
        format!("rv_dec({})", js_number(n))
    } else {
        js_number(n)
    }
}

/// The same number without the box.
pub(crate) fn js_decimal_plain(n: f64) -> String {
    js_number(n)
}

fn js_number(n: f64) -> String {
    if n.is_nan() {
        "NaN".into()
    } else if n.is_infinite() {
        if n > 0.0 { "Infinity".into() } else { "-Infinity".into() }
    } else if n < 0.0 || (n == 0.0 && n.is_sign_negative()) {
        format!("({n:?})")
    } else {
        format!("{n:?}")
    }
}

fn default_value(spec: &SettingSpec, default: &str) -> String {
    match spec.kind {
        SettingKind::Number => js_number_text(default),
        SettingKind::Text => js_string(default.trim_matches('"')),
        _ => "null".to_string(),
    }
}

fn default_or<'s>(chosen: Option<&'s Chosen>, spec: &'s SettingSpec) -> &'s str {
    match chosen.map(|c| &c.value) {
        Some(Value::Default(Some(default))) => default,
        _ => spec.default.unwrap_or(""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vlq_numbers() {
        let mut out = String::new();
        for n in [0, 1, -1, 15, 16, -16, 1000] {
            vlq(n, &mut out);
            out.push(',');
        }
        assert_eq!(out, "A,C,D,e,gB,hB,w+B,");
    }

    #[test]
    fn notes_come_out_and_lead_back() {
        let marked = format!(
            "runtime();\n{}  {MARK_START}0,3,5{MARK_END}\n  a();\n  b();\n{}c();\n",
            unmapped(),
            unmapped()
        );
        let (js, map) = source_map(&marked, &[("app.rv", "x\ny\nz\n")], "app.js");
        assert_eq!(js, "runtime();\n  a();\n  b();\nc();\n");
        // Line 1 nothing; lines 2 and 3 from app.rv line 3 column 5; line 4
        // said outright to have none.
        assert!(map.contains("\"mappings\":\";EAEI;EAAA;A\""), "{map}");
        assert!(map.contains("\"sources\":[\"app.rv\"]"));
        assert!(map.contains("\"sourcesContent\":[\"x\\ny\\nz\\n\"]"));
    }
    fn top_fn(name: &str, body: &str) -> TopFunction {
        TopFunction {
            code: format!("fn_{name}"),
            value: format!("g_{name}"),
            make: format!("rv_closure(fn_{name}, \"{name}\", \"\", 0, 0)"),
            body: body.to_string(),
        }
    }

    #[test]
    fn keeps_only_reachable_functions() {
        let part = |tag: &str, top: &str, functions| Part {
            tag: tag.into(),
            file_id: 0,
            wheres: vec![],
            declarations: String::new(),
            functions,
            top: top.into(),
        };
        let parts = vec![
            part("", "    rv_print([fn_lib__a()]);\n", vec![]),
            part(
                "lib__",
                "",
                vec![
                    top_fn("lib__a", "function fn_lib__a() { return g_lib__b; }"),
                    top_fn("lib__b", "function fn_lib__b() { return 1; }"),
                    top_fn("lib__c", "function fn_lib__c() { return fn_lib__a(); }"),
                ],
            ),
        ];
        assert_eq!(reached_functions(&parts), vec![vec![], vec![true, true, false]]);
    }

    #[test]
    fn finds_used_places_and_keeps_their_lines() {
        let code = "f(W_[2]); g(W_lib__[0], XW_[1]);";
        assert_eq!(used_wheres(code, "", 3), vec![false, false, true]);
        assert_eq!(used_wheres(code, "lib__", 2), vec![true, false]);
        let keep = [2, 4].into_iter().collect();
        assert_eq!(only_lines("a\nb\nc\nd\ne", &keep), "\nb\n\nd\n");
    }
}
