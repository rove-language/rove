//! The Rove checker: looks over a whole program before any of it runs.
//!
//! It catches the mistakes that can be caught without running anything:
//!
//! - names that don't exist ("did you mean ...?"),
//! - changing something made with `let`,
//! - settings tags with an unknown setting or a misspelled choice,
//! - calls with the wrong number of values,
//! - type mistakes it can be sure of, like adding text and a number,
//! - `return`, `break` and `continue` in the wrong place.
//!
//! The checker never guesses. When it can't be sure (a value whose type
//! depends on what happens while running), it lets the program through and
//! the check happens at run time instead.
//!
//! Along the way it notes which function each call and `using` line refers
//! to, in [`Checked`], so the settings resolver and translator don't have to
//! work that out again.

mod calls;
mod certain;
mod changes;
mod dicts;
mod expressions;
mod info;
mod keys;
mod kinds;
mod missing;
mod proofs;
mod records;
mod results;
mod scope;
mod shapes;
mod statements;
mod tags;
mod tries;
mod types;

use std::collections::{HashMap, HashSet};

use rove_library::catalog::{
    module_of, Method, Returns, CHANGING_METHODS, DICT_METHODS, LIST_METHODS, TEXT_METHODS, TO_THE_END,
};
use rove_library::{builtin, FORMAT_SETTINGS};
use rove_reader::ast::*;
use rove_reader::error::{did_you_mean, edit_distance};
use rove_reader::{RoveError, Span};

pub use info::{
    interface, key, Reach, without_name, CFnInfo, CUse, Callee, Checked, FieldInfo, FnInfo, Import, Imports, Key, Kind,
    ModuleInterface, SettingInfo, TypeInfo,
};
pub use shapes::Shape;
pub use results::{expressions, parts, starts_tasks};
pub use proofs::{find_proofs, given_words, proved_lines, unproved_line, Found, Proof};
pub use tries::why_not_try;
use dicts::{said_by, said_for_good};
use scope::{Entry, MadeWith, Said, Scopes};
pub use types::described;
pub use types::Ty;

/// A type's name kept for as long as the checker runs, for `Ty::Record`.
fn leak(name: &str) -> &'static str {
    Box::leak(name.to_string().into_boxed_str())
}

/// A value of type `got` can surely not go in a field of kind `want`.
/// `nothing` fits a field that holds a type, so a Node's `next` can end.
fn kind_clash(want: Ty, got: Ty) -> bool {
    want.is_known()
        && got.is_known()
        && want != got
        && !(matches!(want, Ty::Record(..)) && got == Ty::Nothing)
}

/// The number a case's value stands for, like -5 for `-5`.
fn number_value(e: &Expr) -> Option<f64> {
    match &e.kind {
        ExprKind::Whole(n) => Some(*n as f64),
        ExprKind::Decimal(d) => Some(*d),
        ExprKind::Unary { op: UnaryOp::Negative, operand } => number_value(operand).map(|v| -v),
        _ => None,
    }
}

pub type CheckResult<T> = Result<T, RoveError>;

/// Check a whole program. On success, returns what the checker learned
/// about calls and functions; on failure, the first mistake in the file.
pub fn check(program: &Program) -> CheckResult<Checked> {
    check_with(program, &Imports::new())
}

/// Check a file that may `use` the libraries in `imports`.
pub fn check_with(program: &Program, imports: &Imports) -> CheckResult<Checked> {
    check_all(program, imports, false).map_err(|mut mistakes| mistakes.remove(0))
}

