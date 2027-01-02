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

mod blocks;
mod c;
mod calls;
mod captures;
pub mod cpp;
mod expressions;
mod functions;
mod js;
pub mod js_small;
mod js_straight;
mod js_trim;
mod likely;
mod looks;
mod numbers;
mod stand_ins;
mod straight;

pub use js::{js_string, translate_all_js, translate_all_js_mapped, Problem as JsProblem};

use std::collections::{HashMap, HashSet};

use rove_checker::{key, Callee, Checked, Key, Kind, SettingInfo, TypeInfo};
use rove_library::catalog::{TO_THE_END};
use rove_library::{SettingKind, SettingSpec, FORMAT_SETTINGS, RUNTIME_C};
use rove_reader::ast::*;
use rove_reader::Span;
use rove_settings::{Chosen, Resolved, Value};

use c::Code;
use captures::{settings_decl, Captures, DeclId, FnId};
use numbers::{Holds, Plain};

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
    /// The JavaScript `use c "draw.h" <web: "draw.js">` names: the file's
    /// name and text. It has the file's `c fn`s, for a program that runs as
    /// JavaScript.
    pub web: Vec<(String, String)>,
}

/// What to do with the program's `test` blocks. Its libraries' are always
/// left out: `rove test` runs those when it's given the library's own file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tests {
    /// Write them, for `rove test` to run.
    Keep,
    /// Leave them out, with every function only they call. For a page,
    /// where nothing can ever run them.
    LeaveOut,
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
        web: Vec::new(),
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
    translate_all_with(units, Tests::Keep)
}

