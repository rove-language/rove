//! The translator: turns a checked Rove program into one C file.
//!
//! The C file is the runtime from `rove-library` followed by the program.
//! Every Rove value is an `RV` (see the runtime), every Rove function
//! becomes a C function, and every built-in call becomes a direct call into
//! the runtime with its settings already worked out. A tag like
//! `<order: high_first>` turns into a plain `1` argument: it costs nothing
//! while the program runs.
//!
//! How names become C:
//!
//! - A `let`/`var` at the top of the file is a C global, `g_name`.
//! - A function at the top of the file is a C function, `fn_name`, plus a
//!   global `g_name` holding it as a value. Calls to it by name go straight
//!   to the C function.
//! - Anything else is a C local, `v_name_N`, unless a function written
//!   inside captures it; then it lives in a heap cell, `c_name_N`, and the
//!   inner function gets a pointer to it (see [`captures`]).
//!
//! The translator expects a program that passed the checker; it doesn't
//! report mistakes itself.

mod c;
mod captures;
pub mod cpp;
mod js;

pub use js::{js_string, translate_all_js, Problem as JsProblem};

use std::collections::HashMap;

use rove_checker::{key, Callee, Checked, Key, Kind, SettingInfo, TypeInfo};
use rove_library::catalog::{DICT_METHODS, LIST_METHODS, TEXT_METHODS};
use rove_library::{SettingKind, SettingSpec, FORMAT_SETTINGS, RUNTIME_C};
use rove_reader::ast::*;
use rove_reader::Span;
use rove_settings::{Chosen, Resolved, Value};

use c::Code;
use captures::{settings_decl, Captures, DeclId, FnId};

/// One .rv file to translate: the program itself, or a library it uses.
pub struct Unit<'a> {
    pub program: &'a Program,
    pub checked: &'a Checked,
    pub resolved: &'a Resolved,
    pub filename: String,
    pub source: &'a str,
    /// The library's name, or "" for the program itself.
    pub module: String,
    /// The libraries written in Rove this file uses, and their place in the
    /// list of units.
    pub uses: HashMap<String, usize>,
}

/// Translate a single-file program into C. `filename` and `source` are
/// used in the reports the program prints if it stops with an error.
pub fn translate(
    program: &Program,
    checked: &Checked,
    resolved: &Resolved,
    filename: &str,
    source: &str,
) -> String {
    translate_all(&[Unit {
        program,
        checked,
        resolved,
        filename: filename.to_string(),
        source,
        module: String::new(),
        uses: HashMap::new(),
    }])
}