/// Check a file, and on failure give back every mistake found, in the
/// order they are in the file. After a mistake the checker carries on with
/// the next line, treating what it couldn't work out as unknown, so that
/// one mistake isn't reported as several.
/// `library`: other files use this one, so a value it never uses itself
/// may still be used.
pub fn check_all(program: &Program, imports: &Imports, library: bool) -> Result<Checked, Vec<RoveError>> {
    let mut checker = Checker {
        imports: imports.clone(),
        use_lines: HashMap::new(),
        usings_on: Vec::new(),
        scopes: Scopes::default(),
        info: Checked::default(),
        reassigned: HashSet::new(),
        in_function: false,
        in_section: false,
        in_test: false,
        test_names: HashMap::new(),
        loop_depth: 0,
        mistakes: Vec::new(),
        made: Vec::new(),
        second_names: HashMap::new(),
        passed_around: HashSet::new(),
        given: Vec::new(),
        keys_read: Vec::new(),
        said_at: HashMap::new(),
        parts_at: HashMap::new(),
        items: None,
        library: library || !does_something(&program.statements),
        notes: Vec::new(),
    };
    let operators = has_operators(&program.statements, imports);
    checker.info.operators = operators;
    for import in imports.values() {
        if let Import::Rove(offers) = import {
            checker.info.fields.extend(offers.fields.iter().cloned());
            checker.info.dicts.extend(offers.dicts.iter().map(|(at, info)| (at.clone(), info.clone())));
        }
    }
    all_fields(&program.statements, &mut checker.info.fields);
    collect_reassigned(&program.statements, operators, &mut checker.reassigned);
    let order = uses_come_first(&program.statements);
    checker.keep(order, ());
    let checked = checker.block(&program.statements, None);
    checker.keep(checked, ());
    checker.info.reaches = checker.scopes.reaches.take();
    results::find_failing(&program.statements, &mut checker.info);
    missing::find_missing(&program.statements, &mut checker.info);
    shapes::find_shapes(&program.statements, &mut checker.info);
    // What was never used is only certain once every line was understood.
    let understood = checker.mistakes.is_empty();
    changes::find_changes(&program.statements, &mut checker);
    let changed = checker.changed_lets();
    keys::mistyped_keys(&program.statements, &mut checker);
    missing::never_checked(&program.statements, &checker.info, &mut checker.notes);
    shapes::wrong_places(&program.statements, &checker.info, &mut checker.notes);
    results::thrown_away(&program.statements, &checker.info, &mut checker.mistakes);
    if understood {
        checker.never_used();
    }
    let stops = if understood { 
        let followed = |f: &Key| !checker.library && !checker.passed_around.contains(f);
        let mut stops = certain::find_certain(&program.statements, &checker.info, followed);
        stops.extend(kinds::find_kinds(&program.statements, &checker.info));
        stops
    } else { Vec::new() };
    let found = std::mem::take(&mut checker.notes);
    checker.info.notes.extend(found.into_iter().chain(changed).chain(stops));
    checker.info.notes.sort_by_key(|n| n.span.map_or((0, 0), key));
    if checker.mistakes.is_empty() {
        return Ok(checker.info);
    }
    let mut mistakes = checker.mistakes;
    mistakes.sort_by_key(|m| m.span.map_or((0, 0), key));
    // A name that doesn't exist is one mistake, however often it's written.
    let mut unknown = HashSet::new();
    mistakes.retain(|m| !m.message.starts_with(UNKNOWN_NAME) || unknown.insert(m.message.clone()));
    Err(mistakes)
}

/// Does the file run anything itself, or only make functions and values?
fn does_something(statements: &[Stmt]) -> bool {
    statements.iter().any(|s| {
        matches!(
            s.kind,
            StmtKind::Expr(_)
                | StmtKind::If { .. }
                | StmtKind::For { .. }
                | StmtKind::While { .. }
                | StmtKind::Match { .. }
        )
    })
}

/// The name of every field of every type made in these lines.
fn all_fields(statements: &[Stmt], out: &mut HashSet<String>) {
    for stmt in statements {
        if let StmtKind::Type(TypeDecl { dict: false, .. }) = &stmt.kind {
            let StmtKind::Type(decl) = &stmt.kind else { continue };
            out.extend(decl.fields.iter().map(|f| f.name.text.clone()));
        }
    }
}

/// How the report about a name that doesn't exist starts.
const UNKNOWN_NAME: &str = "I don't know anything called";

/// Something made in the file with a name, to see later if it was used.
struct Made {
    name: Name,
    block: usize,
    what: MadeAs,
}