/// The same, with a choice about `test` blocks.
pub fn translate_all_with(units: &[Unit], tests: Tests) -> String {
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
                StmtKind::Use { module } if !unit.uses.contains_key(&module.text) => {
                    Some(module.text.clone())
                }
                _ => None,
            })
            .collect();
        // What a library's functions are handed depends on other files.
        let (plain, holds) = if file_id + 1 == units.len() {
            numbers::find(unit.program, unit.resolved)
        } else {
            (HashMap::new(), HashMap::new())
        };
        let mut gen = Gen {
            program: unit.program,
            checked: unit.checked,
            resolved: unit.resolved,
            captures: &captures,
            plain,
            holds,
            tag: tags[file_id].clone(),
            tags: tags.clone(),
            file_id,
            tests,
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
            keeps: HashMap::new(),
            in_place: false,
            type_defs: Vec::new(),
            scopes: Vec::new(),
            bindings: HashMap::new(),
            contexts: vec![Context { captures: Vec::new(), section: None, gives: Holds::Anything, tasks: false, promises: None }],
            counter: 0,
            operators: units.iter().any(|u| u.checked.operators),
            looks: Vec::new(),
            totals: looks::totals(&unit.program.statements),
            packed: None,
            likely: likely::find(units, &tags, file_id),
            typed: HashSet::new(),
            ready: HashMap::new(),
            stand_ins: stand_ins.clone(),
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
    /// The C names of its types (`T_...`), for the web build's table.
    types: Vec<String>,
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
/// The function that checks what this one promises, which everything it gives
/// back goes through, and its parameters. None when it promises nothing.
fn promises_of(function: &Function) -> Option<(String, Vec<String>)> {
    let Some(StmtKind::Return { value: Some(last) }) = function.body.last().map(|s| &s.kind) else { return None };
    let ExprKind::Call { func, .. } = &last.kind else { return None };
    match &func.kind {
        ExprKind::Name(name) if *name == format!("{}'s promises", function.name.text) => {
            Some((name.clone(), function.params.iter().map(|p| p.name.text.clone()).collect()))
        }
        _ => None,
    }
}

struct Context {
    /// The cells it was handed, in the order `self->cells` holds them.
    captures: Vec<DeclId>,
    /// For a named section: the C name of its timing record.
    section: Option<String>,
    /// What it gives back, when that goes around as a plain C number.
    gives: Holds,
    /// It starts tasks, so it waits for them before it ends.
    tasks: bool,
    /// The function that checks its promises, and its parameters.
    promises: Option<(String, Vec<String>)>,
}

struct Gen<'a> {
    program: &'a Program,
    checked: &'a Checked,
    resolved: &'a Resolved,
    captures: &'a Captures,
    /// The functions written with plain C numbers.
    plain: HashMap<FnId, Plain>,
    /// What each name holds, when that's certain. Nothing for a library.
    holds: HashMap<DeclId, Holds>,
    /// Put in front of this file's C names: "" for the program, "robot__"
    /// for the robot library.
    tag: String,
    /// Every file's tag, by its place in the list.
    tags: Vec<String>,
    file_id: usize,
    tests: Tests,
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
    /// The kinds of the names that say what they hold, as code.
    keeps: HashMap<DeclId, String>,
    /// The next call is a line of its own that changes its list.
    in_place: bool,
    type_defs: Vec<String>,
    scopes: Vec<HashMap<String, DeclId>>,
    bindings: HashMap<DeclId, Binding>,
    contexts: Vec<Context>,
    counter: usize,
    /// A type somewhere in the program has operators.
    operators: bool,
    /// What the loops being written look into (see looks.rs).
    looks: Vec<looks::Look>,
    /// The names that are running totals (see looks.rs).
    totals: HashSet<String>,
    /// While a loop is written for packed lists: the views it needs to be of
    /// those.
    packed: Option<Vec<String>>,
    /// Where each field most likely is (see likely.rs).
    likely: HashMap<String, likely::Place>,
    /// The locals whose type is in a C variable beside them.
    typed: HashSet<DeclId>,
    /// Locals that have their C name before the line that makes them (see
    /// straight.rs).
    ready: HashMap<DeclId, String>,
    /// What the program's tests stand in for (see stand_ins.rs).
    stand_ins: Vec<Callee>,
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
    /// The program's own tests, when they're wanted. Never a library's.
    fn writes_tests(&self) -> bool {
        self.tests == Tests::Keep && self.file_id + 1 == self.tags.len()
    }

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

    /// The code for a value that's only looked into, like `xs` in `xs.length`
    /// and `xs[0]`. Nobody else gets hold of it, so it can go on growing in
    /// place.
    pub(crate) fn looked_into(&mut self, expr: &Expr) -> CExpr {
        let mut read = self.expr(expr);
        if matches!(expr.kind, ExprKind::Name(_)) {
            if let Some(alone) = read.code.strip_prefix("rv_shared(").and_then(|c| c.strip_suffix(')')) {
                read.code = alone.to_string();
            }
        }
        read
    }

    fn builtin_value(&mut self, name: &str) -> String {
        let b = rove_library::builtin(name)
            .unwrap_or_else(|| panic!("translator bug: \"{name}\" isn't a name or a built-in"));
        let var = format!("B_{}{}", self.tag, b.name);
        if !self.builtin_values.iter().any(|(v, _)| *v == var) {
            let max = b.max_args().map_or(-1, |m| m as i64);
            let code = self.builtin_code(b, format!("rvb_{}", b.name.replace(' ', "_")));
            let init = format!(
                "rv_builtin({code}, {}, {}, {max}, {})",
                c::string(b.name),
                c::string(&b.param_names()),
                b.required_args()
            );
            self.builtin_values.push((var.clone(), init));
        }
        var
    }

    /// The C function for a built-in used as a value, like
    /// `map(paths, files.read)`: `real`, or one that first looks for a
    /// stand-in.
    fn builtin_code(&mut self, b: &'static rove_library::Builtin, real: String) -> String {
        let Some(slot) = stand_ins::of_builtin(&self.stand_ins, b) else { return real };
        let code = format!("{}{}", real.replacen("rvb_", "rvp_", 1), self.tag);
        let signature = format!("static RV {code}(RvFunc *self, int argc, RV *argv, const RV *s)");
        self.prototypes.push(format!("{signature};"));
        self.functions.push(format!(
            "{signature} {{\n    if (rv_pretends({slot})) return rv_stand_in({slot}, argc, argv, '{}', RV_NOWHERE);\n    return {real}(self, argc, argv, s);\n}}\n",
            stand_ins::gives(b)
        ));
        code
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

        // Pointers that Rove frees by itself (`<free: ...>`): one small
        // function for each `c fn` that does it.
        let mut frees: Vec<&str> =
            self.checked.c_functions.values().filter_map(|f| f.free.as_deref()).collect();
        frees.sort();
        frees.dedup();
        for free in frees {
            let f = self.checked.c_functions.values().find(|f| f.rove_name == free);
            let name = self.c_function_name(f.expect("the checker found it"));
            c_lines.push_str(&format!("static void CF_{}{free}(void *p) {{ {name}(p); }}\n", self.tag));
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
            types: self
                .type_forward
                .iter()
                .filter_map(|line| line.strip_prefix("static RvType ")?.strip_suffix(';'))
                .map(String::from)
                .collect(),
        }
    }
}

/// Before the runtime, when a type says what `+` or another operator does.
pub const OPERATORS_MARK: &str = "#define RV_OPERATORS\n";
/// Before each file's part of the C, then the file's tag and ` */`. The C
/// for its `use c` lines comes first, and what it does after CODE_MARK.
/// Neither mark is there when the program is one file.
pub const FILE_MARK: &str = "/* rove-file: ";
pub const CODE_MARK: &str = "/* rove-code */\n";