/// Translate a program and its libraries into one C file. `units` are in
/// the order their top-level code runs: every library before the files
/// that use it, and the program itself last.
pub fn translate_all(units: &[Unit]) -> String {
    // Each file's C names start with its own tag, so they never clash.
    // Two libraries in different folders can share a name, so a number is
    // added when a tag is taken.
    let mut tags: Vec<String> = Vec::new();
    for u in units {
        let tag = if u.module.is_empty() {
            String::new()
        } else {
            let base = c::ident(&u.module);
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
    let mut parts = Vec::new();
    for (file_id, unit) in units.iter().enumerate() {
        let captures = captures::find(unit.program, unit.resolved);
        let builtin_uses = unit
            .program
            .statements
            .iter()
            .filter_map(|s| match &s.kind {
                StmtKind::Use { module } if !unit.uses.contains_key(&module.text) => {
                    Some(module.text.clone())
                }
                _ => None,
            })
            .collect();
        let mut gen = Gen {
            checked: unit.checked,
            resolved: unit.resolved,
            captures: &captures,
            tag: tags[file_id].clone(),
            tags: tags.clone(),
            file_id,
            filename: unit.filename.clone(),
            uses: unit.uses.clone(),
            builtin_uses,
            literals: Vec::new(),
            literal_index: HashMap::new(),
            globals: Vec::new(),
            builtin_values: Vec::new(),
            prototypes: Vec::new(),
            functions: Vec::new(),
            type_forward: Vec::new(),
            type_defs: Vec::new(),
            scopes: Vec::new(),
            bindings: HashMap::new(),
            contexts: vec![Context { captures: Vec::new(), section: None }],
            counter: 0,
        };
        let chunks = gen.top_block(&unit.program.statements);
        parts.push(gen.finish(chunks));
    }
    assemble(units, &tags, parts)
}

/// One file's share of the C program.
struct Part {
    /// `#include` lines and declarations for the C functions it calls.
    c_lines: String,
    declarations: String,
    prototypes: String,
    functions: String,
    /// Sets up its text and globals.
    start: String,
    /// Its top-level code, cut into pieces: C compilers slow right down on
    /// one very long function.
    chunks: Vec<String>,
    /// `use cpp` headers, and the C++ bridge function for each `cpp fn`.
    cpp_headers: Vec<String>,
    cpp_bridges: String,
}

/// About how many lines of C go in each piece of top-level code.
const CHUNK_LINES: usize = 400;

/// A library, as seen from the file that uses it.
#[derive(Clone, Copy)]
enum Module {
    Builtin(&'static rove_library::BuiltinModule),
    Rove(usize),
}

/// Where a name's value lives in C.
#[derive(Debug, Clone)]
enum Storage {
    /// A C global (top-level `let`/`var`).
    Global(String),
    /// A C local.
    Local(String),
    /// A heap cell, pointed to by this C local.
    Cell(String),
    /// A top-level function: the C function, and the global holding it.
    TopFn { code: String, value: String },
    /// A function's `settings`: the C array, and a cell holding them as a
    /// list if an inner function captures them.
    Settings { owner: Key, cell: Option<String> },
}

#[derive(Debug, Clone)]
struct Binding {
    name: String,
    /// How many functions deep it was declared (0 is the top of the file).
    depth: usize,
    storage: Storage,
}

/// The function being written.
struct Context {
    /// The cells it was handed, in the order `self->cells` holds them.
    captures: Vec<DeclId>,
    /// For a named section: the C name of its timing record.
    section: Option<String>,
}

struct Gen<'a> {
    checked: &'a Checked,
    resolved: &'a Resolved,
    captures: &'a Captures,
    /// Put in front of this file's C names: "" for the program, "robot__"
    /// for the robot library.
    tag: String,
    /// Every file's tag, by its place in the list.
    tags: Vec<String>,
    file_id: usize,
    /// The file's name, as reports show it.
    filename: String,
    uses: HashMap<String, usize>,
    /// Libraries that come with Rove, like math, that this file uses.
    builtin_uses: Vec<String>,
    /// Text literals, made once when the program starts.
    literals: Vec<String>,
    literal_index: HashMap<String, usize>,
    globals: Vec<String>,
    /// Built-ins used as values, like `map(xs, text)`.
    builtin_values: Vec<(String, String)>,
    prototypes: Vec<String>,
    functions: Vec<String>,
    /// The C for each `type`: forward declarations, then definitions.
    type_forward: Vec<String>,
    type_defs: Vec<String>,
    scopes: Vec<HashMap<String, DeclId>>,
    bindings: HashMap<DeclId, Binding>,
    contexts: Vec<Context>,
    counter: usize,
}

/// A C expression, and how careful we must be about when it's worked out.
struct CExpr {
    code: String,
    /// A constant: can be worked out at any time.
    constant: bool,
    /// Reads a variable or is a constant: does nothing else.
    simple: bool,
}

impl CExpr {
    fn constant(code: impl Into<String>) -> CExpr {
        CExpr { code: code.into(), constant: true, simple: true }
    }

    fn simple(code: impl Into<String>) -> CExpr {
        CExpr { code: code.into(), constant: false, simple: true }
    }

    fn complex(code: impl Into<String>) -> CExpr {
        CExpr { code: code.into(), constant: false, simple: false }
    }
}

impl<'a> Gen<'a> {
    /// `RW(file, line, col, len)`: where an error should point.
    fn rw(&self, span: Span) -> String {
        self.rw_len(span, span.len)
    }

    fn rw_len(&self, span: Span, len: usize) -> String {
        format!("RW({}, {}, {}, {len})", self.file_id, span.line, span.col)
    }

    fn depth(&self) -> usize {
        self.contexts.len() - 1
    }

    fn fresh(&mut self, stem: &str) -> String {
        self.counter += 1;
        format!("{stem}{}{}", self.tag, self.counter)
    }

    fn literal(&mut self, text: &str) -> String {
        let index = match self.literal_index.get(text) {
            Some(&i) => i,
            None => {
                self.literals.push(text.to_string());
                self.literal_index.insert(text.to_string(), self.literals.len() - 1);
                self.literals.len() - 1
            }
        };
        format!("L{}[{index}]", self.tag)
    }

    // ---- Names ----

    fn bind(&mut self, name: &str, decl: DeclId, storage: Storage) {
        let depth = self.depth();
        self.bindings.insert(decl, Binding { name: name.to_string(), depth, storage });
        self.scopes.last_mut().unwrap().insert(name.to_string(), decl);
    }

    fn lookup(&self, name: &str) -> Option<DeclId> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name)).copied()
    }

    /// The C lvalue for a declaration, as seen from the current function.
    fn place(&self, decl: DeclId) -> String {
        let binding = &self.bindings[&decl];
        match &binding.storage {
            Storage::Global(g) => g.clone(),
            Storage::TopFn { value, .. } => value.clone(),
            _ if binding.depth < self.depth() => {
                let index = self.capture_index(decl);
                format!("(*self->cells[{index}])")
            }
            Storage::Local(c) => c.clone(),
            Storage::Cell(c) => format!("(*{c})"),
            Storage::Settings { .. } => unreachable!("settings are read with a field, like settings.style"),
        }
    }

    fn capture_index(&self, decl: DeclId) -> usize {
        let context = self.contexts.last().unwrap();
        context.captures.iter().position(|d| *d == decl).unwrap_or_else(|| {
            panic!("translator bug: {} is used here but wasn't captured", self.bindings[&decl].name)
        })
    }

    /// Reading a name. Values that may not have been made yet (a global read
    /// from inside a function, or a captured variable) are checked.
    fn read_name(&mut self, name: &str, span: Span) -> CExpr {
        let Some(decl) = self.lookup(name) else {
            return CExpr::constant(self.builtin_value(name));
        };
        let place = self.place(decl);
        let binding = &self.bindings[&decl];
        let may_be_unset = match &binding.storage {
            Storage::Global(_) => self.depth() > 0,
            Storage::TopFn { .. } => false,
            _ => binding.depth < self.depth(),
        };
        let read = if may_be_unset {
            format!("rv_read({place}, {}, {})", c::string(name), self.rw(span))
        } else {
            place
        };
        if self.captures.appended.contains(&decl) {
            // Text that grows in place must not grow under anyone else.
            CExpr::simple(format!("rv_shared({read})"))
        } else {
            CExpr::simple(read)
        }
    }

    fn builtin_value(&mut self, name: &str) -> String {
        let b = rove_library::builtin(name)
            .unwrap_or_else(|| panic!("translator bug: \"{name}\" isn't a name or a built-in"));
        let var = format!("B_{}{}", self.tag, b.name);
        if !self.builtin_values.iter().any(|(v, _)| *v == var) {
            let max = b.max_args().map_or(-1, |m| m as i64);
            let init = format!(
                "rv_builtin(rvb_{}, {}, {}, {max}, {})",
                b.name,
                c::string(b.name),
                c::string(&b.param_names()),
                b.required_args()
            );
            self.builtin_values.push((var.clone(), init));
        }
        var
    }

    /// The pointer to a captured variable's cell, as seen from here, to hand
    /// to a function being made here.
    fn cell_pointer(&self, decl: DeclId) -> String {
        let binding = &self.bindings[&decl];
        if binding.depth < self.depth() {
            return format!("self->cells[{}]", self.capture_index(decl));
        }
        match &binding.storage {
            Storage::Cell(c) => c.clone(),
            Storage::Settings { cell: Some(c), .. } => c.clone(),
            other => panic!("translator bug: {} is captured but stored as {other:?}", binding.name),
        }
    }

    // ---- Blocks ----

    /// The file's top-level code, as pieces that run one after another.
    /// Top-level names are C globals and each statement keeps its own C
    /// locals inside braces, so the code can be cut between statements.
    fn top_block(&mut self, statements: &[Stmt]) -> Vec<String> {
        let mut chunks = Vec::new();
        let mut out = Code { indent: 1, ..Code::default() };
        self.scopes.push(HashMap::new());
        let mut functions = Vec::new();
        for stmt in statements {
            if let StmtKind::Function(function) = &stmt.kind {
                let id = c::ident(&function.name.text);
                let tag = &self.tag;
                let storage = Storage::TopFn { code: format!("fn_{tag}{id}"), value: format!("g_{tag}{id}") };
                self.globals.push(format!("static RV g_{tag}{id};"));
                self.bind(&function.name.text, key(function.name.span), storage);
                functions.push(function);
            }
        }
        for function in &functions {
            let id = c::ident(&function.name.text);
            let tag = self.tag.clone();
            let make = self.make_function_value(function, &format!("fn_{tag}{id}"), key(function.name.span));
            out.line(format!("g_{tag}{id} = {make};"));
        }
        for stmt in statements {
            self.statement(stmt, &mut out);
            if out.text.matches('\n').count() >= CHUNK_LINES {
                chunks.push(std::mem::take(&mut out.text));
            }
        }
        if !out.text.is_empty() {
            chunks.push(out.text);
        }
        for function in functions {
            let id = c::ident(&function.name.text);
            self.function(function, format!("fn_{}{id}", self.tag));
        }
        for stmt in statements {
            if let StmtKind::Type(decl) = &stmt.kind {
                self.type_decl(decl);
            }
        }
        self.scopes.pop();
        chunks
    }

    /// A `type`: its description for the runtime, and the function that
    /// fills in defaults for fields that weren't given.
    fn type_decl(&mut self, decl: &TypeDecl) {
        let id = format!("{}{}", self.tag, c::ident(&decl.name.text));
        let n = decl.fields.len();
        self.type_forward.push(format!("static RvType T_{id};"));
        let names: Vec<String> = decl.fields.iter().map(|f| c::string(&f.name.text)).collect();
        let kinds: Vec<String> = decl
            .fields
            .iter()
            .map(|f| match f.kind.as_ref().map(|k| k.text.as_str()) {
                Some("number") => "{RVK_NUMBER, NULL}".to_string(),
                Some("text") => "{RVK_TEXT, NULL}".to_string(),
                Some("bool") => "{RVK_BOOL, NULL}".to_string(),
                Some("list") => "{RVK_LIST, NULL}".to_string(),
                Some("dict") => "{RVK_DICT, NULL}".to_string(),
                Some("function") => "{RVK_FUNCTION, NULL}".to_string(),
                Some("any") | None => "{RVK_ANY, NULL}".to_string(),
                Some(other) => format!("{{RVK_TYPE, &T_{}{}}}", self.tag, c::ident(other)),
            })
            .collect();
        let described = rove_checker::described(&decl.name.text);
        self.type_defs.push(format!(
            "static const char *const TF_{id}[] = {{{}}};\nstatic const RvFieldKind TK_{id}[] = {{{}}};\n\
             static RvType T_{id} = {{{}, {}, {n}, TF_{id}, TK_{id}}};",
            if n == 0 { "NULL".into() } else { names.join(", ") },
            if n == 0 { "{RVK_ANY, NULL}".into() } else { kinds.join(", ") },
            c::string(&decl.name.text),
            c::string(&described),
        ));
        let mut body = Code { indent: 1, ..Code::default() };
        body.line(format!("RV f[{}];", n.max(1)));
        // A default can use the fields above it.
        self.scopes.push(HashMap::new());
        for (i, field) in decl.fields.iter().enumerate() {
            let default = match &field.default {
                Some(default) => self.expr(default).code,
                None => "rv_nothing()".into(),
            };
            body.line(format!("f[{i}] = argv[{i}].kind == RV_UNSET ? {default} : argv[{i}];"));
            let decl_id = key(field.name.span);
            if self.captures.captured.contains(&decl_id) {
                let cell = self.fresh("c_field_");
                body.line(format!("RV *{cell} = rv_cell(f[{i}]);"));
                self.bind(&field.name.text, decl_id, Storage::Cell(cell));
            } else {
                self.bind(&field.name.text, decl_id, Storage::Local(format!("f[{i}]")));
            }
        }
        self.scopes.pop();
        body.line(format!("return rv_record_new(&T_{id}, f, w);"));
        let signature = format!("static RV make_{id}(RV *argv, RvWhere w)");
        self.prototypes.push(format!("{signature};"));
        self.functions.push(format!("/* type {} */\n{signature} {{\n{}}}\n", decl.name.text, body.text));
    }

    /// A block in a new scope. `setup` declares names first (a loop's variable).
    fn block(&mut self, statements: &[Stmt], out: &mut Code, setup: impl FnOnce(&mut Self, &mut Code)) {
        self.scopes.push(HashMap::new());
        setup(self, out);
        self.block_in_scope(statements, out);
        self.scopes.pop();
    }

    fn block_in_scope(&mut self, statements: &[Stmt], out: &mut Code) {
        // Captured variables get their cells first, so functions made in this
        // block can hold on to them even if they're given values later.
        let mut early: HashMap<DeclId, String> = HashMap::new();
        for stmt in statements {
            if let StmtKind::Let { name, .. } = &stmt.kind {
                let decl = key(name.span);
                if self.captures.captured.contains(&decl) {
                    let cell = self.fresh(&format!("c_{}_", c::ident(&name.text)));
                    out.line(format!("RV *{cell} = rv_cell(rv_unset());"));
                    let depth = self.depth();
                    self.bindings.insert(
                        decl,
                        Binding { name: name.text.clone(), depth, storage: Storage::Cell(cell.clone()) },
                    );
                    early.insert(decl, cell);
                }
            }
        }

        // Functions can be called above where they're written.
        let mut functions = Vec::new();
        for stmt in statements {
            if let StmtKind::Function(function) = &stmt.kind {
                let decl = key(function.name.span);
                let id = c::ident(&function.name.text);
                let storage = if self.captures.captured.contains(&decl) {
                    let cell = self.fresh(&format!("c_{id}_"));
                    out.line(format!("RV *{cell} = rv_cell(rv_unset());"));
                    Storage::Cell(cell)
                } else {
                    let local = self.fresh(&format!("v_{id}_"));
                    out.line(format!("RV {local};"));
                    Storage::Local(local)
                };
                self.bind(&function.name.text, decl, storage);
                let code = self.fresh(&format!("fn_{id}_"));
                functions.push((function, code));
            }
        }
        for (function, code) in &functions {
            let make = self.make_function_value(function, code, key(function.name.span));
            let place = self.place(key(function.name.span));
            out.line(format!("{place} = {make};"));
        }

        for stmt in statements {
            self.statement_with(stmt, out, &early);
        }
        for (function, code) in functions {
            self.function(function, code);
        }
    }

    fn statement(&mut self, stmt: &Stmt, out: &mut Code) {
        self.statement_with(stmt, out, &HashMap::new());
    }

    fn statement_with(&mut self, stmt: &Stmt, out: &mut Code, early: &HashMap<DeclId, String>) {
        match &stmt.kind {
            StmtKind::Let { name, value, can_change } => {
                // A value that might also be held somewhere else: read from
                // a name, or given back by a call (`sort(xs)` gives back xs).
                // Only values made right here are certainly new.
                let shared = !certainly_new(value);
                // A list or dictionary written out here is new, but what's
                // inside it may be held elsewhere.
                let literal = matches!(value.kind, ExprKind::List(_) | ExprKind::Dict(_));
                let mut value = if literal { self.container(value, !*can_change) } else { self.expr(value) };
                if *can_change && literal {
                    // var of [a_let_list]: the let parts become copies that can change.
                    value.code = format!("rv_unlock_parts({})", value.code);
                } else if !*can_change && literal {
                    // Its parts are already copies where needed.
                    value.code = format!("rv_lock({})", value.code);
                } else if !*can_change {
                    // A list that may be held elsewhere, or holds lists that
                    // are, is copied, so the other holder can still change
                    // it; a new value is locked as it is.
                    let lock = if shared { "rv_snapshot" } else { "rv_lock" };
                    value.code = format!("{lock}({})", value.code);
                } else if shared {
                    // var of a let list: a copy that can change.
                    value.code = format!("rv_unlocked({})", value.code);
                }
                let decl = key(name.span);
                if self.scopes.len() == 1 && self.depth() == 0 {
                    let global = format!("g_{}{}", self.tag, c::ident(&name.text));
                    self.globals.push(format!("static RV {global};"));
                    out.line(format!("{global} = {};", value.code));
                    self.bind(&name.text, decl, Storage::Global(global));
                } else if let Some(cell) = early.get(&decl) {
                    out.line(format!("*{cell} = {};", value.code));
                    self.bind(&name.text, decl, Storage::Cell(cell.clone()));
                } else {
                    let local = self.fresh(&format!("v_{}_", c::ident(&name.text)));
                    out.line(format!("RV {local} = {};", value.code));
                    self.bind(&name.text, decl, Storage::Local(local));
                }
            }
            StmtKind::Assign { target, op, value } => self.assign(target, *op, value, out),
            StmtKind::If { condition, body, else_body } => {
                let condition = self.expr(condition);
                out.open(format!("if (rv_truthy({})) {{", condition.code));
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
                // The condition is worked out inside the loop, so it can use
                // statement expressions freely.
                out.open("for (;;) {");
                let condition = self.expr(condition);
                out.line(format!("if (!rv_truthy({})) break;", condition.code));
                self.block(body, out, |_, _| {});
                out.close("}");
            }
            StmtKind::For { name, items, body } => self.for_loop(name, items, body, out),
            StmtKind::Match { subject, arms } => self.match_statement(subject, arms, stmt.span, out),
            StmtKind::Section { .. } => unreachable!("sections are lowered to functions first"),
            StmtKind::Test { name, body } => {
                // Only under `rove test`; a failed expect jumps back here.
                out.open(format!("if (rv_testing && rv_test_begin({})) {{", c::string(name)));
                out.open("if (setjmp(rv_test_jump) == 0) {");
                self.block(body, out, |_, _| {});
                out.line("rv_test_pass();");
                out.close("}");
                out.close("}");
            }
            StmtKind::Expect { condition } => self.expect(condition, stmt.span, out),
            StmtKind::Type(_) => {}     // described once, at the top of the file
            StmtKind::Function(_) => {} // made at the top of its block
            StmtKind::Return { value } => {
                let value = match value {
                    Some(value) => self.expr(value).code,
                    None => "rv_nothing()".into(),
                };
                out.line(format!("{{ RV _r = {value}; {} return _r; }}", self.leave()));
            }
            StmtKind::Use { .. } => {} // libraries start before the file that uses them
            StmtKind::UseC { .. } | StmtKind::CFunction(_) => {} // written at the top of the C file
            StmtKind::Break => out.line("break;"),
            StmtKind::Continue => out.line("continue;"),
            StmtKind::Using { body, .. } => {
                // The resolver already applied it to every call it covers.
                if let Some(body) = body {
                    out.open("{");
                    self.block(body, out, |_, _| {});
                    out.close("}");
                }
            }
            StmtKind::Expr(expr) => {
                let expr = self.expr(expr);
                out.line(format!("(void)({});", expr.code));
            }
        }
    }

    fn assign(&mut self, target: &Expr, op: AssignOp, value: &Expr, out: &mut Code) {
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
                    out.line(format!("{place} = {};", value.code));
                } else if op == AssignOp::Add {
                    out.open("{");
                    out.line(format!("RV _v = {};", value.code));
                    out.line(format!("rv_add_to(&{place}, _v, {w});"));
                    out.close("}");
                } else {
                    out.open("{");
                    out.line(format!("RV _v = {};", value.code));
                    out.line(format!("{place} = {};", combine(&place, "_v")));
                    out.close("}");
                }
            }
            ExprKind::Index { target: items, index } => {
                out.open("{");
                out.line(format!("RV _v = {};", value.code));
                let items = self.expr(items);
                out.line(format!("RV _items = {};", items.code));
                let index = self.expr(index);
                out.line(format!("RV _at = {};", index.code));
                let current = format!("rv_index(_items, _at, {})", self.rw(target.span));
                out.line(format!(
                    "rv_set_index(_items, _at, {}, {});",
                    combine(&current, "_v"),
                    self.rw(target.span)
                ));
                out.close("}");
            }
            ExprKind::Field { target: record, name } => {
                out.open("{");
                out.line(format!("RV _v = {};", value.code));
                let record = self.expr(record);
                out.line(format!("RV _rec = {};", record.code));
                let field = c::string(&name.text);
                let w = self.rw(name.span);
                let current = format!("rv_get_field(_rec, {field}, {w})");
                out.line(format!("rv_set_field(_rec, {field}, {}, {w});", combine(&current, "_v")));
                out.close("}");
            }
            _ => unreachable!("the checker only allows names, positions and fields on the left of ="),
        }
    }

    /// Each case is tried in turn; the first that fits (and whose `if`
    /// holds) runs, then the match is over.
    fn match_statement(&mut self, subject: &Expr, arms: &[MatchArm], span: Span, out: &mut Code) {
        let value = self.expr(subject);
        let subj = self.fresh("_m");
        let done = self.fresh("match_done");
        out.open("{");
        out.line(format!("RV {subj} = {};", value.code));
        for arm in arms {
            let mut binds = Vec::new();
            let test = self.pattern_test(&arm.pattern, &subj, &mut binds);
            out.open(format!("if ({test}) {{"));
            self.scopes.push(HashMap::new());
            for (name, code) in binds {
                let decl = key(name.span);
                let id = c::ident(&name.text);
                if self.captures.captured.contains(&decl) {
                    let cell = self.fresh(&format!("c_{id}_"));
                    out.line(format!("RV *{cell} = rv_cell({code});"));
                    self.bind(&name.text, decl, Storage::Cell(cell));
                } else {
                    let local = self.fresh(&format!("v_{id}_"));
                    out.line(format!("RV {local} = {code};"));
                    self.bind(&name.text, decl, Storage::Local(local));
                }
            }
            let guard = arm.guard.as_ref().map(|g| self.expr(g).code);
            if let Some(guard) = &guard {
                out.open(format!("if (rv_truthy({guard})) {{"));
            }
            self.block_in_scope(&arm.body, out);
            out.line(format!("goto {done};"));
            if guard.is_some() {
                out.close("}");
            }
            self.scopes.pop();
            out.close("}");
        }
        let w = self.rw_len(span, 5);
        out.line(format!("rv_no_match({subj}, {w});"));
        out.close("}");
        out.line(format!("{done}:;"));
    }

    /// The C test for whether `pattern` fits the value in `at`, and the
    /// names it holds values in, with the C for each value.
    fn pattern_test<'p>(
        &mut self,
        pattern: &'p Pattern,
        at: &str,
        binds: &mut Vec<(&'p Name, String)>,
    ) -> String {
        match &pattern.kind {
            PatternKind::Anything => "1".into(),
            PatternKind::Bind(name) => {
                binds.push((name, at.to_string()));
                "1".into()
            }
            PatternKind::Value(value) => format!("rv_equal({at}, {})", self.expr(value).code),
            PatternKind::Range(low, high) => {
                format!("rv_in_range({at}, {}, {})", self.expr(low).code, self.expr(high).code)
            }
            PatternKind::List { items, rest } => {
                let n = items.len();
                let size = if rest.is_some() { format!(">= {n}") } else { format!("== {n}") };
                let mut tests = vec![format!("{at}.kind == RV_LIST"), format!("{at}.as.l->len {size}")];
                for (i, item) in items.iter().enumerate() {
                    tests.push(self.pattern_test(item, &format!("{at}.as.l->items[{i}]"), binds));
                }
                if let Some(Some(name)) = rest {
                    binds.push((name, format!("rv_list_rest({at}, {n})")));
                }
                format!("({})", tests.join(" && "))
            }
            PatternKind::Record { type_name, fields, .. }
                if !self.checked.patterns.contains_key(&key(pattern.span)) =>
            {
                // ok(v) or err(e): a result, and the pattern for what it holds.
                let ok = type_name.text == "ok";
                let inner = self.pattern_test(&fields[0].1, &format!("{at}.as.res->value"), binds);
                format!("(rv_is_result({at}, {}) && {inner})", u8::from(ok))
            }
            PatternKind::Record { fields, .. } => {
                let callee = self.checked.patterns[&key(pattern.span)].clone();
                let (c_type, info) = self.type_c_name(&callee);
                let mut tests = vec![format!("rv_is_type({at}, &{c_type})")];
                for (field, inner) in fields {
                    let i = info.fields.iter().position(|f| f.name == field.text).expect("checked");
                    tests.push(self.pattern_test(inner, &format!("{at}.as.r->fields[{i}]"), binds));
                }
                format!("({})", tests.join(" && "))
            }
            PatternKind::Either(options) => {
                let tests: Vec<String> = options.iter().map(|o| self.pattern_test(o, at, binds)).collect();
                format!("({})", tests.join(" || "))
            }
        }
    }

    /// The C name of a type's description, and what the checker knows of it.
    fn type_c_name(&self, callee: &Callee) -> (String, TypeInfo) {
        let info = self.checked.type_info(callee).expect("checked").clone();
        let c_name = match callee {
            Callee::Type(_) => format!("T_{}{}", self.tag, c::ident(&info.name)),
            Callee::ModuleType { unit, name } => format!("T_{}{}", self.tags[*unit], c::ident(name)),
            _ => unreachable!(),
        };
        (c_name, info)
    }

    fn for_loop(&mut self, name: &Name, items: &Expr, body: &[Stmt], out: &mut Code) {
        let decl = key(name.span);
        let captured = self.captures.captured.contains(&decl);
        let id = c::ident(&name.text);
        let bind_item = |gen: &mut Self, out: &mut Code, item: &str| {
            if captured {
                let cell = gen.fresh(&format!("c_{id}_"));
                out.line(format!("RV *{cell} = rv_cell({item});"));
                gen.bind(&name.text, decl, Storage::Cell(cell));
            } else {
                let local = gen.fresh(&format!("v_{id}_"));
                out.line(format!("RV {local} = {item};"));
                gen.bind(&name.text, decl, Storage::Local(local));
            }
        };

        out.open("{");
        if let ExprKind::Range { start, end } = &items.kind {
            // Count without making a list.
            let start = self.expr(start);
            out.line(format!("RV _start = {};", start.code));
            let end = self.expr(end);
            out.line("int64_t _k, _step;");
            out.line(format!(
                "uint64_t _n = rv_range_count(_start, {}, {}, &_k, &_step);",
                end.code,
                self.rw_len(items.span, 3)
            ));
            out.open("for (; _n > 0; _n--, _k = (int64_t)((uint64_t)_k + (uint64_t)_step)) {");
            self.block(body, out, |gen, out| bind_item(gen, out, "rv_whole(_k)"));
        } else {
            let items_code = self.expr(items);
            let list = self.fresh("_list");
            let i = self.fresh("_i");
            out.line(format!("RvList *{list} = rv_iterate({}, {});", items_code.code, self.rw(items.span)));
            out.open(format!("for (int64_t {i} = 0; {i} < {list}->len; {i}++) {{"));
            let item = format!("{list}->items[{i}]");
            self.block(body, out, |gen, out| bind_item(gen, out, &item));
        }
        out.close("}");
        out.close("}");
    }

    // ---- Functions ----

    /// The C expression that makes a function value: the code, plus the
    /// cells it captures.
    fn make_function_value(&mut self, function: &Function, code: &str, id: FnId) -> String {
        let params: Vec<&str> = function.params.iter().map(|p| p.name.text.as_str()).collect();
        let required = function.params.iter().filter(|p| p.default.is_none()).count();
        self.closure(code, &function.name.text, &params, required, id)
    }

    fn closure(&mut self, code: &str, name: &str, params: &[&str], required: usize, id: FnId) -> String {
        let cells: Vec<String> = self.captures.of(id).iter().map(|decl| self.cell_pointer(*decl)).collect();
        let cells_code =
            if cells.is_empty() { "NULL".to_string() } else { format!("(RV *[]){{{}}}", cells.join(", ")) };
        format!(
            "rv_closure({code}, {}, {}, {}, {required}, {}, {cells_code})",
            c::string(name),
            c::string(&params.join(", ")),
            params.len(),
            cells.len()
        )
    }

    fn function(&mut self, function: &Function, code: String) {
        let id = key(function.name.span);
        let section = function.name.text.starts_with('<').then(|| {
            let record = self.fresh("SEC_");
            self.type_defs.push(format!(
                "static RvSection {record} = {{{}, {}, {}, 0, 0, 0, 0, false, NULL}};",
                c::string(&function.name.text),
                self.file_id,
                function.name.span.line
            ));
            record
        });
        self.contexts.push(Context { captures: self.captures.of(id).to_vec(), section: section.clone() });
        self.scopes.push(HashMap::new());
        let mut body = Code { indent: 1, ..Code::default() };
        body.line("(void)self; (void)argc; (void)argv; (void)settings;");
        body.line(format!("rv_enter({}, {});", self.rw(function.name.span), c::string(&function.name.text)));
        if let Some(record) = &section {
            body.line(format!("rv_section_enter(&{record});"));
        }
        self.params(&function.params, &mut body);

        if !function.settings.is_empty() {
            let defaults: Vec<String> = function
                .settings
                .iter()
                .map(|s| match &s.kind {
                    DeclaredKind::Choice { default, .. } => self.literal(&default.text),
                    DeclaredKind::Number { default } => self.expr(default).code,
                    DeclaredKind::Text { default } => self.literal(default),
                })
                .collect();
            body.line(format!("const RV *S = settings ? settings : (RV[]){{{}}};", defaults.join(", ")));
            let decl = settings_decl(function);
            let cell = if self.captures.captured.contains(&decl) {
                let cell = self.fresh("c_settings_");
                body.line(format!("RV *{cell} = rv_cell(rv_list_of({}, S));", function.settings.len()));
                Some(cell)
            } else {
                None
            };
            self.bind("settings", decl, Storage::Settings { owner: id, cell });
        }

        self.block_in_scope(&function.body, &mut body);
        body.line(self.leave());
        body.line("return rv_nothing();");
        self.scopes.pop();
        self.contexts.pop();
        self.emit_function(&code, &function.name.text, body);
    }

    fn params(&mut self, params: &[Param], out: &mut Code) {
        for (i, param) in params.iter().enumerate() {
            let value = match &param.default {
                Some(default) => {
                    let default = self.expr(default);
                    format!("argc > {i} ? argv[{i}] : {}", default.code)
                }
                None => format!("argv[{i}]"),
            };
            let decl = key(param.name.span);
            let id = c::ident(&param.name.text);
            if self.captures.captured.contains(&decl) {
                let cell = self.fresh(&format!("c_{id}_"));
                out.line(format!("RV *{cell} = rv_cell({value});"));
                self.bind(&param.name.text, decl, Storage::Cell(cell));
            } else {
                let local = self.fresh(&format!("v_{id}_"));
                out.line(format!("RV {local} = {value};"));
                self.bind(&param.name.text, decl, Storage::Local(local));
            }
        }
    }

    /// `expect condition`. For a comparison, a failure shows both sides.
    fn expect(&mut self, condition: &Expr, span: Span, out: &mut Code) {
        let shown = rove_reader::show::show_expr(condition);
        let shown = shown.strip_prefix('(').and_then(|t| t.strip_suffix(')')).unwrap_or(&shown).to_string();
        let w = self.rw_len(span, 6);
        let comparison = matches!(
            &condition.kind,
            ExprKind::Binary {
                op: BinaryOp::Equal
                    | BinaryOp::NotEqual
                    | BinaryOp::Less
                    | BinaryOp::LessOrEqual
                    | BinaryOp::Greater
                    | BinaryOp::GreaterOrEqual,
                ..
            }
        );
        out.open("{");
        if let (true, ExprKind::Binary { op, left, right }) = (comparison, &condition.kind) {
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
            out.line(format!("RV _l = {};", left_code.code));
            let right_code = self.expr(right);
            out.line(format!("RV _r = {};", right_code.code));
            // A value written out explains itself; anything else is shown.
            let side = |e: &Expr| {
                let plain = matches!(
                    &e.kind,
                    ExprKind::Whole(_)
                        | ExprKind::Decimal(_)
                        | ExprKind::Text(_)
                        | ExprKind::Bool(_)
                        | ExprKind::Nothing
                ) || matches!(&e.kind, ExprKind::Unary { op: UnaryOp::Negative, operand } if matches!(operand.kind, ExprKind::Whole(_) | ExprKind::Decimal(_)));
                if plain {
                    "NULL".to_string()
                } else {
                    c::string(&rove_reader::show::show_expr(e))
                }
            };
            out.line(format!(
                "if (!rv_truthy({compare})) rv_expect_compare_failed({}, {}, _l, {}, _r, {w});",
                c::string(&shown),
                side(left),
                side(right)
            ));
        } else {
            let value = self.expr(condition);
            out.line(format!("RV _v = {};", value.code));
            out.line(format!("rv_expect_check({}, _v, {w});", c::string(&shown)));
        }
        out.close("}");
    }

    /// The C that ends a function: a section also stops its clock.
    fn leave(&self) -> String {
        match self.contexts.last().and_then(|c| c.section.as_ref()) {
            Some(record) => format!("rv_section_leave(&{record}); rv_leave();"),
            None => "rv_leave();".into(),
        }
    }

    fn emit_function(&mut self, code: &str, rove_name: &str, body: Code) {
        let signature = format!("static RV {code}(RvFunc *self, int argc, RV *argv, const RV *settings)");
        self.prototypes.push(format!("{signature};"));
        self.functions.push(format!("/* fn {rove_name} */\n{signature} {{\n{}}}\n", body.text));
    }

    fn lambda(&mut self, params: &[Param], body: &Expr, span: Span) -> CExpr {
        let id = key(span);
        let code = self.fresh("lambda_");
        self.contexts.push(Context { captures: self.captures.of(id).to_vec(), section: None });
        self.scopes.push(HashMap::new());
        let mut out = Code { indent: 1, ..Code::default() };
        out.line("(void)self; (void)argc; (void)argv; (void)settings;");
        out.line(format!("rv_enter({}, \"fn\");", self.rw_len(span, 2)));
        self.params(params, &mut out);
        let value = self.expr(body);
        out.line(format!("RV _r = {};", value.code));
        out.line("rv_leave();");
        out.line("return _r;");
        self.scopes.pop();
        self.contexts.pop();
        self.emit_function(&code, "fn", out);

        let names: Vec<&str> = params.iter().map(|p| p.name.text.as_str()).collect();
        let required = params.iter().filter(|p| p.default.is_none()).count();
        CExpr::complex(self.closure(&code, "fn", &names, required, id))
    }

    // ---- Expressions ----

    /// Work out several expressions left to right, then use them. Simple
    /// ones are used directly; the rest go through temporaries so C can't
    /// reorder them.
    fn in_order(&mut self, parts: Vec<CExpr>, finish: impl FnOnce(&[String]) -> String) -> CExpr {
        // C may work out a call's arguments in any order. That only matters
        // when something with side effects sits next to anything that isn't
        // a constant.
        let complex = parts.iter().filter(|p| !p.simple).count();
        let others = parts.iter().filter(|p| !p.constant).count();
        if complex == 0 || others <= 1 {
            let codes: Vec<String> = parts.into_iter().map(|p| p.code).collect();
            return CExpr::complex(finish(&codes));
        }
        let mut setup = String::new();
        let mut names = Vec::new();
        for part in parts {
            if part.constant {
                names.push(part.code);
            } else {
                let t = self.fresh("_t");
                setup.push_str(&format!("RV {t} = {}; ", part.code));
                names.push(t);
            }
        }
        CExpr::complex(format!("({{ {setup}{}; }})", finish(&names)))
    }

    /// A list or dictionary written out. For a `let`, each part that may
    /// be held elsewhere is copied; the parts written out right here are
    /// new, so they're kept as they are.
    fn container(&mut self, expr: &Expr, for_let: bool) -> CExpr {
        match &expr.kind {
            ExprKind::List(items) => {
                if items.is_empty() {
                    return CExpr::complex("rv_list_of(0, NULL)");
                }
                let parts: Vec<CExpr> = items.iter().map(|item| self.part(item, for_let)).collect();
                let n = parts.len();
                self.in_order(parts, |codes| format!("rv_list_of({n}, (RV[]){{{}}})", codes.join(", ")))
            }
            ExprKind::Dict(pairs) => {
                let w = self.rw(expr.span);
                if pairs.is_empty() {
                    return CExpr::complex(format!("rv_dict_of(0, NULL, {w})"));
                }
                // Keys and values side by side: key, value, key, value...
                let parts: Vec<CExpr> = pairs
                    .iter()
                    .flat_map(|(key, value)| [self.expr(key), self.part(value, for_let)])
                    .collect();
                let n = pairs.len();
                self.in_order(parts, |codes| format!("rv_dict_of({n}, (RV[]){{{}}}, {w})", codes.join(", ")))
            }
            _ => unreachable!("only lists and dictionaries are containers"),
        }
    }

    fn part(&mut self, item: &Expr, for_let: bool) -> CExpr {
        if !for_let {
            return self.expr(item);
        }
        if matches!(item.kind, ExprKind::List(_) | ExprKind::Dict(_)) {
            return self.container(item, true);
        }
        let value = self.expr(item);
        if certainly_new(item) {
            value
        } else {
            CExpr::complex(format!("rv_snapshot({})", value.code))
        }
    }

    fn expr(&mut self, expr: &Expr) -> CExpr {
        match &expr.kind {
            ExprKind::Whole(n) => CExpr::constant(format!("rv_whole({n}LL)")),
            ExprKind::Decimal(n) => CExpr::constant(format!("rv_decimal({})", c::double(*n))),
            ExprKind::Text(text) => CExpr::constant(self.literal(text)),
            ExprKind::Bool(b) => CExpr::constant(format!("rv_bool({})", u8::from(*b))),
            ExprKind::Nothing => CExpr::constant("rv_nothing()"),
            ExprKind::Name(name) | ExprKind::Word(name) => self.read_name(name, expr.span),
            ExprKind::TextWithSlots(parts) => self.text_with_slots(parts),
            ExprKind::List(_) | ExprKind::Dict(_) => self.container(expr, false),
            ExprKind::Try(inner) => {
                let value = self.expr(inner).code;
                let w = self.rw(expr.span);
                if self.contexts.len() == 1 {
                    // Outside any function, an err(...) stops the program.
                    return CExpr::complex(format!("rv_try_top({value}, {w})"));
                }
                let t = self.fresh("try_");
                CExpr::complex(format!(
                    "({{ RV {t} = {value}; if (rv_passes_up({t})) {{ {} return {t}; }} rv_try_value({t}, {w}); }})",
                    self.leave()
                ))
            }
            ExprKind::Unary { op, operand } => {
                let operand = self.expr(operand);
                CExpr::complex(match op {
                    UnaryOp::Negative => format!("rv_neg({}, {})", operand.code, self.rw(expr.span)),
                    UnaryOp::Not => format!("rv_bool(!rv_truthy({}))", operand.code),
                })
            }
            ExprKind::Binary { op, left, right } => self.binary(*op, left, right, expr.span),
            ExprKind::Range { start, end } => {
                let parts = vec![self.expr(start), self.expr(end)];
                let w = self.rw_len(expr.span, 3);
                self.in_order(parts, |c| format!("rv_range({}, {}, {w})", c[0], c[1]))
            }
            ExprKind::Call { func, args } => self.call(expr, func, args),
            ExprKind::Tagged { expr: inner, .. } => match &inner.kind {
                // The resolver already folded the tag into the call's settings.
                ExprKind::Call { func, args } => self.call(inner, func, args),
                _ => self.expr(inner),
            },
            ExprKind::Index { target, index } => {
                let parts = vec![self.expr(target), self.expr(index)];
                let w = self.rw(expr.span);
                self.in_order(parts, |c| format!("rv_index({}, {}, {w})", c[0], c[1]))
            }
            ExprKind::Field { target, name } => self.field(target, name),
            ExprKind::Named { value, .. } => self.expr(value),
            ExprKind::Lambda { params, body } => self.lambda(params, body, expr.span),
        }
    }

    fn binary(&mut self, op: BinaryOp, left: &Expr, right: &Expr, span: Span) -> CExpr {
        let w = self.rw_len(span, op.symbol().len());
        match op {
            BinaryOp::And | BinaryOp::Or => {
                let left = self.expr(left);
                let right = self.expr(right);
                let t = self.fresh("_t");
                let pick = if op == BinaryOp::And {
                    format!("rv_truthy({t}) ? {} : {t}", right.code)
                } else {
                    format!("rv_truthy({t}) ? {t} : {}", right.code)
                };
                CExpr::complex(format!("({{ RV {t} = {}; {pick}; }})", left.code))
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
                    BinaryOp::And | BinaryOp::Or => unreachable!(),
                };
                let with_where = !matches!(op, BinaryOp::Equal | BinaryOp::NotEqual);
                let parts = vec![self.expr(left), self.expr(right)];
                self.in_order(parts, |c| {
                    if with_where {
                        format!("{function}({}, {}, {w})", c[0], c[1])
                    } else {
                        format!("{function}({}, {})", c[0], c[1])
                    }
                })
            }
        }
    }

    /// The library a name refers to, if it is one (and isn't hidden by a
    /// variable with the same name).
    fn module_named(&self, name: &str) -> Option<Module> {
        if self.lookup(name).is_some() {
            return None;
        }
        if let Some(&unit) = self.uses.get(name) {
            return Some(Module::Rove(unit));
        }
        if self.builtin_uses.contains(&name.to_string()) {
            return rove_library::builtin_module(name).map(Module::Builtin);
        }
        None
    }

    fn module_member(&mut self, module: Module, module_name: &str, name: &Name) -> CExpr {
        match module {
            Module::Builtin(m) => {
                if let Some(value) = m.constant(&name.text) {
                    return CExpr::constant(format!("rv_decimal({})", c::double(value)));
                }
                let f = m.function(&name.text).expect("the checker found it");
                let var = format!("B_{}{}_{}", self.tag, m.name, f.name);
                if !self.builtin_values.iter().any(|(v, _)| *v == var) {
                    let init = format!(
                        "rv_builtin(rvb_{}_{}, {}, {}, {}, {})",
                        m.name,
                        f.name,
                        c::string(&format!("{}.{}", m.name, f.name)),
                        c::string(&f.param_names()),
                        f.params.len(),
                        f.required_args()
                    );
                    self.builtin_values.push((var.clone(), init));
                }
                CExpr::constant(var)
            }
            Module::Rove(unit) => {
                let global = format!("g_{}{}", self.tags[unit], c::ident(&name.text));
                let shown = format!("{module_name}.{}", name.text);
                CExpr::simple(format!("rv_read({global}, {}, {})", c::string(&shown), self.rw(name.span)))
            }
        }
    }

    fn field(&mut self, target: &Expr, name: &Name) -> CExpr {
        if let ExprKind::Name(target_name) = &target.kind {
            if let Some(module) = self.module_named(target_name) {
                return self.module_member(module, target_name, name);
            }
            if let Some(decl) = self.lookup(target_name) {
                if let Storage::Settings { owner, .. } = self.bindings[&decl].storage.clone() {
                    let index = self.checked.functions[&owner]
                        .settings
                        .iter()
                        .position(|s| s.name == name.text)
                        .expect("the checker makes sure the setting exists");
                    let binding = &self.bindings[&decl];
                    if binding.depth < self.depth() {
                        let place = format!("(*self->cells[{}])", self.capture_index(decl));
                        return CExpr::simple(format!("rv_list_at({place}, {index})"));
                    }
                    return CExpr::simple(format!("S[{index}]"));
                }
            }
        }
        let target = self.expr(target);
        if name.text == "length" {
            return CExpr::complex(format!("rv_length({}, {})", target.code, self.rw(name.span)));
        }
        CExpr::complex(format!(
            "rv_get_field({}, {}, {})",
            target.code,
            c::string(&name.text),
            self.rw(name.span)
        ))
    }

    fn text_with_slots(&mut self, parts: &[TextPart]) -> CExpr {
        let b = self.fresh("_b");
        let mut code = format!("({{ RvBuf {b}; rv_buf_init(&{b}); ");
        for part in parts {
            match part {
                TextPart::Plain(text) => {
                    code.push_str(&format!("rv_buf_add(&{b}, {}, {}); ", c::string(text), text.len()));
                }
                TextPart::Slot { expr, .. } => {
                    let value = self.expr(expr);
                    let chosen = self.resolved.slot(key(expr.span)).to_vec();
                    let defaults = chosen.iter().all(|c| matches!(c.value, Value::Default(_)));
                    if defaults {
                        code.push_str(&format!("rv_show_into(&{b}, {}, false); ", value.code));
                    } else {
                        let settings = self.settings_args(&chosen, FORMAT_SETTINGS, expr.span);
                        code.push_str(&format!(
                            "rv_buf_slot(&{b}, {}, {}, {}, {}, {}); ",
                            value.code,
                            settings[0],
                            settings[1],
                            settings[2],
                            self.rw(expr.span)
                        ));
                    }
                }
            }
        }
        code.push_str(&format!("rv_buf_done(&{b}); }})"));
        CExpr::complex(code)
    }

    /// The C arguments for a list of settings: a number for each choice
    /// (its position in the list of choices), an RV for anything else.
    fn settings_args(&mut self, chosen: &[Chosen], specs: &[SettingSpec], span: Span) -> Vec<String> {
        specs
            .iter()
            .map(|spec| {
                let chosen = chosen.iter().find(|c| c.name == spec.name);
                match spec.kind {
                    SettingKind::Choice(choices) => {
                        let word = chosen.and_then(Chosen::word).or(spec.default).unwrap();
                        choices
                            .iter()
                            .position(|c| *c == word)
                            .expect("the checker checks choices")
                            .to_string()
                    }
                    _ => match chosen.map(|c| &c.value) {
                        Some(Value::Word(name)) => self.read_name(name, span).code,
                        Some(Value::Expr(expr)) => self.expr(expr).code,
                        Some(Value::Default(Some(_))) | None if spec.default.is_some() => {
                            self.default_value(spec, default_or(chosen, spec))
                        }
                        _ => "rv_nothing()".to_string(),
                    },
                }
            })
            .collect()
    }

    /// The value for one setting of a function written in Rove.
    fn user_setting(&mut self, setting: &SettingInfo, chosen: &Chosen, span: Span) -> String {
        match (&setting.kind, &chosen.value) {
            (Kind::Choice(_), _) => {
                let word = chosen.word().expect("choice settings are words").to_string();
                self.literal(&word)
            }
            (_, Value::Word(name)) => self.read_name(name, span).code,
            (_, Value::Expr(expr)) => self.expr(expr).code,
            (_, Value::Default(None)) => "rv_nothing()".to_string(),
            // Defaults are written out, like 8000, -1.5 or "localhost".
            (Kind::Text, Value::Default(Some(text))) => {
                let text = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(text);
                self.literal(text)
            }
            (_, Value::Default(Some(number))) => match number.parse::<i64>() {
                Ok(n) => format!("rv_whole({n}LL)"),
                Err(_) => format!("rv_decimal({})", c::double(number.parse().unwrap_or(0.0))),
            },
        }
    }

    fn default_value(&mut self, spec: &SettingSpec, default: &str) -> String {
        match spec.kind {
            SettingKind::Number => format!("rv_whole({default}LL)"),
            SettingKind::Text => self.literal(default.trim_matches('"')),
            _ => "rv_nothing()".to_string(),
        }
    }

    // ---- Calls ----

    fn call(&mut self, call: &Expr, func: &Expr, args: &[Expr]) -> CExpr {
        let callee = match &func.kind {
            ExprKind::Name(_) | ExprKind::Field { .. } => self.checked.calls.get(&key(call.span)).cloned(),
            _ => None,
        };
        // Where to point if it fails: the function's name.
        let (name_span, shown) = match &func.kind {
            ExprKind::Name(name) => {
                (Span::new(func.span.line, func.span.col, name.chars().count()), name.clone())
            }
            ExprKind::Field { name, .. } => (name.span, name.text.clone()),
            _ => (func.span, String::new()),
        };
        let w = self.rw(name_span);

        match callee {
            Some(callee @ (Callee::Type(_) | Callee::ModuleType { .. })) => {
                let (c_type, info) = self.type_c_name(&callee);
                let n = info.fields.len();
                // Which field each value goes in.
                let slots: Vec<usize> = args
                    .iter()
                    .enumerate()
                    .map(|(i, a)| match &a.kind {
                        ExprKind::Named { name, .. } => {
                            info.fields.iter().position(|f| f.name == name.text).expect("checked")
                        }
                        _ => i,
                    })
                    .collect();
                let parts: Vec<CExpr> = args.iter().map(|a| self.expr(a)).collect();
                let make = c_type.replacen("T_", "make_", 1);
                self.in_order(parts, |c| {
                    let mut argv = vec!["rv_unset()".to_string(); n.max(1)];
                    for (value, slot) in c.iter().zip(&slots) {
                        argv[*slot] = value.clone();
                    }
                    format!("{make}((RV[]){{{}}}, {w})", argv.join(", "))
                })
            }
            Some(Callee::Builtin(b)) => {
                // A function from a built-in library, like math.sqrt or file.read,
                // is `rv_<library>_<name>` in the runtime.
                if let Some(m) = rove_library::catalog::module_of(b) {
                    let parts: Vec<CExpr> = args.iter().map(|a| self.expr(a)).collect();
                    let function = format!("rv_{}_{}", m.name, b.name);
                    // Its settings, if it has any, come after the values: rv_files_list(path, deep, w).
                    let chosen = self.resolved.call(key(call.span)).to_vec();
                    let settings = self.settings_args(&chosen, b.settings, func.span);
                    return self.in_order(parts, |c| {
                        let mut values = c.to_vec();
                        values.extend(settings.iter().cloned());
                        values.push(w.clone());
                        format!("{function}({})", values.join(", "))
                    });
                }
                self.builtin_call(b.name, args, key(call.span), func.span, &w)
            }
            Some(Callee::C(k)) => {
                let info = self.checked.c_functions[&k].clone();
                let parts: Vec<CExpr> = args.iter().map(|a| self.expr(a)).collect();
                let wheres: Vec<String> = args.iter().map(|a| self.rw(a.span)).collect();
                let c_name = self.c_function_name(&info);
                let call_w = w.clone();
                self.in_order(parts, |c| {
                    let converted: Vec<String> = c
                        .iter()
                        .zip(&info.params)
                        .zip(&wheres)
                        .map(|((value, (param, c_type)), w)| {
                            let what = c::string(&format!("{param} in {}", info.rove_name));
                            format!("rv_c_{c_type}({value}, {what}, {w})")
                        })
                        .collect();
                    // What was printed so far is sent out before C runs, so
                    // it isn't lost if the C code crashes.
                    let call = format!("(fflush(stdout), {c_name}({}))", converted.join(", "));
                    let value = match info.returns.as_deref() {
                        None => format!("({call}, rv_nothing())"),
                        Some("double" | "float") => format!("rv_from_c_double({call})"),
                        Some("bool") => format!("rv_from_c_bool({call})"),
                        Some("text") => format!("rv_from_c_text({call})"),
                        Some("pointer") => format!("rv_from_c_pointer({call})"),
                        Some(_) => format!("rv_from_c_whole((int64_t){call})"),
                    };
                    // C++ may have thrown, which the bridge noted.
                    if info.cpp {
                        format!("rv_cpp_checked({value}, {}, {call_w})", c::string(&info.rove_name))
                    } else {
                        value
                    }
                })
            }
            Some(callee @ (Callee::User(_) | Callee::Module { .. })) => {
                let info = self.checked.function(&callee);
                let settings = if info.settings.is_empty() {
                    "NULL".to_string()
                } else {
                    let chosen = self.resolved.call(key(call.span)).to_vec();
                    let values: Vec<String> = info
                        .settings
                        .iter()
                        .zip(&chosen)
                        .map(|(setting, c)| self.user_setting(setting, c, call.span))
                        .collect();
                    format!("(RV[]){{{}}}", values.join(", "))
                };
                // Functions at the top of a file are called straight away;
                // others through the value that holds them.
                let (direct, target) = match &callee {
                    Callee::Module { unit, name } => {
                        (Some(format!("fn_{}{}", self.tags[*unit], c::ident(name))), String::new())
                    }
                    _ => {
                        let decl = self.lookup(&shown).expect("the checker found this function");
                        let direct = match &self.bindings[&decl].storage {
                            Storage::TopFn { code, .. } => Some(code.clone()),
                            _ => None,
                        };
                        (direct, self.read_name(&shown, func.span).code)
                    }
                };
                let parts: Vec<CExpr> = args.iter().map(|a| self.expr(a)).collect();
                let n = parts.len();
                let into_library = matches!(callee, Callee::Module { .. });
                self.in_order(parts, |c| {
                    let argv =
                        if n == 0 { "NULL".to_string() } else { format!("(RV[]){{{}}}", c.join(", ")) };
                    match &direct {
                        // A call into a library remembers where it was made,
                        // so a report from inside the library can say.
                        Some(code) if into_library => format!(
                            "({{ rv_library_call({w}); RV _r = {code}(NULL, {n}, {argv}, {settings}); rv_library_return(); _r; }})"
                        ),
                        Some(code) => format!("{code}(NULL, {n}, {argv}, {settings})"),
                        None => format!("rv_call_with({target}, {n}, {argv}, {settings}, {w})"),
                    }
                })
            }
            None => {
                if let ExprKind::Field { target, name } = &func.kind {
                    return self.method(target, name, args);
                }
                let mut parts = vec![self.expr(func)];
                parts.extend(args.iter().map(|a| self.expr(a)));
                let n = args.len();
                self.in_order(parts, |c| {
                    let argv =
                        if n == 0 { "NULL".to_string() } else { format!("(RV[]){{{}}}", c[1..].join(", ")) };
                    format!("rv_call({}, {n}, {argv}, {w})", c[0])
                })
            }
        }
    }

    fn method(&mut self, target: &Expr, name: &Name, args: &[Expr]) -> CExpr {
        let mut parts = vec![self.expr(target)];
        parts.extend(args.iter().map(|a| self.expr(a)));
        let w = self.rw(name.span);
        let method = name.text.clone();
        let known = LIST_METHODS.iter().chain(TEXT_METHODS).chain(DICT_METHODS).any(|m| m.name == method);
        self.in_order(parts, |c| match method.as_str() {
            // `xs.add(5)` is `rv_m_add(xs, 5, where)` in the runtime.
            _ if known => {
                let mut values = c.to_vec();
                values.push(w.clone());
                format!("rv_m_{method}({})", values.join(", "))
            }
            // A function kept in a field, like button.on_click(3)
            field => {
                let argv = if c.len() == 1 {
                    "NULL".to_string()
                } else {
                    format!("(RV[]){{{}}}", c[1..].join(", "))
                };
                format!(
                    "rv_call(rv_get_field({}, {}, {w}), {}, {argv}, {w})",
                    c[0],
                    c::string(field),
                    c.len() - 1
                )
            }
        })
    }

    fn builtin_call(&mut self, name: &str, args: &[Expr], call: Key, span: Span, w: &str) -> CExpr {
        let b = rove_library::builtin(name).unwrap();
        let chosen = self.resolved.call(call).to_vec();
        let parts: Vec<CExpr> = args.iter().map(|a| self.expr(a)).collect();
        let n = parts.len();
        // Settings are worked out after the values, as written.
        let settings = self.settings_args(&chosen, b.settings, span);
        let s = settings;
        self.in_order(parts, |a| match name {
            "print" => {
                let argv = if n == 0 { "NULL".to_string() } else { format!("(RV[]){{{}}}", a.join(", ")) };
                format!("rv_print({n}, {argv}, {}, {})", s[0], s[1])
            }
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
            "attempt" => format!("rv_attempt({}, {w})", a[0]),
            "stop" => format!("rv_stop_with({}, {w})", a[0]),
            "input" => {
                let prompt = a.first().cloned().unwrap_or_else(|| "rv_nothing()".into());
                format!("rv_input({n}, {prompt})")
            }
            other => unreachable!("no translation for the built-in {other}"),
        })
    }

    // ---- Calling C ----

    fn has_c_header(&self) -> bool {
        self.checked.c_uses.iter().any(|u| u.header.is_some() && !u.cpp)
    }

    /// The name C code calls a `c fn` by. With a header, that's its own
    /// name. Without one, Rove declares it from the `c fn` line under a name
    /// of its own, linked to the real one, so the declaration can't clash
    /// with one in the C headers Rove itself uses (like strlen's).
    fn c_function_name(&self, info: &rove_checker::CFnInfo) -> String {
        let name = &info.name;
        if info.cpp {
            cpp::bridge_name(&self.tag, &info.rove_name)
        } else if self.has_c_header() {
            name.to_string()
        } else {
            format!("rv_c_fn_{name}")
        }
    }

    // ---- This file's part ----

    fn finish(self, chunks: Vec<String>) -> Part {
        let tag = &self.tag;
        let mut declarations = format!("static RV L{tag}[{}];\n", self.literals.len().max(1));
        for line in self.type_forward.iter().chain(&self.type_defs) {
            declarations.push_str(line);
            declarations.push('\n');
        }
        for (var, _) in &self.builtin_values {
            declarations.push_str(&format!("static RV {var};\n"));
        }
        for global in &self.globals {
            declarations.push_str(global);
            declarations.push('\n');
        }

        // `use c` and `c fn` lines. Without a header, each C function gets a
        // declaration made from its `c fn` line.
        let mut c_lines = String::new();
        let mut cpp_headers = Vec::new();
        for c_use in &self.checked.c_uses {
            match &c_use.header {
                Some(header) if c_use.cpp => cpp_headers.push(header.clone()),
                Some(header) => c_lines.push_str(&format!("#include \"{header}\"\n")),
                None => {}
            }
            for library in &c_use.links {
                c_lines.push_str(&format!("/* rove-link: {library} */\n"));
            }
        }
        // Where each c fn line is, for reports when the C compiler objects.
        let mut lines: Vec<_> = self.checked.c_functions.iter().collect();
        lines.sort_by_key(|(k, _)| **k);
        for ((line, _), f) in lines {
            c_lines.push_str(&format!("/* rove-cfn: {} {line} {} */\n", f.name, self.filename));
        }
        // A cpp fn is called through its bridge, declared here for C.
        let mut cpp_bridges = String::new();
        let mut functions: Vec<_> = self.checked.c_functions.iter().filter(|(_, f)| f.cpp).collect();
        functions.sort_by_key(|(k, _)| **k);
        for (_, f) in functions {
            let name = cpp::bridge_name(&self.tag, &f.rove_name);
            let returns = c_type(f.returns.as_deref().unwrap_or("void"));
            c_lines.push_str(&format!("extern {returns} {name}({});\n", cpp::params(f)));
            cpp_bridges.push_str(&cpp::bridge(f, &name));
            cpp_bridges.push('\n');
        }
        if !self.has_c_header() {
            let mut functions: Vec<_> = self.checked.c_functions.iter().filter(|(_, f)| !f.cpp).collect();
            functions.sort_by_key(|(k, _)| **k);
            for (_, f) in functions {
                let params: Vec<&str> = f.params.iter().map(|(_, t)| c_type(t)).collect();
                let params = if params.is_empty() { "void".to_string() } else { params.join(", ") };
                let returns = c_type(f.returns.as_deref().unwrap_or("void"));
                let c_name = self.c_function_name(f);
                c_lines.push_str(&format!("extern {returns} {c_name}({params}) RV_C_SYMBOL({});\n", f.name));
            }
        }

        let mut start = String::new();
        // The garbage collector looks through these for values in use.
        start.push_str(&format!("    rv_add_root(L{tag}, sizeof L{tag});\n"));
        for (var, _) in &self.builtin_values {
            start.push_str(&format!("    rv_add_root(&{var}, sizeof(RV));\n"));
        }
        for global in &self.globals {
            let name = global.trim_start_matches("static RV ").trim_end_matches(';');
            start.push_str(&format!("    rv_add_root(&{name}, sizeof(RV));\n"));
        }
        for (i, text) in self.literals.iter().enumerate() {
            start.push_str(&format!("    L{tag}[{i}] = rv_text_n({}, {});\n", c::string(text), text.len()));
        }
        for (var, init) in &self.builtin_values {
            start.push_str(&format!("    {var} = {init};\n"));
        }

        Part {
            c_lines,
            declarations,
            prototypes: self.prototypes.iter().map(|p| format!("{p}\n")).collect(),
            functions: self.functions.join("\n"),
            start,
            chunks,
            cpp_headers,
            cpp_bridges,
        }
    }
}