enum MadeAs {
    /// A `let` or `var`, at the top level or not. If it holds what a call
    /// gave back: that call's place, and the name it's written with.
    Value { top: bool, call: Option<(Expr, String)> },
    /// What a function is given; which function, by its key and name.
    Param { function: Key, of: String },
}

impl Checker {
    /// Write a mistake down and carry on, with `otherwise` as the answer.
    fn keep<T>(&mut self, result: CheckResult<T>, otherwise: T) -> T {
        result.unwrap_or_else(|mistake| {
            self.mistakes.push(mistake);
            otherwise
        })
    }

    /// Results that can be an `err(...)`, kept in a name nothing looks at,
    /// are mistakes. Other values never used are only worth a note.
    fn never_used(&mut self) {
        let mut notes = Vec::new();
        for made in std::mem::take(&mut self.made) {
            let name = &made.name.text;
            if name.starts_with('_') || self.scopes.is_used(made.block, name) {
                continue;
            }
            match &made.what {
                MadeAs::Value { top: true, .. } if self.library => {}
                MadeAs::Value { call: Some((call, called)), .. } if results::can_fail(call, &self.info) => {
                    self.mistakes.push(
                        error(
                            format!("{name} holds whether {called} worked, but nothing looks at it."),
                            made.name.span,
                        )
                        .with_fix(format!(
                            "say what happens each way:\n    match {name}:\n        ok(value) => ...\n        err(why) => ...\n\
                             or ignore it on purpose:  let _ = {called}(...)"
                        )),
                    );
                }
                MadeAs::Value { .. } => notes.push(note(
                    format!("{name} is made here, but nothing uses it."),
                    made.name.span,
                    format!("use it, or remove it. To keep it anyway, start its name with _, like _{name}"),
                )),
                // A function handed to other code has to take what that code
                // gives it, used or not.
                MadeAs::Param { function, of } => {
                    let called = self.info.calls.values().any(|c| *c == Callee::User(*function));
                    if called && !self.passed_around.contains(function) {
                        notes.push(note(
                            format!("{of} is given {name}, but never uses it."),
                            made.name.span,
                            format!("use it, or remove it. To keep it anyway, start its name with _, like _{name}"),
                        ));
                    }
                }
            }
        }
        notes.sort_by_key(|n| n.span.map_or((0, 0), key));
        self.info.notes = notes;
    }
}

fn note(message: String, span: Span, fix: String) -> RoveError {
    let mut note = error(message, span).with_fix(fix);
    note.when = rove_reader::error::When::Note;
    note
}

/// Where the name at the bottom of `xs[0][1]` is written.
fn root_span(expr: &Expr) -> Span {
    match &expr.kind {
        ExprKind::Index { target, .. } | ExprKind::Field { target, .. } => root_span(target),
        _ => expr.span,
    }
}

/// `use` lines go before any other code, so a library's own top-level code
/// never runs in the middle of the file.
fn uses_come_first(statements: &[Stmt]) -> CheckResult<()> {
    let mut code = None;
    for stmt in statements {
        match &stmt.kind {
            StmtKind::UseC { .. } | StmtKind::CFunction(_) => {}
            StmtKind::Use { module } => {
                if let Some(line) = code {
                    return Err(error(
                        format!("use goes at the top of the file, before any other code (like line {line})."),
                        stmt.span,
                    )
                    .with_fix(format!("move it to the top: use {}", module.text)));
                }
            }
            _ => code = code.or(Some(stmt.span.line)),
        }
    }
    Ok(())
}

/// A `using`, and what it's for: None for how text shows values.
struct UsingOn {
    callee: Option<Callee>,
    settings: Vec<Setting>,
    line: usize,
}