fn assemble(units: &[Unit], tags: &[String], parts: Vec<Part>) -> String {
    let mut out = String::new();
    // Only a program with operators on its types pays for looking for them.
    if parts.iter().any(|p| p.declarations.contains("static const RvCode TO_")) {
        out.push_str(OPERATORS_MARK);
    }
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
    // Everything one file does stays together, and each file has a mark, so
    // `rove run` can compile the files apart and keep those that don't change.
    for (part, tag) in parts.iter().zip(tags) {
        if parts.len() > 1 {
            out.push_str(&format!("{FILE_MARK}{tag} */\n"));
        }
        out.push_str(&part.c_lines);
        if parts.len() > 1 {
            out.push_str(CODE_MARK);
        }
        out.push_str(&part.declarations);
        out.push('\n');
        out.push_str(&part.prototypes);
        out.push('\n');
        out.push_str(&part.functions);
        out.push('\n');
        let mut start = part.start.clone();
        let long = if part.chunks.len() > 1 { "RV_LONG_TOP " } else { "" };
        for (i, chunk) in part.chunks.iter().enumerate() {
            out.push_str(&format!("static {long}void start_{tag}part{i}(void) {{\n{chunk}}}\n\n"));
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
        "#ifdef RV_LIBRARY\nstatic bool rove_library_start(void) {{ return rv_host_start(rv_all_files, {}, rove_main); }}\n#elif !defined(RV_BOARD)\nint main(int argc, char **argv) {{\n    rv_setup(rv_all_files, {}, argc, argv);\n    return rv_run(rove_main);\n}}\n#else\nvoid rove_board_start(void) {{\n    rv_setup(rv_all_files, {}, 0, NULL);\n    rv_run(rove_main);\n}}\n#endif\n",
        units.len(),
        units.len(),
        units.len()
    ));
    // Built for a web browser, the page starts the program instead. It
    // also gets every type, so records that went to the page come back.
    let types: Vec<String> = parts.iter().flat_map(|p| &p.types).map(|t| format!("&{t}, ")).collect();
    out.push_str(&format!(
        "#ifdef RV_WEB\nstatic const RvType *const rv_all_types[] = {{{}NULL}};\nRV_WEB_EXPORT(\"rove_start\") void rove_start(void) {{ rv_web_types = rv_all_types; rv_web_start(rv_all_files, {}, rove_main); }}\n#endif\n",
        types.concat(),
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

/// The operators a type can have, in the order the runtime keeps them.
const TYPE_OPERATORS: [BinaryOp; 5] =
    [BinaryOp::Add, BinaryOp::Subtract, BinaryOp::Multiply, BinaryOp::Divide, BinaryOp::Remainder];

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
    // These give back one of their two values, which may be held elsewhere.
    if let ExprKind::Binary { op: BinaryOp::And | BinaryOp::Or | BinaryOp::OrElse, .. } = expr.kind {
        return false;
    }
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

/// The code of a call, or only what it's given when there's nothing to call.
pub(crate) fn called(function: &str, code: String) -> String {
    if function.is_empty() { code } else { format!("{function}({code})") }
}

/// What a `var` does with a value of `expr`, so that it can change all the way
/// down: a let list becomes a copy. "" if it can already.
pub(crate) fn unlock_for(expr: &Expr, checked: &Checked) -> &'static str {
    // `var t = Team(s)`: the record is new, but s may have been made with let.
    let makes = matches!(checked.calls.get(&key(expr.span)), Some(Callee::Type(_) | Callee::ModuleType { .. }));
    match &expr.kind {
        ExprKind::List(items) if items.is_empty() => "",
        ExprKind::Dict(pairs) if pairs.is_empty() => "",
        ExprKind::List(_) | ExprKind::Dict(_) => "rv_unlock_parts",
        ExprKind::Call { .. } if makes => "rv_unlock_parts",
        _ if certainly_new(expr) => "",
        _ => "rv_unlocked",
    }
}

/// Is this line only a `sort` or `random.shuffle`, which is there to change
/// the list itself? What it gives back is thrown away.
pub(crate) fn changes_in_place(expr: &Expr, checked: &Checked) -> bool {
    match &expr.kind {
        ExprKind::Tagged { expr, .. } => changes_in_place(expr, checked),
        ExprKind::Call { .. } => match checked.calls.get(&key(expr.span)) {
            Some(Callee::Builtin(b)) => match rove_library::catalog::module_of(b) {
                None => b.name == "sort",
                Some(m) => m.name == "random" && b.name == "shuffle",
            },
            _ => false,
        },
        _ => false,
    }
}

/// How a `let` keeps a value of `expr`, so that nothing else can change it
/// and nothing else that holds it stops being able to. A value read from a
/// name or given back by a call may be held elsewhere, so it's copied. What
/// `+` makes is new, but its parts may not be; a type's own operator can
/// give back anything.
fn lock_for(expr: &Expr, operators: bool) -> &'static str {
    match &expr.kind {
        ExprKind::Binary { op: BinaryOp::And | BinaryOp::Or | BinaryOp::OrElse, .. } => "rv_snapshot",
        ExprKind::Binary { .. } | ExprKind::Unary { .. } if operators => "rv_snapshot",
        ExprKind::Binary { .. } | ExprKind::Unary { .. } => "rv_lock_new",
        _ if certainly_new(expr) => "rv_lock",
        _ => "rv_snapshot",
    }
}

fn default_or<'s>(chosen: Option<&'s Chosen>, spec: &'s SettingSpec) -> &'s str {
    match chosen.map(|c| &c.value) {
        Some(Value::Default(Some(default))) => default,
        _ => spec.default.unwrap_or(""),
    }
}