fn assemble(units: &[Unit], tags: &[String], parts: Vec<Part>) -> String {
    let mut out = String::new();
    out.push_str(RUNTIME_C);
    out.push_str("\n/* ================================================== the program */\n\n");

    let mut files = Vec::new();
    for (i, unit) in units.iter().enumerate() {
        let lines: Vec<String> = unit.source.split('\n').map(c::string).collect();
        out.push_str(&format!(
            "static const char *const rv_lines{i}[] = {{\n    {},\n}};\n",
            lines.join(",\n    ")
        ));
        files.push(format!("{{{}, rv_lines{i}, {}}}", c::string(&unit.filename), lines.len()));
    }
    out.push_str(&format!("static const RvFile rv_all_files[] = {{{}}};\n\n", files.join(", ")));

    // The rove command reads this mark to word its reports.
    if parts.iter().any(|p| !p.c_lines.is_empty()) {
        out.push_str("/* rove-calls-c */\n");
    }
    for part in &parts {
        out.push_str(&part.c_lines);
    }
    for part in &parts {
        out.push_str(&part.declarations);
    }
    out.push('\n');
    for part in &parts {
        out.push_str(&part.prototypes);
    }
    out.push('\n');
    for part in &parts {
        out.push_str(&part.functions);
        out.push('\n');
    }
    for (part, tag) in parts.iter().zip(tags) {
        let mut start = part.start.clone();
        let long = if part.chunks.len() > 1 { "RV_LONG_TOP " } else { "" };
        for (i, chunk) in part.chunks.iter().enumerate() {
            out.push_str(&format!("{long}static void start_{tag}part{i}(void) {{\n{chunk}}}\n\n"));
            start.push_str(&format!("    start_{tag}part{i}();\n"));
        }
        out.push_str(&format!("static void start_{tag}(void) {{\n{start}}}\n\n"));
    }
    out.push_str("static void rove_main(void) {\n");
    for tag in tags {
        out.push_str(&format!("    start_{tag}();\n"));
    }
    out.push_str("}\n\n");
    // On a board the Arduino sketch has main, and starts the program from
    // its setup().
    out.push_str(&format!(
        "#ifndef RV_BOARD\nint main(int argc, char **argv) {{\n    rv_setup(rv_all_files, {}, argc, argv);\n    return rv_run(rove_main);\n}}\n#else\nvoid rove_board_start(void) {{\n    rv_setup(rv_all_files, {}, 0, NULL);\n    rv_run(rove_main);\n}}\n#endif\n",
        units.len(),
        units.len()
    ));
    // Built for a web browser, the page starts the program instead.
    out.push_str(&format!(
        "#ifdef RV_WEB\nRV_WEB_EXPORT(\"rove_start\") void rove_start(void) {{ rv_web_start(rv_all_files, {}, rove_main); }}\n#endif\n",
        units.len()
    ));
    // The C++ bridge for `cpp fn` lines, after its mark: the rove command
    // cuts it off and compiles it as C++.
    if parts.iter().any(|p| !p.cpp_bridges.is_empty() || !p.cpp_headers.is_empty()) {
        let mut headers: Vec<String> = Vec::new();
        for header in parts.iter().flat_map(|p| &p.cpp_headers) {
            if !headers.contains(header) {
                headers.push(header.clone());
            }
        }
        out.push_str(&format!("\n{}\n", cpp::MARK));
        out.push_str(&cpp::prelude(&headers));
        for part in &parts {
            out.push_str(&part.cpp_bridges);
        }
    }
    out
}

/// The C spelling of a type from a `c fn` line.
fn c_type(rove_c_type: &str) -> &'static str {
    match rove_c_type {
        "int" => "int",
        "long" => "long",
        "int64" => "int64_t",
        "uint" => "unsigned",
        "uint8" => "uint8_t",
        "double" => "double",
        "float" => "float",
        "bool" => "bool",
        "text" => "const char *",
        "pointer" => "void *",
        _ => "void",
    }
}

/// Values made right where they're written, so no one else holds them.
/// (A list or dictionary written out is new too, but its parts may not be.)
fn certainly_new(expr: &Expr) -> bool {
    matches!(
        expr.kind,
        ExprKind::Whole(_)
            | ExprKind::Decimal(_)
            | ExprKind::Text(_)
            | ExprKind::TextWithSlots(_)
            | ExprKind::Bool(_)
            | ExprKind::Nothing
            | ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Lambda { .. }
    )
}

fn default_or<'s>(chosen: Option<&'s Chosen>, spec: &'s SettingSpec) -> &'s str {
    match chosen.map(|c| &c.value) {
        Some(Value::Default(Some(default))) => default,
        _ => spec.default.unwrap_or(""),
    }
}