struct Checker {
    imports: Imports,
    /// The line each library's `use` is on.
    use_lines: HashMap<String, usize>,
    scopes: Scopes,
    /// The `using` lines and blocks the code being checked may be under.
    usings_on: Vec<UsingOn>,
    info: Checked,
    /// Names that get a whole new value somewhere with a plain `=`. A `var`
    /// with one of these names could hold anything, so its type is unknown.
    reassigned: HashSet<String>,
    in_function: bool,
    loop_depth: usize,
    /// Inside a named section (which is a function by now).
    in_section: bool,
    /// Inside a `test` block.
    in_test: bool,
    /// Each test's name and the line it's on, so two can't share a name.
    test_names: HashMap<String, usize>,
    /// Every mistake so far.
    mistakes: Vec<RoveError>,
    /// Names made so far, to see at the end which were never used.
    made: Vec<Made>,
    /// The function each `let part = look.part` is another name for, by
    /// where that name is written.
    second_names: HashMap<Key, Callee>,
    /// Functions used as values, not only called.
    passed_around: HashSet<Key>,
    /// Values made with `let` that were given to a function.
    given: Vec<changes::Given>,
    /// Names after a dot that may be keys of a dictionary.
    keys_read: Vec<Name>,
    /// What fields and settings say they hold, by where they're read.
    said_at: HashMap<Key, Said>,
    /// What the values written out in a list or a dictionary are.
    parts_at: HashMap<Key, Ty>,
    /// What the function that's looked at next is given, one at a time.
    items: Option<Said>,
    /// The file only makes things, for other files to use. They can hand it
    /// values of types it can't see.
    library: bool,
    /// Notes found along the way.
    notes: Vec<RoveError>,
}

/// Does this file, or a library it uses, have a type with its own
/// operators? Then `a * 2` isn't a number for certain.
fn has_operators(statements: &[Stmt], imports: &Imports) -> bool {
    statements.iter().any(|s| matches!(&s.kind, StmtKind::Type(decl) if !decl.operators.is_empty()))
        || imports.values().any(|i| matches!(i, Import::Rove(offers) if offers.operators))
}

/// With `operators`, `+=` counts too: `var total = 0` can become a record
/// with `total += v`.
fn collect_reassigned(statements: &[Stmt], operators: bool, names: &mut HashSet<String>) {
    for stmt in statements {
        match &stmt.kind {
            StmtKind::Assign {
                target: Expr { kind: ExprKind::Name(name), .. }, op, ..
            } if operators || *op == AssignOp::Set => {
                names.insert(name.clone());
            }
            StmtKind::If { body, else_body, .. } => {
                collect_reassigned(body, operators, names);
                if let Some(else_body) = else_body {
                    collect_reassigned(else_body, operators, names);
                }
            }
            StmtKind::For { body, .. } | StmtKind::While { body, .. } => collect_reassigned(body, operators, names),
            StmtKind::Match { arms, .. } => {
                for arm in arms {
                    collect_reassigned(&arm.body, operators, names);
                }
            }
            StmtKind::Using { body: Some(body), .. } | StmtKind::Test { body, .. } => {
                collect_reassigned(body, operators, names)
            }
            StmtKind::Function(function) => collect_reassigned(&function.body, operators, names),
            _ => {}
        }
    }
}

/// The values written out in a case, as text to compare (so 1 and 1.0
/// are the same), with where each is.
fn literal_values(pattern: &Pattern) -> Vec<(String, Span)> {
    match &pattern.kind {
        PatternKind::Value(value) => {
            let shown = match &value.kind {
                ExprKind::Whole(n) => format!("{}", *n as f64),
                ExprKind::Decimal(d) => format!("{d}"),
                ExprKind::Unary { operand, .. } => match operand.kind {
                    ExprKind::Whole(n) => format!("{}", -(n as f64)),
                    ExprKind::Decimal(d) => format!("{}", -d),
                    _ => return Vec::new(),
                },
                _ => rove_reader::show::show_expr(value),
            };
            let shown = match &value.kind {
                ExprKind::Text(_) | ExprKind::Bool(_) | ExprKind::Nothing => shown,
                _ => shown.trim_end_matches(".0").to_string(),
            };
            vec![(shown, pattern.span)]
        }
        PatternKind::Either(options) => options.iter().flat_map(literal_values).collect(),
        _ => Vec::new(),
    }
}

fn error(message: impl Into<String>, span: Span) -> RoveError {
    RoveError::new(message, span)
}

