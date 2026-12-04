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

mod info;
mod scope;
mod tags;
mod types;

use std::collections::{HashMap, HashSet};

use rove_library::catalog::{
    module_of, Method, Returns, CHANGING_METHODS, DICT_METHODS, LIST_METHODS, TEXT_METHODS,
};
use rove_library::{builtin, FORMAT_SETTINGS};
use rove_reader::ast::*;
use rove_reader::error::did_you_mean;
use rove_reader::{RoveError, Span};

pub use info::{
    interface, key, CFnInfo, CUse, Callee, Checked, FieldInfo, FnInfo, Import, Imports, Key, Kind,
    ModuleInterface, SettingInfo, TypeInfo,
};
use scope::{Entry, MadeWith, Scopes};
pub use types::described;
pub use types::Ty;

/// The kinds a field can be declared with, besides a type's name.
const FIELD_KINDS: [&str; 7] = ["number", "text", "bool", "list", "dict", "function", "any"];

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
/// about calls and functions; on failure, the first mistake it found.
pub fn check(program: &Program) -> CheckResult<Checked> {
    check_with(program, &Imports::new())
}

/// Check a file that may `use` the libraries in `imports`.
pub fn check_with(program: &Program, imports: &Imports) -> CheckResult<Checked> {
    let mut checker = Checker {
        imports: imports.clone(),
        use_lines: HashMap::new(),
        scopes: Scopes::default(),
        info: Checked::default(),
        reassigned: HashSet::new(),
        in_function: false,
        in_section: false,
        in_test: false,
        test_names: HashMap::new(),
        loop_depth: 0,
    };
    collect_reassigned(&program.statements, &mut checker.reassigned);
    uses_come_first(&program.statements)?;
    checker.block(&program.statements, None)?;
    Ok(checker.info)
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

struct Checker {
    imports: Imports,
    /// The line each library's `use` is on.
    use_lines: HashMap<String, usize>,
    scopes: Scopes,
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
}

fn collect_reassigned(statements: &[Stmt], names: &mut HashSet<String>) {
    for stmt in statements {
        match &stmt.kind {
            StmtKind::Assign {
                target: Expr { kind: ExprKind::Name(name), .. }, op: AssignOp::Set, ..
            } => {
                names.insert(name.clone());
            }
            StmtKind::If { body, else_body, .. } => {
                collect_reassigned(body, names);
                if let Some(else_body) = else_body {
                    collect_reassigned(else_body, names);
                }
            }
            StmtKind::For { body, .. } | StmtKind::While { body, .. } => collect_reassigned(body, names),
            StmtKind::Match { arms, .. } => {
                for arm in arms {
                    collect_reassigned(&arm.body, names);
                }
            }
            StmtKind::Using { body: Some(body), .. } | StmtKind::Test { body, .. } => {
                collect_reassigned(body, names)
            }
            StmtKind::Function(function) => collect_reassigned(&function.body, names),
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
    // ---- Statements ----

    /// Check a block in a new scope. `setup` defines names first, like a
    /// function's parameters or a loop's variable.
    fn block(&mut self, statements: &[Stmt], setup: Option<&dyn Fn(&mut Scopes)>) -> CheckResult<()> {
        self.scopes.push();
        if let Some(setup) = setup {
            setup(&mut self.scopes);
        }
        let result = self.block_in_scope(statements);
        self.scopes.pop();
        result
    }

    fn block_in_scope(&mut self, statements: &[Stmt]) -> CheckResult<()> {
        // Functions can be called above where they're written, so define
        // them all first. Their bodies are checked at the end of the block,
        // when every name the block makes is known.
        for stmt in statements {
            if let StmtKind::Type(decl) = &stmt.kind {
                if self.in_function || self.scopes.depth() > 1 {
                    return Err(error(
                        "type goes at the top level of the file, not inside a block.",
                        stmt.span,
                    ));
                }
                let k = key(decl.name.span);
                self.define(&decl.name, Entry::type_of(k))?;
                self.info.types.insert(k, TypeInfo::new(decl));
            }
        }
        for stmt in statements {
            if let StmtKind::CFunction(f) = &stmt.kind {
                if self.in_function || self.scopes.depth() > 1 {
                    return Err(error(
                        "c fn goes at the top level of the file, not inside a block.",
                        stmt.span,
                    ));
                }
                c_function_name(f)?;
                if f.cpp {
                    cpp_function(f, statements)?;
                }
                let rove_name = f.rove_name();
                let k = key(rove_name.span);
                self.define(&rove_name, Entry::c_function(k))?;
                self.info.c_functions.insert(k, CFnInfo::new(f));
            }
        }
        let mut functions = Vec::new();
        for stmt in statements {
            if let StmtKind::Function(function) = &stmt.kind {
                let k = key(function.name.span);
                if builtin(&function.name.text).is_some() {
                    return Err(error(
                        format!(
                            "\"{}\" is one of Rove's built-in functions, so a function can't take its name.",
                            function.name.text
                        ),
                        function.name.span,
                    )
                    .with_fix(format!("pick a different name, like my_{}", function.name.text)));
                }
                self.define(&function.name, Entry::function(k))?;
                self.info.functions.insert(k, FnInfo::new(function));
                functions.push(function);
            }
        }
        for stmt in statements {
            self.statement(stmt)?;
        }
        for function in functions {
            self.function_body(function)?;
        }
        Ok(())
    }

    fn define(&mut self, name: &Name, entry: Entry) -> CheckResult<()> {
        if let Some(line) = self.use_lines.get(&name.text).filter(|_| self.scopes.depth() == 1) {
            let message = if matches!(entry.made_with, MadeWith::Module) {
                format!("{} is already used, on line {line}.", name.text)
            } else {
                format!("\"{}\" is already the name of the library used on line {line}.", name.text)
            };
            return Err(error(message, name.span).with_fix(if matches!(entry.made_with, MadeWith::Module) {
                "one use line for each library is enough.".to_string()
            } else {
                "pick a different name.".to_string()
            }));
        }
        if self.scopes.defined_here(&name.text) && matches!(entry.made_with, MadeWith::Module) {
            return Err(error(
                format!(
                    "this file already has something called \"{}\", so a library can't use that name.",
                    name.text
                ),
                name.span,
            )
            .with_fix("rename the one in this file."));
        }
        if let Some(Entry { type_key: Some((line, _)), .. }) =
            self.scopes.find(&name.text).filter(|_| self.scopes.defined_here(&name.text))
        {
            return Err(error(format!("\"{}\" is already a type, on line {line}.", name.text), name.span)
                .with_fix("pick a different name."));
        }
        if self.scopes.defined_here(&name.text) {
            return Err(error(
                format!("there is already something called \"{}\" here.", name.text),
                name.span,
            )
            .with_fix(format!(
                "to change it, write {} = ... (without let or var),\nor pick a different name.",
                name.text
            )));
        }
        self.scopes.define(&name.text, entry);
        Ok(())
    }

    fn statement(&mut self, stmt: &Stmt) -> CheckResult<()> {
        match &stmt.kind {
            StmtKind::Let { name, value, can_change } => {
                let mut ty = self.expr(value)?;
                if *can_change && self.reassigned.contains(&name.text) {
                    ty = Ty::Unknown;
                }
                let made_with = if *can_change { MadeWith::Var } else { MadeWith::Let };
                let mut entry = Entry::value(made_with, ty);
                if !*can_change {
                    if let ExprKind::Lambda { params, .. } = &value.kind {
                        entry.arity = Some(lambda_arity(params));
                    }
                    entry.mixed_list = self.is_mixed_list(value);
                }
                self.define(name, entry)
            }
            StmtKind::Assign { target, op, value } => self.assign(target, *op, value),
            StmtKind::If { condition, body, else_body } => {
                self.expr(condition)?;
                self.block(body, None)?;
                if let Some(else_body) = else_body {
                    self.block(else_body, None)?;
                }
                Ok(())
            }
            StmtKind::For { name, items, body } => {
                let item_ty = match (&items.kind, self.expr(items)?) {
                    (ExprKind::Range { .. }, _) => Ty::Number,
                    (_, Ty::Text) => Ty::Text,
                    (_, ty @ (Ty::Number | Ty::Bool | Ty::Nothing | Ty::Function)) => {
                        return Err(error(
                            format!(
                                "for can only walk through a list, a range, text or a dictionary, not {ty}."
                            ),
                            items.span,
                        ))
                    }
                    _ => Ty::Unknown,
                };
                let item_ty = if self.reassigned.contains(&name.text) { Ty::Unknown } else { item_ty };
                self.loop_depth += 1;
                let name_text = name.text.clone();
                let result = self.block(
                    body,
                    Some(&move |scopes: &mut Scopes| {
                        scopes.define(&name_text, Entry::value(MadeWith::Var, item_ty))
                    }),
                );
                self.loop_depth -= 1;
                result
            }
            StmtKind::While { condition, body } => {
                self.expr(condition)?;
                self.loop_depth += 1;
                let result = self.block(body, None);
                self.loop_depth -= 1;
                result
            }
            StmtKind::Match { subject, arms } => self.match_statement(subject, arms),
            StmtKind::Section { .. } => unreachable!("sections are lowered to functions first"),
            StmtKind::Test { name, body } => {
                if self.in_test {
                    return Err(error("a test can't go inside another test.", stmt.span));
                }
                if let Some(line) = self.test_names.insert(name.clone(), stmt.span.line) {
                    return Err(error(
                        format!("there is already a test called \"{name}\", on line {line}."),
                        stmt.span,
                    )
                    .with_fix("give each test its own name, so rove test can find it."));
                }
                if self.in_function && !self.in_section {
                    return Err(error(
                        "a test goes at the top level of the file or inside a named section, not inside a function.",
                        stmt.span,
                    )
                    .with_fix("move it out of the function, under it."));
                }
                let saved = (self.in_test, self.loop_depth);
                self.in_test = true;
                self.loop_depth = 0;
                let result = self.block(body, None);
                (self.in_test, self.loop_depth) = saved;
                result
            }
            StmtKind::Expect { condition } => {
                if !self.in_test {
                    return Err(error("expect goes inside a test.", stmt.span)
                        .with_fix("like this:\n    test \"adding works\":\n        expect add(2, 3) == 5"));
                }
                match self.expr(condition)? {
                    Ty::Unknown | Ty::Bool => Ok(()),
                    ty => {
                        Err(error(format!("expect needs true or false, but this is {ty}."), condition.span)
                            .with_fix("compare it with something, like expect x == 5"))
                    }
                }
            }
            StmtKind::Type(decl) => self.type_statement(decl),
            StmtKind::CFunction(_) => Ok(()), // defined at the start of its block
            StmtKind::UseC { header, settings, cpp } => self.use_c(stmt.span, header, settings, *cpp),
            StmtKind::Function(_) => Ok(()), // checked at the end of its block
            StmtKind::Return { value } => {
                if self.in_test {
                    return Err(error("return can't be used inside a test.", stmt.span)
                        .with_fix("a test ends by itself at its last line."));
                }
                if !self.in_function {
                    return Err(error("return can only be used inside a function.", stmt.span));
                }
                if let Some(value) = value {
                    self.expr(value)?;
                }
                Ok(())
            }
            StmtKind::Break | StmtKind::Continue => {
                if self.loop_depth == 0 {
                    let word = if matches!(stmt.kind, StmtKind::Break) { "break" } else { "continue" };
                    return Err(error(format!("{word} can only be used inside a loop."), stmt.span));
                }
                Ok(())
            }
            StmtKind::Using { feature, settings, body, .. } => {
                let callee = self.using_target(feature)?;
                match &callee {
                    Some(callee) => {
                        let owner = self.info.name_of(callee);
                        let declared = self.info.settings_of(callee);
                        self.check_tag(&owner, &declared, settings)?;
                    }
                    None => {
                        let declared: Vec<SettingInfo> =
                            FORMAT_SETTINGS.iter().map(SettingInfo::from_builtin).collect();
                        self.check_tag("text formatting", &declared, settings)?;
                    }
                }
                self.info.usings.insert(key(stmt.span), callee);
                match body {
                    Some(body) => self.block(body, None),
                    None => Ok(()),
                }
            }
            StmtKind::Use { module } => {
                if self.in_function || self.scopes.depth() > 1 {
                    return Err(error("use goes at the top of the file, not inside a block.", stmt.span)
                        .with_fix(format!("move it to the top: use {}", module.text)));
                }
                if !self.imports.contains_key(&module.text) {
                    return Err(error(
                        format!("I can't find a library called \"{}\".", module.text),
                        module.span,
                    ));
                }
                self.define(module, Entry::value(MadeWith::Module, Ty::Unknown))?;
                self.use_lines.insert(module.text.clone(), module.span.line);
                Ok(())
            }
            StmtKind::Expr(expr) => {
                self.expr(expr)?;
                self.sort_in_place(expr)
            }
        }
    }

    fn is_module(&self, name: &str) -> bool {
        self.scopes.find(name).is_some_and(|e| e.made_with == MadeWith::Module)
    }

    /// Everything a library offers, for "did you mean".
    fn module_names(&self, module: &str) -> Vec<String> {
        match &self.imports[module] {
            Import::Builtin(m) => m
                .functions
                .iter()
                .map(|f| f.name.to_string())
                .chain(m.constants.iter().map(|c| c.0.to_string()))
                .collect(),
            Import::Rove(i) => i
                .functions
                .keys()
                .cloned()
                .chain(i.values.iter().cloned())
                .chain(i.types.keys().cloned())
                .collect(),
        }
    }

    fn not_in_module(&self, module: &str, name: &Name) -> RoveError {
        let mut names = self.module_names(module);
        names.sort();
        let err = error(format!("{module} doesn't have anything called \"{}\".", name.text), name.span);
        match did_you_mean(&name.text, names.iter().map(String::as_str)) {
            Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
            None => err.with_fix(format!("what {module} has: {}", names.join(", "))),
        }
    }

    /// The function `module.name`, for a call.
    fn module_function(&mut self, module: &str, name: &Name) -> CheckResult<Callee> {
        match &self.imports[module] {
            Import::Builtin(m) => match m.function(&name.text) {
                Some(b) => Ok(Callee::Builtin(b)),
                None if m.constant(&name.text).is_some() => Err(error(
                    format!("{module}.{} is a number, not a function, so it can't be called.", name.text),
                    name.span,
                )),
                None => Err(self.not_in_module(module, name)),
            },
            Import::Rove(i) => match i.functions.get(&name.text) {
                Some(info) => {
                    let unit = i.unit;
                    self.info.imported.insert((unit, name.text.clone()), info.clone());
                    Ok(Callee::Module { unit, name: name.text.clone() })
                }
                None if i.values.contains(&name.text) => Err(error(
                    format!("{module}.{} is a value, not a function you can call by name.", name.text),
                    name.span,
                )
                .with_fix(format!(
                    "if it holds a function, keep it in a name first: let f = {module}.{}",
                    name.text
                ))),
                None => Err(self.not_in_module(module, name)),
            },
        }
    }

    /// `module.name` used as a value.
    fn module_value(&self, module: &str, name: &Name) -> CheckResult<Ty> {
        match &self.imports[module] {
            Import::Builtin(m) => {
                if m.function(&name.text).is_some() {
                    Ok(Ty::Function)
                } else if m.constant(&name.text).is_some() {
                    Ok(Ty::Number)
                } else {
                    Err(self.not_in_module(module, name))
                }
            }
            Import::Rove(i) => {
                if i.types.contains_key(&name.text) {
                    Err(error(
                        format!(
                            "{module}.{0} is a type. To make one, call it, like {module}.{0}(...).",
                            name.text
                        ),
                        name.span,
                    ))
                } else if i.functions.contains_key(&name.text) {
                    Ok(Ty::Function)
                } else if i.values.contains(&name.text) {
                    Ok(Ty::Unknown)
                } else {
                    Err(self.not_in_module(module, name))
                }
            }
        }
    }

    /// What `using NAME` refers to. `using text` means the settings for
    /// values shown inside `{ }`.
    fn using_target(&mut self, feature: &Name) -> CheckResult<Option<Callee>> {
        if let Some(entry) = self.scopes.find(&feature.text) {
            if let Some(k) = entry.function {
                return Ok(Some(Callee::User(k)));
            }
            return Err(error(
                format!("\"{}\" isn't a function, so it has no settings to use.", feature.text),
                feature.span,
            )
            .with_fix("using works with functions, like: using sort <order: high_first>"));
        }
        if feature.text == "text" {
            return Ok(None);
        }
        if let Some(b) = builtin(&feature.text) {
            return Ok(Some(Callee::Builtin(b)));
        }
        let mut functions = self.scopes.function_names();
        functions.extend(
            rove_library::BUILTINS.iter().filter(|b| !b.settings.is_empty()).map(|b| b.name.to_string()),
        );
        functions.push("text".into());
        let err = error(format!("I don't know a function called \"{}\".", feature.text), feature.span)
            .with_fix("using works with functions that have settings, like: using sort <order: high_first>");
        Err(match did_you_mean(&feature.text, functions.iter().map(String::as_str)) {
            Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
            None => err,
        })
    }

    fn function_body(&mut self, function: &Function) -> CheckResult<()> {
        let saved = (self.in_function, self.loop_depth, self.in_section, self.in_test);
        self.in_function = true;
        self.loop_depth = 0;
        self.in_section = function.name.text.starts_with('<');
        self.in_test = false;
        self.scopes.push();
        let result = self.function_in_scope(function);
        self.scopes.pop();
        (self.in_function, self.loop_depth, self.in_section, self.in_test) = saved;
        result
    }

    fn function_in_scope(&mut self, function: &Function) -> CheckResult<()> {
        self.params(&function.params)?;
        if !function.settings.is_empty() {
            self.scopes.define("settings", Entry::settings(key(function.name.span)));
        }
        let mut reassigned = HashSet::new();
        collect_reassigned(&function.body, &mut reassigned);
        let wider = &self.reassigned | &reassigned;
        let saved = std::mem::replace(&mut self.reassigned, wider);
        let result = self.block_in_scope(&function.body);
        self.reassigned = saved;
        result
    }

    fn match_statement(&mut self, subject: &Expr, arms: &[MatchArm]) -> CheckResult<()> {
        let subject_ty = self.expr(subject)?;
        // The line of a case above that fits everything, and the values
        // cases above already fit.
        let mut catch_all: Option<usize> = None;
        let mut seen: Vec<(String, usize)> = Vec::new();
        for arm in arms {
            let pattern = &arm.pattern;
            if let Some(line) = catch_all {
                return Err(error(
                    format!("this case can never be reached: the case on line {line} above fits everything."),
                    pattern.span,
                )
                .with_fix("move this case above it, or remove it."));
            }
            self.check_pattern(pattern, subject_ty)?;
            let names = pattern.names();
            for (i, name) in names.iter().enumerate() {
                if names[..i].iter().any(|n| n.text == name.text) {
                    return Err(error(format!("{} is used twice in this case.", name.text), name.span)
                        .with_fix("give each part its own name, or use _ for a part you don't need."));
                }
            }
            if let (PatternKind::Bind(name), None) = (&pattern.kind, &arm.guard) {
                if self.scopes.find(&name.text).is_some() {
                    return Err(error(
                        format!(
                            "\"{0}\" already means something here, but a name on its own as a case fits everything \
                             and makes a new {0}.",
                            name.text
                        ),
                        name.span,
                    )
                    .with_fix(format!("to compare with it, write:  n if n == {} => ...", name.text)));
                }
            }
            for value in literal_values(pattern) {
                if let Some((_, line)) = seen.iter().find(|(v, _)| *v == value.0) {
                    return Err(error(
                        format!("{} is already a case, on line {line}, so this one is never used.", value.0),
                        value.1,
                    ));
                }
                if arm.guard.is_none() {
                    seen.push((value.0, value.1.line));
                }
            }
            if arm.guard.is_none() && matches!(pattern.kind, PatternKind::Anything | PatternKind::Bind(_)) {
                catch_all = Some(pattern.span.line);
            }
            // true and false together cover every true/false value.
            if subject_ty == Ty::Bool && ["true", "false"].iter().all(|b| seen.iter().any(|(v, _)| v == b)) {
                catch_all = Some(pattern.span.line);
            }
            self.scopes.push();
            let result = (|| {
                for name in pattern.names() {
                    self.define(name, Entry::value(MadeWith::Var, Ty::Unknown))?;
                }
                if let Some(guard) = &arm.guard {
                    self.expr(guard)?;
                }
                self.block_in_scope(&arm.body)
            })();
            self.scopes.pop();
            result?;
        }
        Ok(())
    }

    /// A case that can never fit the value being matched is a mistake, and
    /// so is one that names a type or field that doesn't exist.
    fn check_pattern(&mut self, pattern: &Pattern, subject: Ty) -> CheckResult<()> {
        let kind_of = |e: &Expr| match &e.kind {
            ExprKind::Whole(_) | ExprKind::Decimal(_) | ExprKind::Unary { .. } => Ty::Number,
            ExprKind::Text(_) => Ty::Text,
            ExprKind::Bool(_) => Ty::Bool,
            _ => Ty::Nothing,
        };
        let ty = match &pattern.kind {
            PatternKind::Value(value) => kind_of(value),
            PatternKind::Range(low, high) => {
                if kind_of(low) != Ty::Number || kind_of(high) != Ty::Number {
                    return Err(error(
                        "a range in a case only works with numbers, like 1...5.",
                        pattern.span,
                    ));
                }
                if let (Some(a), Some(b)) = (number_value(low), number_value(high)) {
                    if a > b {
                        return Err(error(
                            "a range in a case goes from the low number to the high one, so this one fits nothing.",
                            pattern.span,
                        )
                        .with_fix(format!(
                            "write it low to high:  {}...{}",
                            rove_reader::show::show_expr(high),
                            rove_reader::show::show_expr(low)
                        )));
                    }
                }
                Ty::Number
            }
            PatternKind::List { items, .. } => {
                for item in items {
                    self.check_pattern(item, Ty::Unknown)?;
                }
                Ty::List
            }
            PatternKind::Record { module: None, type_name, fields }
                if matches!(type_name.text.as_str(), "ok" | "err")
                    && self.scopes.find(&type_name.text).is_none() =>
            {
                // A result: ok(value) or err(message), holding one thing.
                if fields.len() != 1 {
                    return Err(error(
                        format!("{}(...) holds one value, like {}(x).", type_name.text, type_name.text),
                        pattern.span,
                    ));
                }
                return self.check_pattern(&fields[0].1, Ty::Unknown);
            }
            PatternKind::Record { module, type_name, fields } => {
                let callee = self.type_named(module.as_ref(), type_name)?;
                let info = self.info.type_info(&callee).cloned().expect("type_named records it");
                self.info.patterns.insert(key(pattern.span), callee.clone());
                for (field, inner) in fields {
                    let Some(declared) = info.field(&field.text) else {
                        return Err(self.no_such_field(&info, field));
                    };
                    let field_ty = self.kind_ty(declared.kind.as_deref());
                    self.check_pattern(inner, field_ty)?;
                }
                match callee {
                    Callee::Type(k) => Ty::Record(k, leak(&info.name)),
                    _ => return Ok(()),
                }
            }
            PatternKind::Either(options) => {
                for option in options {
                    self.check_pattern(option, subject)?;
                }
                return Ok(());
            }
            PatternKind::Anything | PatternKind::Bind(_) => return Ok(()),
        };
        if subject == Ty::Unknown || ty == subject {
            return Ok(());
        }
        Err(error(
            format!("this case can never fit: the value being matched is {}, but this is {}.", subject, ty),
            pattern.span,
        ))
    }

    // ---- Types ----

    /// The type called `name` (or `module.name`).
    fn type_named(&mut self, module: Option<&Name>, name: &Name) -> CheckResult<Callee> {
        if let Some(module) = module {
            if !self.is_module(&module.text) {
                return Err(error(
                    format!("there's no library called \"{}\" here.", module.text),
                    module.span,
                )
                .with_fix(format!("bring it in at the top of the file:  use {}", module.text)));
            }
            if let Import::Rove(i) = &self.imports[&module.text] {
                if let Some(info) = i.types.get(&name.text) {
                    let unit = i.unit;
                    self.info.imported_types.insert((unit, name.text.clone()), info.clone());
                    return Ok(Callee::ModuleType { unit, name: name.text.clone() });
                }
            }
            return Err(self.not_in_module(&module.text, name));
        }
        if let Some(Entry { type_key: Some(k), .. }) = self.scopes.find(&name.text) {
            return Ok(Callee::Type(k));
        }
        let names = self.scopes.type_names();
        let err = error(format!("I don't know a type called \"{}\".", name.text), name.span);
        Err(match did_you_mean(&name.text, names.iter().map(String::as_str)) {
            Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
            None => {
                err.with_fix(format!("make it first, like:\n    type {}:\n        name: text", name.text))
            }
        })
    }

    /// Does any type this file can see have a field called `name`?
    fn any_type_has_field(&self, name: &str) -> bool {
        self.info.types.values().any(|t| t.field(name).is_some())
            || self.imports.values().any(|i| match i {
                Import::Rove(m) => m.types.values().any(|t| t.field(name).is_some()),
                Import::Builtin(_) => false,
            })
    }

    fn no_such_field(&self, info: &TypeInfo, field: &Name) -> RoveError {
        let names: Vec<&str> = info.fields.iter().map(|f| f.name.as_str()).collect();
        let err = error(format!("{} doesn't have a field called \"{}\".", info.name, field.text), field.span);
        match did_you_mean(&field.text, names.iter().copied()) {
            Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
            None => err.with_fix(format!("the fields of {} are: {}", info.name, names.join(", "))),
        }
    }

    /// The type a field of this kind holds, as far as the checker knows.
    fn kind_ty(&self, kind: Option<&str>) -> Ty {
        match kind {
            Some("number") => Ty::Number,
            Some("text") => Ty::Text,
            Some("bool") => Ty::Bool,
            Some("list") => Ty::List,
            Some("dict") => Ty::Dict,
            Some("function") => Ty::Function,
            Some(name) => match self.scopes.find(name) {
                Some(Entry { type_key: Some(k), .. }) => Ty::Record(k, leak(name)),
                _ => Ty::Unknown,
            },
            None => Ty::Unknown,
        }
    }

    /// The fields of a `type` line: their kinds must exist, and defaults
    /// are checked like any value.
    fn type_statement(&mut self, decl: &TypeDecl) -> CheckResult<()> {
        // A default can use the fields above it, like `height = width`.
        self.scopes.push();
        let result = self.type_fields(decl);
        self.scopes.pop();
        result
    }

    fn type_fields(&mut self, decl: &TypeDecl) -> CheckResult<()> {
        for field in &decl.fields {
            if let Some(kind) = &field.kind {
                let known = FIELD_KINDS.contains(&kind.text.as_str())
                    || matches!(self.scopes.find(&kind.text), Some(Entry { type_key: Some(_), .. }));
                if !known {
                    let mut options: Vec<String> = FIELD_KINDS.iter().map(|k| k.to_string()).collect();
                    options.extend(self.scopes.type_names());
                    let err = error(format!("I don't know the kind \"{}\".", kind.text), kind.span);
                    return Err(match did_you_mean(&kind.text, options.iter().map(String::as_str)) {
                        Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
                        None => {
                            err.with_fix(format!("a field can hold: {}, or a type", FIELD_KINDS.join(", ")))
                        }
                    });
                }
            }
            if let Some(default) = &field.default {
                let ty = self.expr(default)?;
                let want = self.kind_ty(field.kind.as_ref().map(|k| k.text.as_str()));
                if kind_clash(want, ty) {
                    return Err(error(
                        format!("{} should be {want}, but its default is {ty}.", field.name.text),
                        default.span,
                    ));
                }
            }
            let ty = self.kind_ty(field.kind.as_ref().map(|k| k.text.as_str()));
            self.define(&field.name, Entry::value(MadeWith::Var, ty))?;
        }
        Ok(())
    }

    /// `Player(name: "Zed")`: every field is given or has a default, no
    /// field is given twice, and values are the right kind when that's sure.
    fn construct(
        &mut self,
        call: &Expr,
        callee: Callee,
        name_span: Span,
        args: &[Expr],
        arg_types: &[Ty],
        tag: Option<(&[Setting], Span)>,
    ) -> CheckResult<Ty> {
        let info = self.info.type_info(&callee).cloned().expect("known type");
        if let Some((_, tag_span)) = tag {
            return Err(error(
                format!("making {} doesn't have any settings.", described(&info.name)),
                tag_span,
            )
            .with_fix("remove this tag."));
        }
        let mut given: Vec<Option<Span>> = vec![None; info.fields.len()];
        for (i, arg) in args.iter().enumerate() {
            let (index, span) = match &arg.kind {
                ExprKind::Named { name, .. } => match info.fields.iter().position(|f| f.name == name.text) {
                    Some(index) => (index, name.span),
                    None => return Err(self.no_such_field(&info, name)),
                },
                _ => {
                    if i >= info.fields.len() {
                        return Err(error(
                            format!(
                                "{} has {} field(s), but got {} values.",
                                info.name,
                                info.fields.len(),
                                args.len()
                            ),
                            arg.span,
                        ));
                    }
                    (i, arg.span)
                }
            };
            if given[index].is_some() {
                return Err(error(format!("{} is given twice.", info.fields[index].name), span));
            }
            given[index] = Some(span);
            let want = self.kind_ty(info.fields[index].kind.as_deref());
            let ty = arg_types[i];
            if kind_clash(want, ty) {
                return Err(error(
                    format!(
                        "{}'s {} should be {want}, but this is {ty}.",
                        info.name, info.fields[index].name
                    ),
                    span,
                ));
            }
        }
        let missing: Vec<&str> = info
            .fields
            .iter()
            .zip(&given)
            .filter(|(f, g)| g.is_none() && !f.has_default)
            .map(|(f, _)| f.name.as_str())
            .collect();
        if !missing.is_empty() {
            let example: Vec<String> = missing.iter().map(|m| format!("{m}: ...")).collect();
            return Err(error(
                format!("making {} needs {}.", described(&info.name), missing.join(" and ")),
                name_span,
            )
            .with_fix(format!("like this: {}({})", info.name, example.join(", "))));
        }
        self.info.calls.insert(key(call.span), callee.clone());
        Ok(match callee {
            Callee::Type(k) => Ty::Record(k, leak(&info.name)),
            _ => Ty::Unknown,
        })
    }

    /// Parameters can change, and a default can use the ones before it.
    fn params(&mut self, params: &[Param]) -> CheckResult<()> {
        for param in params {
            if let Some(default) = &param.default {
                self.expr(default)?;
            }
            self.define(&param.name, Entry::value(MadeWith::Var, Ty::Unknown))?;
        }
        Ok(())
    }

    fn assign(&mut self, target: &Expr, op: AssignOp, value: &Expr) -> CheckResult<()> {
        let value_ty = self.expr(value)?;
        match &target.kind {
            ExprKind::Name(name) => {
                let Some(entry) = self.scopes.find(name) else {
                    if builtin(name).is_some() {
                        return Err(error(
                            format!("\"{name}\" is a built-in function, so it can't change."),
                            target.span,
                        )
                        .with_fix(format!("pick a different name, like: var my_{name} = ...")));
                    }
                    return Err(error(format!("\"{name}\" doesn't exist yet."), target.span)
                        .with_fix(format!("create it first with: var {name} = ...")));
                };
                match entry.made_with {
                    MadeWith::Var => {}
                    MadeWith::Let => {
                        return Err(error(
                            format!("\"{name}\" was made with let, so it can't change."),
                            target.span,
                        )
                        .with_fix(format!(
                            "if it needs to change, make it with var instead of let:\n    var {name} = ..."
                        )))
                    }
                    MadeWith::Fn => {
                        return Err(error(
                            format!("\"{name}\" is a function, so it can't change."),
                            target.span,
                        )
                        .with_fix("to keep a value that changes, make one with var."))
                    }
                    MadeWith::Module => {
                        return Err(error(
                            format!("\"{name}\" is a library, so it can't change."),
                            target.span,
                        ))
                    }
                    MadeWith::Type => {
                        return Err(error(format!("\"{name}\" is a type, so it can't change."), target.span))
                    }
                    MadeWith::CFn => {
                        return Err(error(format!("\"{name}\" is a C function, so it can't change."), target.span))
                    }
                    MadeWith::Settings => {
                        return Err(error("settings can't be changed inside the function.", target.span)
                            .with_fix(
                                "the caller picks them with a tag, like greet(\"Mia\") <style: formal>",
                            ))
                    }
                }
                if let Some(binary) = op_of(op) {
                    self.binary_types(binary, entry.ty, value_ty, target.span, value)?;
                }
                Ok(())
            }
            ExprKind::Index { target: items, index } => {
                if let Some(name) = self.locked(items) {
                    return Err(error(
                        format!("\"{name}\" was made with let, so its items can't change."),
                        root_span(items),
                    )
                    .with_fix(format!(
                        "if it needs to change, make it with var instead of let:\n    var {name} = ..."
                    )));
                }
                let items_ty = self.expr(items)?;
                let index_ty = self.expr(index)?;
                self.index_types(items_ty, index_ty, target.span)?;
                if items_ty == Ty::Text {
                    return Err(error("text can't be changed one letter at a time.", target.span)
                        .with_fix("build new text instead, with + or {}"));
                }
                Ok(())
            }
            ExprKind::Field { target: record, name } => {
                if let ExprKind::Name(module) = &record.kind {
                    if self.is_module(module) {
                        return Err(error(
                            format!("{module}.{} belongs to the {module} library, so it can't be changed here.", name.text),
                            target.span,
                        ));
                    }
                }
                if let Some(locked) = self.locked(record) {
                    return Err(error(
                        format!("\"{locked}\" was made with let, so its fields can't change."),
                        root_span(record),
                    )
                    .with_fix(format!(
                        "if it needs to change, make it with var instead of let:\n    var {locked} = ..."
                    )));
                }
                let field_ty = self.field(record, name)?;
                if let Some(binary) = op_of(op) {
                    self.binary_types(binary, field_ty, value_ty, target.span, value)?;
                } else if kind_clash(field_ty, value_ty) {
                    return Err(error(format!("{} should be {field_ty}, but this is {value_ty}.", name.text), value.span));
                }
                Ok(())
            }
            _ => Err(error(
                "I can only store a value in a name, a list position or a field, like x = 1, items[0] = 1 or p.score = 1.",
                target.span,
            )),
        }
    }

    /// The name of the `let` that `expr` is, or is an item inside of, like
    /// `xs` for `xs[0][1]`. A list made with let can't change.
    fn locked(&self, expr: &Expr) -> Option<String> {
        match &expr.kind {
            ExprKind::Name(name) => {
                let entry = self.scopes.find(name)?;
                matches!(entry.made_with, MadeWith::Let).then(|| name.clone())
            }
            ExprKind::Index { target, .. } => self.locked(target),
            ExprKind::Field { target, .. } if !matches!(&target.kind, ExprKind::Name(m) if self.is_module(m)) => {
                self.locked(target)
            }
            _ => None,
        }
    }

    /// `sort(xs)` on its own line sorts xs in place, which a let list can't
    /// allow. (Used as a value, it gives back a sorted copy instead.)
    fn sort_in_place(&self, expr: &Expr) -> CheckResult<()> {
        let ExprKind::Call { args, .. } = &expr.kind else { return Ok(()) };
        // random.shuffle works the same way.
        let (shown, copy) = match self.info.calls.get(&key(expr.span)) {
            Some(Callee::Builtin(b)) if b.name == "sort" && module_of(b).is_none() => ("sort", "sorted"),
            Some(Callee::Builtin(b)) if b.name == "shuffle" => ("random.shuffle", "shuffled"),
            _ => return Ok(()),
        };
        let Some(name) = args.first().and_then(|a| self.locked(a)) else { return Ok(()) };
        Err(error(format!("\"{name}\" was made with let, so {shown} can't change it in place."), expr.span)
            .with_fix(format!(
                "make it with var, or keep the {copy} copy:\n    let {copy} = {shown}({name})"
            )))
    }

    // ---- Expressions ----

    fn expr(&mut self, expr: &Expr) -> CheckResult<Ty> {
        Ok(match &expr.kind {
            ExprKind::Whole(_) | ExprKind::Decimal(_) => Ty::Number,
            ExprKind::Text(_) => Ty::Text,
            ExprKind::TextWithSlots(parts) => {
                for part in parts {
                    if let TextPart::Slot { expr, format } = part {
                        let ty = self.expr(expr)?;
                        let declared: Vec<SettingInfo> =
                            FORMAT_SETTINGS.iter().map(SettingInfo::from_builtin).collect();
                        self.check_tag("text formatting", &declared, format)?;
                        if ty.is_known() && ty != Ty::Number && format.iter().any(|s| s.name.text == "digits") {
                            return Err(error(
                                format!("<digits: ...> only works on numbers, but this is {ty}."),
                                expr.span,
                            ));
                        }
                    }
                }
                Ty::Text
            }
            ExprKind::Bool(_) => Ty::Bool,
            ExprKind::Nothing => Ty::Nothing,
            ExprKind::Name(name) => self.name(name, expr.span)?,
            ExprKind::Word(word) => {
                return Err(error(format!("\"{word}\" only makes sense as a setting's choice."), expr.span))
            }
            ExprKind::List(items) => {
                for item in items {
                    self.expr(item)?;
                }
                Ty::List
            }
            ExprKind::Dict(pairs) => {
                let mut written: Vec<String> = Vec::new();
                for (key, value) in pairs {
                    if matches!(key.kind, ExprKind::Text(_) | ExprKind::Whole(_) | ExprKind::Bool(_)) {
                        let shown = rove_reader::show::show_expr(key);
                        if written.contains(&shown) {
                            return Err(error(format!("the key {shown} is written twice in this dictionary."), key.span)
                                .with_fix("keep one of them: a key holds only one value."));
                        }
                        written.push(shown);
                    }
                    let key_ty = self.expr(key)?;
                    self.dict_key_type(key_ty, key.span)?;
                    self.expr(value)?;
                }
                Ty::Dict
            }
            ExprKind::Unary { op, operand } => {
                let ty = self.expr(operand)?;
                match op {
                    UnaryOp::Not => Ty::Bool,
                    UnaryOp::Negative => {
                        if ty.is_known() && ty != Ty::Number {
                            return Err(error(format!("I can't make {ty} negative."), expr.span));
                        }
                        Ty::Number
                    }
                }
            }
            ExprKind::Binary { op, left, right } => {
                let left_ty = self.expr(left)?;
                let right_ty = self.expr(right)?;
                self.binary_types(*op, left_ty, right_ty, expr.span, right)?
            }
            ExprKind::Range { start, end } => {
                for side in [start, end] {
                    let ty = self.expr(side)?;
                    if ty.is_known() && ty != Ty::Number {
                        return Err(error(format!("a range like 1...5 needs whole numbers, but got {ty}."), expr.span));
                    }
                    if let ExprKind::Decimal(n) = side.kind {
                        if n.fract() != 0.0 {
                            return Err(error(format!("a range like 1...5 needs whole numbers, but got {n}."), side.span));
                        }
                    }
                }
                Ty::List
            }
            ExprKind::Call { func, args } => self.call(expr, func, args, None)?,
            ExprKind::Tagged { expr: inner, settings } => match &inner.kind {
                ExprKind::Call { func, args } => self.call(inner, func, args, Some((settings, expr.span)))?,
                _ => {
                    return Err(error("a settings tag needs to come right after a function call.", expr.span).with_fix(
                        "put it on a call, like sort(x) <order: high_first>,\nor on a value inside text, like \"{x <digits: 1>}\".",
                    ))
                }
            },
            ExprKind::Index { target, index } => {
                let target_ty = self.expr(target)?;
                let index_ty = self.expr(index)?;
                self.index_types(target_ty, index_ty, expr.span)?;
                if target_ty == Ty::Text {
                    Ty::Text
                } else {
                    Ty::Unknown
                }
            }
            ExprKind::Field { target, name } => self.field(target, name)?,
            ExprKind::Try(inner) => {
                let ty = self.expr(inner)?;
                if ty.is_known() && ty != Ty::Nothing {
                    return Err(error(
                        format!("? passes an err(...) or nothing up to the caller, but this is always {ty}, so ? does nothing here."),
                        expr.span,
                    ));
                }
                Ty::Unknown
            }
            ExprKind::Named { name, .. } => {
                return Err(error(
                    format!("only a type's fields can be given by name, like Player({}: ...).", name.text),
                    name.span,
                ))
            }
            ExprKind::Lambda { params, body } => {
                let saved = (self.in_function, self.loop_depth);
                self.in_function = true;
                self.loop_depth = 0;
                self.scopes.push();
                let result = self.params(params).and_then(|_| self.expr(body));
                self.scopes.pop();
                (self.in_function, self.loop_depth) = saved;
                result?;
                Ty::Function
            }
        })
    }

    fn name(&mut self, name: &str, span: Span) -> CheckResult<Ty> {
        if let Some(entry) = self.scopes.find(name) {
            if entry.made_with == MadeWith::Module {
                return Err(error(
                    format!("{name} is a library. Use something from it, like {name}.something."),
                    span,
                ));
            }
            if entry.made_with == MadeWith::Settings {
                return Err(error(
                    "settings holds this function's settings. Use one of them, like settings.style.",
                    span,
                ));
            }
            if entry.made_with == MadeWith::Type {
                return Err(error(
                    format!("{name} is a type. To make one, call it, like {name}(...)."),
                    span,
                ));
            }
            if entry.made_with == MadeWith::CFn {
                return Err(error(
                    format!("{name} is a C function, so it can only be called, like {name}(...)."),
                    span,
                )
                .with_fix(format!(
                    "to pass it around, wrap it in a Rove function:\n    fn my_{name}(x) = {name}(x)"
                )));
            }
            return Ok(entry.ty);
        }
        if builtin(name).is_some() {
            return Ok(Ty::Function);
        }
        Err(self.unknown_name(name, span, false))
    }

    /// `called`: the name is used like a function, as in `name(...)`.
    fn unknown_name(&self, name: &str, span: Span, called: bool) -> RoveError {
        let names = self.scopes.all_names();
        if name.starts_with('<') {
            let sections = names.iter().filter(|n| n.starts_with('<')).map(String::as_str);
            let err = error(format!("I don't know a section called {name} here."), span);
            return match did_you_mean(name, sections) {
                Some(guess) => err.with_pointer(format!("did you mean {guess}?")),
                None => err.with_fix(format!(
                    "name a part of the program first, like:\n    {name}:\n        ...\nA section can be used in the block it's in, and the blocks inside that."
                )),
            };
        }
        let err = error(format!("I don't know anything called \"{name}\"."), span);
        if let Some(fix) = word_from_other_languages(name, called) {
            return err.with_fix(fix);
        }
        let options = names.iter().map(String::as_str).chain(rove_library::BUILTINS.iter().map(|b| b.name));
        match did_you_mean(name, options) {
            Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
            None if called => err.with_fix(format!("make the function first, like:\n    fn {name}(...):")),
            None => err.with_fix(format!("create it first, like: let {name} = ...")),
        }
    }

    fn field(&mut self, target: &Expr, name: &Name) -> CheckResult<Ty> {
        if let ExprKind::Name(target_name) = &target.kind {
            if self.is_module(target_name) {
                return self.module_value(target_name, name);
            }
            if let Some(Entry { made_with: MadeWith::Settings, settings_of: Some(k), .. }) =
                self.scopes.find(target_name)
            {
                let function = &self.info.functions[&k];
                if let Some(setting) = function.settings.iter().find(|s| s.name == name.text) {
                    // Choice words are read as text.
                    return Ok(match setting.kind {
                        Kind::Choice(_) | Kind::Text => Ty::Text,
                        Kind::Number | Kind::Count => Ty::Number,
                        Kind::Function => Ty::Function,
                    });
                }
                let names: Vec<&str> = function.settings.iter().map(|s| s.name.as_str()).collect();
                let mut err = error(
                    format!("{} doesn't have a setting called \"{}\".", function.name, name.text),
                    name.span,
                )
                .with_fix(format!(
                    "the settings {} has are: {}",
                    function.name,
                    names.join(", ")
                ));
                if let Some(guess) = did_you_mean(&name.text, names) {
                    err = err.with_pointer(format!("did you mean \"{guess}\"?"));
                }
                return Err(err);
            }
        }
        let ty = self.expr(target)?;
        if let Ty::Record(k, _) = ty {
            let info = self.info.types[&k].clone();
            return match info.field(&name.text) {
                Some(field) => Ok(self.kind_ty(field.kind.as_deref())),
                None => Err(self.no_such_field(&info, name)),
            };
        }
        if name.text == "length" && matches!(ty, Ty::List | Ty::Text | Ty::Dict | Ty::Unknown) {
            return Ok(Ty::Number);
        }
        // Any value the checker can't pin down might be made from a type
        // with this field.
        if ty == Ty::Unknown && self.any_type_has_field(&name.text) {
            return Ok(Ty::Unknown);
        }
        let mut err = error(format!("{ty} doesn't have anything called \".{}\".", name.text), name.span);
        if ["len", "size", "count"].contains(&name.text.as_str()) {
            err = err.with_fix("lists, text and dictionaries have .length");
        } else if ty == Ty::Dict {
            err = err.with_fix(format!("to get the value stored under a key, use [ ], like: d[\"{}\"]", name.text));
        } else if let Some(guess) = did_you_mean(&name.text, ["length"]) {
            err = err.with_pointer(format!("did you mean \".{guess}\"?"));
        }
        Err(err)
    }

    fn index_types(&self, target: Ty, index: Ty, span: Span) -> CheckResult<()> {
        if target == Ty::Dict {
            return self.dict_key_type(index, span);
        }
        if target.is_known() && !matches!(target, Ty::List | Ty::Text) {
            return Err(error(
                format!(
                    "only lists, text and dictionaries can be looked into with [ ], but this is {target}."
                ),
                span,
            ));
        }
        if target.is_known() && index.is_known() && index != Ty::Number {
            return Err(error(format!("a position in [ ] must be a whole number, not {index}."), span));
        }
        Ok(())
    }

    /// A dictionary's keys are text, numbers, true/false or nothing: values
    /// that can't change, so a key always finds its way back.
    fn dict_key_type(&self, key: Ty, span: Span) -> CheckResult<()> {
        if matches!(key, Ty::List | Ty::Dict | Ty::Function | Ty::Record(..)) {
            return Err(error(format!("a dictionary's key can't be {key}."), span)
                .with_fix("use text or a number as the key, like {\"Mia\": 12}"));
        }
        Ok(())
    }

    /// The type of `left op right`, or an error if it can't work.
    fn binary_types(
        &self,
        op: BinaryOp,
        left: Ty,
        right: Ty,
        span: Span,
        right_expr: &Expr,
    ) -> CheckResult<Ty> {
        let fail = |message: String| Err(error(message, Span::new(span.line, span.col, op.symbol().len())));
        let both_known = left.is_known() && right.is_known();
        match op {
            BinaryOp::Add => {
                if !both_known {
                    return Ok(if left == right { left } else { Ty::Unknown });
                }
                if left == right && matches!(left, Ty::Number | Ty::Text | Ty::List) {
                    return Ok(left);
                }
                let message = format!("I can't add {left} and {right}.");
                if left == Ty::Text || right == Ty::Text {
                    return Err(error(message, Span::new(span.line, span.col, 1)).with_fix(
                        "put the value inside the text with curly braces, like \"Total: {total}\"",
                    ));
                }
                fail(message)
            }
            BinaryOp::Subtract | BinaryOp::Multiply | BinaryOp::Divide | BinaryOp::Remainder => {
                let bad = |ty: Ty| ty.is_known() && ty != Ty::Number;
                if bad(left) || bad(right) {
                    let words = match op {
                        BinaryOp::Subtract => "subtract",
                        BinaryOp::Multiply => "multiply",
                        BinaryOp::Divide => "divide",
                        _ => "find the remainder of",
                    };
                    return fail(format!("I can only {words} numbers, but got {left} and {right}."));
                }
                let zero = matches!(right_expr.kind, ExprKind::Whole(0))
                    || matches!(right_expr.kind, ExprKind::Decimal(n) if n == 0.0);
                if matches!(op, BinaryOp::Divide | BinaryOp::Remainder) && zero {
                    return fail("I can't divide by zero.".into());
                }
                Ok(Ty::Number)
            }
            BinaryOp::Equal | BinaryOp::NotEqual => Ok(Ty::Bool),
            BinaryOp::Less | BinaryOp::LessOrEqual | BinaryOp::Greater | BinaryOp::GreaterOrEqual => {
                let comparable = |ty: Ty| matches!(ty, Ty::Number | Ty::Text | Ty::List | Ty::Unknown);
                if !comparable(left) || !comparable(right) || (both_known && left != right) {
                    return fail(format!("I can't compare {left} with {right} using {}.", op.symbol()));
                }
                Ok(Ty::Bool)
            }
            BinaryOp::And | BinaryOp::Or => Ok(left.join(right)),
        }
    }

    // ---- Calls ----

    /// A call, with the settings tag after it if there is one.
    fn call(
        &mut self,
        call: &Expr,
        func: &Expr,
        args: &[Expr],
        tag: Option<(&[Setting], Span)>,
    ) -> CheckResult<Ty> {
        let mut arg_types = Vec::with_capacity(args.len());
        for arg in args {
            arg_types.push(match &arg.kind {
                ExprKind::Named { value, .. } => self.expr(value)?,
                _ => self.expr(arg)?,
            });
        }

        // Making a value of a type, like Player(name: "Zed") or geo.Point(1, 2)
        let type_call = match &func.kind {
            ExprKind::Name(name) => match self.scopes.find(name) {
                Some(Entry { type_key: Some(k), .. }) => Some(Callee::Type(k)),
                _ => None,
            },
            ExprKind::Field { target, name } => match &target.kind {
                ExprKind::Name(module)
                    if self.is_module(module)
                        && matches!(&self.imports[module], Import::Rove(i) if i.types.contains_key(&name.text)) =>
                {
                    Some(self.type_named(Some(&Name { text: module.clone(), span: target.span }), name)?)
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(callee) = type_call {
            let name_span = match &func.kind {
                ExprKind::Field { name, .. } => name.span,
                _ => func.span,
            };
            return self.construct(call, callee, name_span, args, &arg_types, tag);
        }
        if let Some(named) = args.iter().find_map(|a| match &a.kind {
            ExprKind::Named { name, .. } => Some(name),
            _ => None,
        }) {
            return Err(error(
                format!("only a type's fields can be given by name, but this isn't making a type, so {} can't be named.", named.text),
                named.span,
            )
            .with_fix("give the values in order, without names."));
        }

        // A function from a library, like math.sqrt(2) or robot_sim.follow(path)
        if let ExprKind::Field { target, name } = &func.kind {
            if let ExprKind::Name(module) = &target.kind {
                if self.is_module(module) {
                    let callee = self.module_function(module, name)?;
                    let display = format!("{module}.{}", name.text);
                    let name_span = Span::new(name.span.line, name.span.col, name.text.chars().count());
                    return self.finish_call(call, callee, &display, name_span, args, &arg_types, tag);
                }
            }
        }

        // A method, like scores.add(5) or name.upper()
        if let ExprKind::Field { target, name } = &func.kind {
            let target_ty = self.expr(target)?;
            if CHANGING_METHODS.contains(&name.text.as_str())
                && matches!(target_ty, Ty::List | Ty::Dict | Ty::Unknown)
            {
                if let Some(locked) = self.locked(target) {
                    let what =
                        if name.text == "add" { "nothing can be added to it" } else { "it can't change" };
                    return Err(error(format!("\"{locked}\" was made with let, so {what}."), target.span)
                        .with_fix(format!(
                            "if it needs to change, make it with var instead of let:\n    var {locked} = ..."
                        )));
                }
            }
            if let Some((_, tag_span)) = tag {
                return Err(error(format!(".{}() doesn't have any settings.", name.text), tag_span)
                    .with_fix("remove this tag."));
            }
            // A function kept in a field, like button.on_click(3)
            if let Ty::Record(k, _) = target_ty {
                let info = self.info.types[&k].clone();
                return match info.field(&name.text) {
                    Some(_) => Ok(Ty::Unknown),
                    None => Err(self.no_such_field(&info, name)),
                };
            }
            let is_method =
                LIST_METHODS.iter().chain(TEXT_METHODS).chain(DICT_METHODS).any(|m| m.name == name.text);
            if target_ty == Ty::Unknown && !is_method && self.any_type_has_field(&name.text) {
                return Ok(Ty::Unknown);
            }
            return self.method(target_ty, name, args.len());
        }

        let ExprKind::Name(name) = &func.kind else {
            if let Some((_, tag_span)) = tag {
                return Err(error(
                    "I can only check a settings tag on a function called by its name.",
                    tag_span,
                )
                .with_fix("give the function a name with fn, then call it by that name."));
            }
            let ty = self.expr(func)?;
            if ty.is_known() && ty != Ty::Function {
                return Err(error(
                    format!("this is {ty}, not a function, so it can't be called."),
                    func.span,
                ));
            }
            return Ok(Ty::Unknown);
        };

        let callee = match self.scopes.find(name) {
            Some(Entry { made_with: MadeWith::CFn, function: Some(k), .. }) => Callee::C(k),
            Some(Entry { function: Some(k), .. }) => Callee::User(k),
            Some(entry) => {
                if entry.ty.is_known() && entry.ty != Ty::Function {
                    return Err(error(
                        format!("\"{name}\" is {}, not a function, so it can't be called.", entry.ty),
                        func.span,
                    ));
                }
                if let Some((required, total)) = entry.arity {
                    if args.len() < required || args.len() > total {
                        return Err(wrong_count(name, required, total, args.len(), func.span));
                    }
                }
                if let Some((_, tag_span)) = tag {
                    return Err(error(
                        format!("I can't tell which function \"{name}\" holds before the program runs, so I can't check this tag."),
                        tag_span,
                    )
                    .with_fix("call the function by the name it was made with."));
                }
                return Ok(Ty::Unknown);
            }
            None => match builtin(name) {
                Some(b) => Callee::Builtin(b),
                None => return Err(self.unknown_name(name, func.span, true)),
            },
        };
        let name_span = Span::new(func.span.line, func.span.col, name.chars().count());
        self.finish_call(call, callee, name, name_span, args, &arg_types, tag)
    }

    /// The checks every call to a known function gets: the number of
    /// values, sure type mistakes, and its settings tag.
    #[allow(clippy::too_many_arguments)]
    fn finish_call(
        &mut self,
        call: &Expr,
        callee: Callee,
        name: &str,
        name_span: Span,
        args: &[Expr],
        arg_types: &[Ty],
        tag: Option<(&[Setting], Span)>,
    ) -> CheckResult<Ty> {
        self.info.calls.insert(key(call.span), callee.clone());
        let returns = match &callee {
            Callee::Type(_) | Callee::ModuleType { .. } => unreachable!("types are made in construct"),
            Callee::Builtin(b) => {
                let max = b.max_args().unwrap_or(usize::MAX);
                if args.len() < b.required_args() || args.len() > max {
                    return Err(error(
                        format!(
                            "{name} needs {} ({}), but got {}.",
                            values(&b.required_args().to_string(), b.required_args()),
                            b.param_names(),
                            args.len()
                        ),
                        name_span,
                    )
                    .with_fix(format!("see what it takes with: rove settings {name}")));
                }
                match module_of(b) {
                    Some(m) => module_arg_types(m.name, b.name, arg_types, args)?,
                    None => self.builtin_arg_types(b.name, arg_types, args, name_span)?,
                }
                match b.returns {
                    Returns::Nothing => Ty::Nothing,
                    Returns::Number => Ty::Number,
                    Returns::Text => Ty::Text,
                    Returns::Bool => Ty::Bool,
                    Returns::List | Returns::SameList => Ty::List,
                    Returns::Dict => Ty::Dict,
                    Returns::ItemOfFirst | Returns::Unknown => Ty::Unknown,
                }
            }
            Callee::C(k) => {
                if let Some((_, tag_span)) = tag {
                    return Err(error(
                        format!("{name} is a C function, so it doesn't have settings."),
                        tag_span,
                    )
                    .with_fix("remove this tag."));
                }
                let info = self.info.c_functions[k].clone();
                self.c_call_types(&info, name_span, args, arg_types)?
            }
            Callee::User(_) | Callee::Module { .. } => {
                let function = self.info.function(&callee);
                let total = function.params.len();
                if args.len() < function.required || args.len() > total {
                    let wanted = if function.required == total {
                        total.to_string()
                    } else {
                        format!("{} to {total}", function.required)
                    };
                    return Err(error(
                        format!(
                            "{name} needs {} ({}), but got {}.",
                            values(&wanted, total),
                            function.params.join(", "),
                            args.len()
                        ),
                        name_span,
                    ));
                }
                Ty::Unknown
            }
        };

        if let Some((settings, _)) = tag {
            let declared = self.info.settings_of(&callee);
            self.check_tag(name, &declared, settings)?;
        }
        Ok(returns)
    }

    /// Catch the argument mistakes we can be sure of, like sum("hello").
    fn builtin_arg_types(
        &mut self,
        name: &str,
        types: &[Ty],
        args: &[Expr],
        name_span: Span,
    ) -> CheckResult<()> {
        if let Some(arg) = args.first() {
            if matches!(name, "sort" | "min" | "max") && self.is_mixed_list(arg) {
                let message = if name == "sort" {
                    "I can't sort this list, because it mixes kinds of values (like text and numbers)."
                        .to_string()
                } else {
                    format!("{name} can't compare the items in this list, because they are different kinds of values.")
                };
                return Err(error(message, Span::new(name_span.line, name_span.col, name.len())));
            }
        }
        let needs_list = ["sort", "average", "sum", "min", "max", "filter", "map", "take", "join"];
        if let (Some(&first), Some(arg)) = (types.first(), args.first()) {
            if needs_list.contains(&name) && first.is_known() && first != Ty::List {
                return Err(error(format!("{name} needs a list, but got {first}."), arg.span));
            }
            if name == "round" && first.is_known() && first != Ty::Number {
                return Err(error(format!("round needs a number, but got {first}."), arg.span));
            }
        }
        if let (Some(&second), Some(arg)) = (types.get(1), args.get(1)) {
            if matches!(name, "filter" | "map") {
                self.takes_one_item(arg, &format!("{name} gives the function one item at a time"))?;
            }
            if matches!(name, "filter" | "map") && second.is_known() && second != Ty::Function {
                return Err(error(
                    format!("{name} needs a function to run on each item, but got {second}."),
                    arg.span,
                )
                .with_fix(format!("like: {name}(items, fn(x) = x * 2)")));
            }
            if name == "take" && second.is_known() && second != Ty::Number {
                return Err(error(
                    format!("take needs a count that is 0 or more, but got {second}."),
                    arg.span,
                ));
            }
        }
        Ok(())
    }

    fn method(&self, target: Ty, name: &Name, args: usize) -> CheckResult<Ty> {
        let methods: Vec<Method> = match target {
            Ty::List => LIST_METHODS.to_vec(),
            Ty::Text => TEXT_METHODS.to_vec(),
            Ty::Dict => DICT_METHODS.to_vec(),
            Ty::Unknown => LIST_METHODS.iter().chain(TEXT_METHODS).chain(DICT_METHODS).copied().collect(),
            _ => Vec::new(),
        };
        let Some(method) = methods.iter().find(|m| m.name == name.text) else {
            let mut err =
                error(format!("{target} doesn't have an action called \".{}()\".", name.text), name.span);
            if name.text == "length" {
                return Err(err.with_fix("length is a value, not an action: write .length, without ()"));
            }
            let rove_name = method_from_other_languages(&name.text)
                .filter(|known| methods.iter().any(|m| m.name == *known))
                .map(str::to_string);
            if let Some(guess) = rove_name.or_else(|| did_you_mean(&name.text, methods.iter().map(|m| m.name))) {
                err = err.with_pointer(format!("did you mean \".{guess}()\"?"));
            }
            return Err(err);
        };
        if args != method.args {
            return Err(error(
                format!(".{}() needs {}, but got {args}.", name.text, values(&method.args.to_string(), method.args)),
                name.span,
            ));
        }
        // On an unknown value, `.slice()` could be a list's or text's: the
        // result is only known when both would give back the same kind.
        let agree = methods.iter().filter(|m| m.name == name.text).all(|m| m.returns == method.returns);
        if !agree {
            return Ok(Ty::Unknown);
        }
        Ok(match method.returns {
            Returns::Nothing => Ty::Nothing,
            Returns::Text => Ty::Text,
            Returns::Bool => Ty::Bool,
            Returns::List => Ty::List,
            Returns::Dict => Ty::Dict,
            _ => Ty::Unknown,
        })
    }
}

impl Checker {
    /// A list that's certain to mix values with no order between them,
    /// like `[1, "a"]`: written out in full, or a `let` made from one.
    fn is_mixed_list(&mut self, expr: &Expr) -> bool {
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
                        _ => return false,
                    };
                    if matches!(ty, Ty::Bool | Ty::Nothing) && items.len() > 1 {
                        return true;
                    }
                    match seen {
                        Some(other) if other != ty => return true,
                        _ => seen = Some(ty),
                    }
                }
                false
            }
            ExprKind::Name(name) => self.scopes.find(name).is_some_and(|e| e.mixed_list),
            _ => false,
        }
    }
}

fn lambda_arity(params: &[Param]) -> (usize, usize) {
    (params.iter().filter(|p| p.default.is_none()).count(), params.len())
}

/// Sure kind mistakes in calls to the built-in libraries, like files.read(5).
fn module_arg_types(module: &str, name: &str, types: &[Ty], args: &[Expr]) -> CheckResult<()> {
    let wanted: &[Ty] = match (module, name) {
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
        ("net", "send" | "send_file") => &[Ty::Number, Ty::Text],
        ("net", "ready") => &[Ty::List, Ty::Number],
        ("net", _) => &[Ty::Number, Ty::Number],
        _ => &[],
    };
    for ((ty, arg), want) in types.iter().zip(args).zip(wanted) {
        if ty.is_known() && want.is_known() && ty != want {
            let fix = if *want == Ty::Text { "turn it into text first with text(...)" } else { "" };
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
        for setting in settings {
            if setting.name.text != "link" {
                let mut err = error(
                    format!("use c doesn't have a setting called \"{}\".", setting.name.text),
                    setting.name.span,
                )
                .with_fix("its one setting is link, the C library to link with, like <link: m>.");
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
        self.info.c_uses.push(CUse { header: header.clone(), links, cpp });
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
        "range" if called => "Rove makes a range with three dots, and it includes both ends: for i in 0...2 counts 0, 1 and 2.",
        "None" | "null" | "nil" | "undefined" | "NULL" | "Nil" => "Rove calls the empty value nothing, like: let found = nothing",
        "True" | "TRUE" => "Rove writes true in small letters.",
        "False" | "FALSE" => "Rove writes false in small letters.",
        "str" | "String" | "string" | "toString" if called => "text(value) turns any value into text.",
        "int" | "float" | "parseInt" | "parseFloat" | "Number" | "atoi" if called => {
            "number(\"42\") turns text into a number."
        }
        "println" | "printf" | "puts" | "echo" | "console" | "printLn" => "Rove shows values with print(...), like: print(\"hi\")",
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