impl Checker {
    /// A list that's certain to mix values with no order between them,
    /// like `[1, "a"]`: written out in full, or a `let` made from one.
    fn no_order(&mut self, expr: &Expr) -> Option<Ty> {
        match &expr.kind {
            ExprKind::List(items) => {
                let mut seen: Option<Ty> = None;
                for item in items {
                    let ty = match &item.kind {
                        ExprKind::Whole(_) | ExprKind::Decimal(_) => Ty::Number,
                        ExprKind::Text(_) | ExprKind::TextWithSlots(_) => Ty::Text,
                        ExprKind::Bool(_) => Ty::Bool,
                        ExprKind::Nothing => Ty::Nothing,
                        ExprKind::List(_) => Ty::List,
                        _ => return None,
                    };
                    match seen {
                        Some(other) if other != ty => return Some(Ty::Unknown),
                        _ => seen = Some(ty),
                    }
                }
                seen.filter(|ty| matches!(ty, Ty::Bool | Ty::Nothing) && items.len() > 1)
            }
            ExprKind::Name(name) => self.scopes.find(name).and_then(|e| e.no_order),
            _ => None,
        }
    }
}

/// The runtime has room for this many (RV_MOST_STAND_INS).
const MOST_STAND_INS: usize = 64;

fn lambda_arity(params: &[Param]) -> (usize, usize) {
    (params.iter().filter(|p| p.default.is_none()).count(), params.len())
}

/// Sure kind mistakes in calls to the built-in libraries, like files.read(5).
fn module_wants(module: &str, name: &str) -> &'static [Ty] {
    match (module, name) {
        ("math", _) => &[Ty::Number, Ty::Number, Ty::Number],
        ("files", "write" | "append" | "copy" | "move") => &[Ty::Text, Ty::Text],
        ("files", "wait_for_change") => &[Ty::Unknown, Ty::Number],
        ("files", _) => &[Ty::Text],
        ("time", _) => &[Ty::Number],
        ("system", "run") => &[Ty::Unknown, Ty::Dict],
        ("system", "run_all") => &[Ty::List, Ty::Number],
        ("system", "env") => &[Ty::Text],
        ("system", "exit") => &[Ty::Number],
        ("random", "pick" | "shuffle") => &[Ty::List],
        ("random", "token") => &[Ty::Number],
        ("random", _) => &[Ty::Number, Ty::Number],
        ("json", "parse") => &[Ty::Text],
        ("net", "listen") => &[Ty::Text, Ty::Number],
        ("net", "connect") => &[Ty::Text, Ty::Number, Ty::Number],
        ("net", "send" | "send_file" | "websocket" | "send_message") => &[Ty::Number, Ty::Text],
        ("net", "byte_size") => &[Ty::Text],
        ("net", "run") => &[Ty::Unknown, Ty::Dict],
        ("net", "ask") => &[Ty::Dict],
        ("net", "ready") => &[Ty::List, Ty::Number],
        ("net", _) => &[Ty::Number, Ty::Number],
        _ => &[],
    }
}

fn module_arg_types(module: &str, name: &str, types: &[Ty], args: &[Expr]) -> CheckResult<()> {
    let wanted = module_wants(module, name);
    for ((ty, arg), want) in types.iter().zip(args).zip(wanted) {
        if ty.is_known() && want.is_known() && ty != want {
            let saves = module == "files" && matches!(ty, Ty::Dict | Ty::List);
            let fix = if *want == Ty::Text && saves {
                "to save it and read it back later, put use json at the top and write json.text(...)"
            } else if *want == Ty::Text {
                "turn it into text first with text(...)"
            } else {
                ""
            };
            let err = error(format!("{module}.{name} needs {want} here, but this is {ty}."), arg.span);
            return Err(if fix.is_empty() { err } else { err.with_fix(fix) });
        }
    }
    Ok(())
}

/// Words C keeps for itself, which can't be a C function's name.
const C_KEYWORDS: [&str; 44] = [
    "auto",
    "break",
    "case",
    "char",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extern",
    "float",
    "for",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "register",
    "restrict",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "struct",
    "switch",
    "typedef",
    "union",
    "unsigned",
    "void",
    "volatile",
    "while",
    "_Bool",
    "_Complex",
    "_Imaginary",
    "bool",
    "true",
    "false",
    "main",
    "exit",
    "abort",
    "NULL",
];

/// A `c fn` line's names: the C name must be a real C function's, and the
/// name Rove calls it by mustn't hide one of Rove's own.
fn c_function_name(f: &CFunction) -> CheckResult<()> {
    let name = &f.name;
    if C_KEYWORDS.contains(&name.text.as_str()) || name.text.starts_with("rv_") || name.text.starts_with("RV")
    {
        return Err(error(
            format!("\"{}\" can't be the name of a C function to call from Rove.", name.text),
            name.span,
        )
        .with_fix("use the name of the C function you want, as its header spells it."));
    }
    let rove_name = &f.rove_name();
    if builtin(&rove_name.text).is_some() {
        let mut err =
            error(format!("{} is already one of Rove's own functions.", rove_name.text), rove_name.span);
        if f.rove_name.is_none() {
            err = err.with_fix(format!(
                "give the C one another name to call it by in Rove, with as:\n    c fn {}(...) -> ... as c_{}",
                name.text, name.text
            ));
        }
        return Err(err);
    }
    Ok(())
}

/// A `cpp fn` line: its file says which C++ header it's in, and making
/// and freeing objects have fixed shapes.
fn cpp_function(f: &CFunction, statements: &[Stmt]) -> CheckResult<()> {
    let has_header =
        statements.iter().any(|s| matches!(&s.kind, StmtKind::UseC { header: Some(_), cpp: true, .. }));
    if !has_header {
        return Err(error("a cpp fn line needs the C++ header it's declared in.", f.name.span)
            .with_fix("name the header at the top of the file, like:\n    use cpp \"motor.hpp\""));
    }
    for part in f.name.text.split(['.', ':']).filter(|p| !p.is_empty()) {
        if C_KEYWORDS.contains(&part) && part != "delete" {
            return Err(error(format!("\"{part}\" can't be part of a C++ name to call."), f.name.span));
        }
    }
    match f.cpp_method() {
        Some((_, "new")) => {
            if f.returns.as_ref().is_some_and(|r| r.text != "pointer") {
                return Err(error(
                    "making a C++ object gives back a pointer to it.",
                    f.returns.as_ref().unwrap().span,
                )
                .with_fix("leave out the -> part, or write -> pointer"));
            }
        }
        Some((_, "delete")) => {
            if !f.params.is_empty() || f.returns.is_some() {
                return Err(error(
                    "freeing a C++ object takes only the object, and gives back nothing.",
                    f.name.span,
                )
                .with_fix(format!("write it as: cpp fn {}()", f.name.text)));
            }
        }
        _ => {}
    }
    Ok(())
}

/// The kind of Rove value each C type takes.
fn c_type_wants(c_type: &str) -> Ty {
    match c_type {
        "text" => Ty::Text,
        "bool" => Ty::Bool,
        "pointer" => Ty::Unknown,
        _ => Ty::Number,
    }
}

impl Checker {
    /// `use c "header.h" <link: name>`: only at the top of a file, and
    /// `link` is its only setting.
    fn use_c(
        &mut self,
        span: Span,
        header: &Option<String>,
        settings: &[Setting],
        cpp: bool,
    ) -> CheckResult<()> {
        if self.in_function || self.scopes.depth() > 1 {
            return Err(error("use c goes at the top level of the file.", span));
        }
        if header.as_deref().is_some_and(|h| h.trim().is_empty() || h.contains(['"', '<', '>', '\n'])) {
            return Err(error("use c needs the header's file name, like use c \"math.h\".", span));
        }
        let mut links = Vec::new();
        let mut web = None;
        for setting in settings {
            if setting.name.text == "web" && !cpp {
                match &setting.value.kind {
                    ExprKind::Text(file) if file.ends_with(".js") && !file.contains(['<', '>', '\n']) => web = Some(file.clone()),
                    _ => {
                        return Err(error(
                            "web takes a JavaScript file in quotes, like <web: \"draw.js\">.",
                            setting.value.span,
                        ));
                    }
                }
                continue;
            }
            if setting.name.text != "link" {
                let mut err = error(
                    format!("use c doesn't have a setting called \"{}\".", setting.name.text),
                    setting.name.span,
                )
                .with_fix(if cpp {
                    "its one setting is link, the C library to link with, like <link: m>."
                } else {
                    "its settings are link, the C library to link with, like <link: m>, and web, the JavaScript file with the same functions for a browser."
                });
                if did_you_mean(&setting.name.text, ["link"]).is_some() {
                    err = err.with_pointer("did you mean \"link\"?");
                }
                return Err(err);
            }
            let library = match &setting.value.kind {
                ExprKind::Word(n) | ExprKind::Name(n) | ExprKind::Text(n) => n.clone(),
                _ => String::new(),
            };
            let fine = !library.is_empty()
                && library.chars().all(|c| c.is_ascii_alphanumeric() || "_.+-".contains(c))
                && !library.starts_with('-');
            if !fine {
                return Err(error(
                    "link takes a C library's name, like <link: m> or <link: \"pigpio\">.",
                    setting.value.span,
                ));
            }
            links.push(library);
        }
        if header.is_none() && links.is_empty() {
            return Err(error("use c needs a header, a library to link, or both.", span)
                .with_fix("like this:\n    use c \"math.h\" <link: m>"));
        }
        self.info.c_uses.push(CUse { header: header.clone(), links, cpp, web });
        Ok(())
    }

    /// A call to a `c fn`: the right number of values, and no value of a
    /// kind its C type can't take. Returns what the call gives back.
    fn c_call_types(
        &self,
        info: &CFnInfo,
        name_span: Span,
        args: &[Expr],
        arg_types: &[Ty],
    ) -> CheckResult<Ty> {
        if args.len() != info.params.len() {
            let names: Vec<&str> = info.params.iter().map(|(n, _)| n.as_str()).collect();
            return Err(error(
                format!(
                    "{} needs {} value(s) ({}), but got {}.",
                    info.rove_name,
                    names.len(),
                    names.join(", "),
                    args.len()
                ),
                name_span,
            ));
        }
        for ((param, c_type), (arg, &ty)) in info.params.iter().zip(args.iter().zip(arg_types)) {
            let wanted = c_type_wants(c_type);
            let wrong = match c_type.as_str() {
                "pointer" => {
                    matches!(
                        ty,
                        Ty::Number
                            | Ty::Text
                            | Ty::Bool
                            | Ty::List
                            | Ty::Dict
                            | Ty::Function
                            | Ty::Record(..)
                    )
                }
                _ => ty.is_known() && ty != wanted,
            };
            if wrong {
                let needs = if c_type == "pointer" { "a C pointer".to_string() } else { wanted.to_string() };
                return Err(error(
                    format!(
                        "{param} in {} is a C {c_type}, so it needs {needs}, but this is {ty}.",
                        info.rove_name
                    ),
                    arg.span,
                ));
            }
        }
        Ok(match info.returns.as_deref() {
            None => Ty::Nothing,
            Some("text") | Some("pointer") => Ty::Unknown, // can be nothing
            Some(c_type) => c_type_wants(c_type),
        })
    }
}

fn wrong_count(name: &str, required: usize, total: usize, got: usize, span: Span) -> RoveError {
    let wanted = if required == total { total.to_string() } else { format!("{required} to {total}") };
    error(
        format!("{name} needs {}, but got {got}.", values(&wanted, total)),
        Span::new(span.line, span.col, name.chars().count()),
    )
}

impl Checker {
    /// How many values a function value takes, when that's certain.
    fn arity_of(&self, expr: &Expr) -> Option<(usize, usize)> {
        match &expr.kind {
            ExprKind::Lambda { params, .. } => Some(lambda_arity(params)),
            ExprKind::Name(name) | ExprKind::Word(name) => match self.scopes.find(name) {
                Some(Entry { function: Some(k), .. }) => {
                    let f = &self.info.functions[&k];
                    Some((f.required, f.params.len()))
                }
                Some(Entry { second_name: Some(k), .. }) => {
                    let f = self.info.function(&self.second_names[&k]);
                    Some((f.required, f.params.len()))
                }
                Some(entry) => entry.arity,
                None => builtin(name).map(|b| (b.required_args(), b.max_args().unwrap_or(usize::MAX))),
            },
            _ => None,
        }
    }

    /// Functions handed to filter, map and <by: ...> get one value each time.
    pub(crate) fn takes_one_item(&self, func: &Expr, why: &str) -> CheckResult<()> {
        match self.arity_of(func) {
            Some((required, total)) if required > 1 || total < 1 => Err(error(
                format!(
                    "{why}, but this function needs {}.",
                    if required > 1 { format!("{required} values") } else { "none".into() }
                ),
                func.span,
            )
            .with_fix("give it exactly one parameter, like fn(x) = x * 2")),
            _ => Ok(()),
        }
    }
}

fn op_of(op: AssignOp) -> Option<BinaryOp> {
    match op {
        AssignOp::Set => None,
        AssignOp::Add => Some(BinaryOp::Add),
        AssignOp::Subtract => Some(BinaryOp::Subtract),
        AssignOp::Multiply => Some(BinaryOp::Multiply),
        AssignOp::Divide => Some(BinaryOp::Divide),
    }
}

#[cfg(test)]
mod tests;

/// Names people bring along from Python, JavaScript or C, with what Rove
/// writes instead. `called`: the name is used like a function.
fn word_from_other_languages(name: &str, called: bool) -> Option<String> {
    let fix = match name {
        "len" | "length" | "size" | "count" | "lenght" | "lengh" if called => {
            "Rove asks a list, text or dictionary for its length, like: items.length"
        }
        "range" if called => {
            "Rove makes a range with three dots, and it includes both ends: for i in 0...2 counts 0, 1 and 2."
        }
        "None" | "null" | "nil" | "undefined" | "NULL" | "Nil" => {
            "Rove calls the empty value nothing, like: let found = nothing"
        }
        "pass" => "Rove has no pass. In a function write return, and in a loop continue.",
        "True" | "TRUE" => "Rove writes true in small letters.",
        "False" | "FALSE" => "Rove writes false in small letters.",
        "str" | "String" | "string" | "toString" if called => "text(value) turns any value into text.",
        "int" | "parseInt" if called => {
            "number(\"42\") turns text into a number. To round a number down, put use math at the top and write math.floor(x)."
        }
        "sorted" if called => {
            "sort(items) gives the items in order, or sort(items) <order: high_first>. It changes the list itself when that's a var, and gives a copy when it's a let."
        }
        "float" | "parseFloat" | "Number" | "atoi" if called => {
            "number(\"42\") turns text into a number."
        }
        "println" | "printf" | "puts" | "echo" | "console" | "printLn" => {
            "Rove shows values with print(...), like: print(\"hi\")"
        }
        "raw_input" | "readline" | "readLine" | "scanf" | "prompt" if called => {
            "Rove asks for a line with input(...), like: let name = input(\"Name? \")"
        }
        _ => return None,
    };
    Some(fix.to_string())
}

/// "1 value", "2 values" or "1 to 3 values". `last` is the biggest number
/// in `wanted`, which decides between value and values.
fn values(wanted: &str, last: usize) -> String {
    if last == 1 {
        format!("{wanted} value")
    } else {
        format!("{wanted} values")
    }
}

/// What other languages call some of Rove's actions on lists, text and
/// dictionaries.
fn method_from_other_languages(name: &str) -> Option<&'static str> {
    Some(match name {
        "push" | "append" | "push_back" => "add",
        "indexOf" | "index" | "index_of" => "find",
        "includes" | "has" | "has_key" | "containsKey" => "contains",
        "strip" | "trimmed" => "trim",
        "toUpperCase" | "to_upper" | "toUpper" => "upper",
        "toLowerCase" | "to_lower" | "toLower" => "lower",
        "startsWith" => "starts_with",
        "endsWith" => "ends_with",
        "substring" | "substr" => "slice",
        "replaceAll" | "replace_all" => "replace",
        _ => return None,
    })
}
