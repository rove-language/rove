//! Checking statements: let and var, assignments, if, loops, functions,
//! return, break and continue, use, tests and the rest.

use super::*;

impl Checker {
    /// Check a block in a new scope. `setup` defines names first, like a
    /// function's parameters or a loop's variable.
    pub(super) fn block(
        &mut self,
        statements: &[Stmt],
        setup: Option<&dyn Fn(&mut Scopes)>,
    ) -> CheckResult<()> {
        self.scopes.push();
        if let Some(setup) = setup {
            setup(&mut self.scopes);
        }
        let usings = self.usings_on.len();
        let result = self.block_in_scope(statements);
        self.usings_on.truncate(usings);
        self.scopes.pop();
        result
    }

    pub(super) fn block_in_scope(&mut self, statements: &[Stmt]) -> CheckResult<()> {
        // Functions can be called above where they're written, so define
        // them all first. Their bodies are checked at the end of the block,
        // when every name the block makes is known.
        for stmt in statements {
            if let StmtKind::Type(decl) = &stmt.kind {
                if self.in_function || self.scopes.depth() > 1 {
                    self.mistakes.push(error(
                        format!("{} goes at the top level of the file, not inside a block.", if decl.dict { "dict" } else { "type" }),
                        stmt.span,
                    ));
                }
                let k = key(decl.name.span);
                let defined = self.define(&decl.name, Entry::type_of(k));
                self.keep(defined, ());
                self.info.types.insert(k, TypeInfo::new(decl));
            }
        }
        for stmt in statements {
            if let StmtKind::CFunction(f) = &stmt.kind {
                let result = self.c_function(f, stmt.span, statements);
                self.keep(result, ());
            }
        }
        for stmt in statements {
            if let StmtKind::CFunction(CFunction { returns, free: Some(free), name, .. }) = &stmt.kind {
                let StmtKind::CFunction(f) = &stmt.kind else { continue };
                self.scopes.within = Some(f.rove_name().text.clone());
                let result = self.free_function(free, returns.as_ref().is_some_and(|r| r.text == "pointer"), name);
                self.keep(result, ());
            }
        }
        let top = self.scopes.depth() == 1;
        if top {
            self.scopes.within = None;
        }
        let mut functions = Vec::new();
        for stmt in statements {
            if let StmtKind::Function(function) = &stmt.kind {
                let k = key(function.name.span);
                if builtin(&function.name.text).is_some() {
                    self.mistakes.push(error(
                        format!(
                            "\"{}\" is one of Rove's built-in functions, so a function can't take its name.",
                            function.name.text
                        ),
                        function.name.span,
                    )
                    .with_fix(format!("pick a different name, like my_{}", function.name.text)));
                }
                let named = if function.is_rule() { self.rule(function, stmt.span) } else { Ok(()) };
                let defined = named.and_then(|()| self.define(&function.name, Entry::function(k)));
                self.keep(defined, ());
                self.info.functions.insert(k, FnInfo::new(function));
                if function.server && (self.in_function || self.scopes.depth() > 1) {
                    self.mistakes.push(
                        error("server fn goes at the top level of the file, not inside a block.", stmt.span)
                            .with_fix("move it out, or write fn without server."),
                    );
                }
                functions.push(function);
            }
        }
        for stmt in statements {
            if top {
                self.scopes.within = match &stmt.kind {
                    StmtKind::Let { name, .. } => Some(name.text.clone()),
                    StmtKind::Test { .. } => Some(crate::info::IN_A_TEST.to_string()),
                    _ => None,
                };
            }
            let result = self.statement(stmt);
            self.keep(result, ());
        }
        for function in functions {
            if top {
                let rule = function.is_rule().then(|| crate::info::IN_A_TEST.to_string());
                self.scopes.within = rule.or(Some(function.name.text.clone()));
            }
            let result = self.function_body(function);
            self.keep(result, ());
        }
        Ok(())
    }

    /// `<free: tally_free>` on a `c fn` line: the line must give back a
    /// pointer, and tally_free must be a `c fn` that takes just that.
    fn free_function(&self, free: &Name, gives_pointer: bool, name: &Name) -> CheckResult<()> {
        if !gives_pointer && !name.text.ends_with(".new") {
            return Err(error(
                "free is only for a C function that gives back a pointer.",
                free.span,
            )
            .with_fix("end the line with -> pointer <free: ...>, or remove this tag."));
        }
        let found = match self.scopes.find(&free.text) {
            Some(Entry { made_with: MadeWith::CFn, function: Some(k), .. }) => self.info.c_functions.get(&k),
            _ => None,
        };
        match found {
            Some(f) if f.params.len() == 1 && f.params[0].1 == "pointer" => Ok(()),
            Some(_) => Err(error(
                format!("{} can't free a pointer: it must take one pointer and nothing else.", free.text),
                free.span,
            )),
            None => Err(error(
                format!("free needs a c fn from this file, but there's none called \"{}\".", free.text),
                free.span,
            )
            .with_fix(format!("add a line for it, like:\n    c fn {}(p: pointer)", free.text))),
        }
    }

    fn c_function(&mut self, f: &CFunction, span: Span, statements: &[Stmt]) -> CheckResult<()> {
        if self.in_function || self.scopes.depth() > 1 {
            return Err(error("c fn goes at the top level of the file, not inside a block.", span));
        }
        c_function_name(f)?;
        if f.cpp {
            cpp_function(f, statements)?;
        }
        let rove_name = f.rove_name();
        let k = key(rove_name.span);
        self.define(&rove_name, Entry::c_function(k))?;
        self.info.c_functions.insert(k, CFnInfo::new(f));
        Ok(())
    }

    /// Make a name. One that can't be made is still known from here on, so
    /// the lines that use it aren't reported too.
    pub(super) fn define(&mut self, name: &Name, entry: Entry) -> CheckResult<()> {
        let result = self.define_if_allowed(name, entry);
        if result.is_ok() {
            self.scopes.made_on(&name.text, name.span.line);
        }
        if result.is_err() && !self.scopes.defined_here(&name.text) {
            self.scopes.define(&name.text, Entry::value(MadeWith::Var, Ty::Unknown));
        }
        result
    }

    fn define_if_allowed(&mut self, name: &Name, entry: Entry) -> CheckResult<()> {
        not_saved_for_later(name)?;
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
            self.scopes.peek(&name.text).filter(|_| self.scopes.defined_here(&name.text))
        {
            return Err(error(format!("\"{}\" is already a type, on line {line}.", name.text), name.span)
                .with_fix("pick a different name."));
        }
        if let (Some(target), true) = (name.text.strip_prefix("pretend "), self.scopes.defined_here(&name.text)) {
            return Err(error(format!("{target} is already pretended here."), name.span)
                .with_fix("put what both do in one pretend, or in two tests."));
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

    pub(super) fn statement(&mut self, stmt: &Stmt) -> CheckResult<()> {
        match &stmt.kind {
            StmtKind::Let { name, value, can_change, kind, maybe } => {
                let found = self.expr(value);
                let mut ty = self.keep(found, Ty::Unknown);
                let ty_of_value = ty;
                let mut said = self.said_of(value).map(said_for_good);
                if *can_change && self.reassigned.contains(&name.text) {
                    ty = Ty::Unknown;
                    said = None;
                }
                if let Some(kind) = kind {
                    let known = self.kind_exists(kind, if *can_change { "var" } else { "let" });
                    self.keep(known, ());
                    let info = FieldInfo {
                        name: name.text.clone(),
                        kind: Some(kind.text.clone()),
                        has_default: false,
                        or_nothing: *maybe,
                        unit: self.info.kind_units.get(&key(kind.span)).copied(),
                    };
                    let fits = self.keeps_kind(&info, value, ty_of_value);
                    self.keep(fits, ());
                    ty = self.held_ty(&info);
                    said = Some(said_for_good(Said { kind: kind.text.clone(), unit: info.unit, maybe: *maybe }));
                }
                let made_with = if *can_change { MadeWith::Var } else { MadeWith::Let };
                let mut entry = Entry { said, keeps: kind.is_some(), ..Entry::value(made_with, ty) };
                if !*can_change {
                    if let ExprKind::Lambda { params, .. } = &value.kind {
                        entry.arity = Some(lambda_arity(params));
                    }
                    entry.no_order = self.no_order(value);
                    if let Some(callee) = self.function_named(value) {
                        self.second_names.insert(key(name.span), callee);
                        entry.second_name = Some(key(name.span));
                    }
                }
                self.define(name, entry)?;
                // The one Rove adds, for a promise that may not mention it.
                if name.text == "result" && matches!(&value.kind, ExprKind::Name(of) if of == "given") {
                    return Ok(());
                }
                let call = matches!(value.kind, ExprKind::Call { .. } | ExprKind::Tagged { .. })
                    .then(|| (value.clone(), results::called(value)));
                self.made.push(Made {
                    name: name.clone(),
                    block: self.scopes.block_id(),
                    what: MadeAs::Value { top: self.scopes.depth() == 1, call },
                });
                Ok(())
            }
            StmtKind::Assign { target, op, value } => self.assign(target, *op, value),
            StmtKind::If { condition, body, else_body } => {
                let found = self.expr(condition);
                self.keep(found, Ty::Unknown);
                self.block(body, None)?;
                if let Some(else_body) = else_body {
                    self.block(else_body, None)?;
                }
                Ok(())
            }
            StmtKind::For { name, items, body } => {
                let found = self.expr(items);
                let item_ty = match (&items.kind, self.keep(found, Ty::Unknown)) {
                    (ExprKind::Range { .. }, _) => Ty::Number,
                    (_, Ty::Text) => Ty::Text,
                    (_, ty @ (Ty::Number | Ty::Bool | Ty::Nothing | Ty::Function)) => {
                        self.mistakes.push(error(
                            format!(
                                "for can only walk through a list, a range, text or a dictionary, not {ty}."
                            ),
                            items.span,
                        ));
                        Ty::Unknown
                    }
                    _ => Ty::Unknown,
                };
                let changes = self.reassigned.contains(&name.text);
                let item = self.items_of(items).filter(|_| !changes);
                let item_ty = match &item {
                    _ if changes => Ty::Unknown,
                    Some(item) => self.held_ty(&item.field(&name.text)),
                    None => item_ty,
                };
                let said = item.map(said_for_good);
                not_saved_for_later(name)?;
                self.loop_depth += 1;
                let name_text = name.text.clone();
                let line = name.span.line;
                let result = self.block(
                    body,
                    Some(&move |scopes: &mut Scopes| {
                        scopes.define(&name_text, Entry { said, ..Entry::value(MadeWith::Var, item_ty) });
                        scopes.made_on(&name_text, line);
                    }),
                );
                self.loop_depth -= 1;
                result
            }
            StmtKind::While { condition, body } => {
                let found = self.expr(condition);
                self.keep(found, Ty::Unknown);
                self.loop_depth += 1;
                let result = self.block(body, None);
                self.loop_depth -= 1;
                result
            }
            StmtKind::Match { subject, arms } => self.match_statement(subject, arms),
            StmtKind::Section { .. } => unreachable!("sections are lowered to functions first"),
            StmtKind::Test { name, body, .. } => {
                if self.in_test {
                    return Err(error("a test can't go inside another test.", stmt.span));
                }
                self.test_name(name, stmt.span)?;
                if self.in_function && !self.in_section {
                    return Err(error(
                        "a test goes at the top level of the file or inside a named section, not inside a function.",
                        stmt.span,
                    )
                    .with_fix("move it out of the function, under it."));
                }
                self.has_to_expect(body, stmt.span);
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
            StmtKind::Promise { needs, condition, .. } => match self.expr(condition)? {
                Ty::Unknown | Ty::Bool => Ok(()),
                ty => {
                    let (word, example) = if *needs {
                        ("needs", "needs marks.length > 0")
                    } else {
                        ("promises", "promises result >= 0")
                    };
                    Err(error(format!("{word} takes something true or false, but this is {ty}."), condition.span)
                        .with_fix(format!("compare it with something, like: {example}")))
                }
            },
            StmtKind::TryPromises { .. } => Ok(()),
            StmtKind::Pretend { target, stand_in, takes } => self.pretend(stmt.span, target, stand_in, *takes),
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
                    if matches!(&value.kind, ExprKind::Call { func, .. } if matches!(&func.kind, ExprKind::Name(name) if name == "spawn")) {
                        return Err(error(
                            "a function waits for the tasks it starts, so this one would be over before it's given back.",
                            value.span,
                        )
                        .with_fix("give back the answer instead, and write spawn where this function is called."));
                    }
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
            StmtKind::Using { feature, settings, body, section } => {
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
                self.info.usings.insert(key(stmt.span), callee.clone());
                if section.is_none() {
                    self.usings_on.push(UsingOn { callee, settings: settings.clone(), line: stmt.span.line });
                }
                match body {
                    Some(body) => {
                        let result = self.block(body, None);
                        self.usings_on.pop();
                        result
                    }
                    None => Ok(()), // until the end of the block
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

    pub(super) fn is_module(&self, name: &str) -> bool {
        self.scopes.find(name).is_some_and(|e| e.made_with == MadeWith::Module)
    }

    /// Everything a library offers, for "did you mean".
    pub(super) fn module_names(&self, module: &str) -> Vec<String> {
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

    pub(super) fn not_in_module(&self, module: &str, name: &Name) -> RoveError {
        let mut names = self.module_names(module);
        names.retain(|n| !n.starts_with('_'));
        names.sort();
        let err = error(format!("{module} doesn't have anything called \"{}\".", name.text), name.span);
        match did_you_mean(&name.text, names.iter().map(String::as_str)) {
            Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
            None => err.with_fix(format!("what {module} has: {}", names.join(", "))),
        }
    }

    /// The function `module.name`, for a call.
    /// The function `value` is a name for, when it's written in Rove.
    fn function_named(&mut self, value: &Expr) -> Option<Callee> {
        match &value.kind {
            ExprKind::Name(name) => match self.scopes.find(name)? {
                Entry { made_with: MadeWith::Fn, function: Some(k), .. } => Some(Callee::User(k)),
                Entry { second_name: Some(k), .. } => self.second_names.get(&k).cloned(),
                _ => None,
            },
            ExprKind::Field { target, name } => match &target.kind {
                ExprKind::Name(module) if self.is_module(module) => {
                    self.module_function(module, name).ok().filter(|c| matches!(c, Callee::Module { .. }))
                }
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn module_function(&mut self, module: &str, name: &Name) -> CheckResult<Callee> {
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
                    self.scopes.reach(Some(unit), &name.text);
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
    pub(super) fn module_value(&self, module: &str, name: &Name) -> CheckResult<Ty> {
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
                self.scopes.reach(Some(i.unit), &name.text);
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

    fn test_name(&mut self, name: &str, span: Span) -> CheckResult<()> {
        if let Some(line) = self.test_names.get(name) {
            return Err(error(
                format!("there is already a test called \"{name}\", on line {line}."),
                span,
            )
            .with_fix("give each test its own name, so rove test can find it."));
        }
        self.test_names.insert(name.to_string(), span.line);
        Ok(())
    }

    fn has_to_expect(&mut self, body: &[Stmt], span: Span) {
        if !results::expects_something(body) {
            self.mistakes.push(
                error("this test never checks anything, so it passes whatever the code does.", span)
                    .with_fix(
                        "say what should be true, like:\n    expect add(2, 3) == 5\n\
                         If running without stopping is the whole test, end it with:\n    expect true",
                    ),
            );
        }
    }

    /// A test for any values, which is a function by now.
    fn rule(&mut self, function: &Function, span: Span) -> CheckResult<()> {
        self.test_name(function.name.text.trim_matches('"'), span)?;
        self.has_to_expect(&function.body, span);
        Ok(())
    }

    /// `pretend files.read(path):`, in a test.
    fn pretend(&mut self, span: Span, target: &Name, stand_in: &Name, takes: usize) -> CheckResult<()> {
        if !self.in_test {
            return Err(error("pretend goes inside a test.", span).with_fix(format!(
                "like this:\n    test \"it works\":\n        pretend {}(...):\n            return ...",
                target.text
            )));
        }
        self.scopes.find(&stand_in.text);
        let callee = self.pretend_target(target)?;
        let (most, params) = match &callee {
            Callee::Builtin(b) => (b.params.len(), b.param_names()),
            _ => {
                let params = &self.info.function(&callee).params;
                (params.len(), params.join(", "))
            }
        };
        // It can leave out the last ones, when it has no use for them.
        if takes > most {
            return Err(error(
                format!(
                    "{} only takes {}{}, but this one takes {takes}.",
                    target.text,
                    values(&most.to_string(), most),
                    if params.is_empty() { String::new() } else { format!(" ({params})") },
                ),
                target.span,
            )
            .with_fix(format!("take the same, or fewer: pretend {}({params}):", target.text)));
        }
        self.info.pretended.insert(key(span), callee.clone());
        if !self.info.stand_ins.contains(&callee) {
            if self.info.stand_ins.len() == MOST_STAND_INS {
                return Err(error(
                    format!("the tests in one file can pretend {MOST_STAND_INS} different functions at most."),
                    target.span,
                )
                .with_fix("move some of the tests to another file."));
            }
            self.info.stand_ins.push(callee);
        }
        Ok(())
    }

    /// The function a `pretend` line stands in for.
    fn pretend_target(&mut self, target: &Name) -> CheckResult<Callee> {
        if let Some((module, member)) = target.text.split_once('.') {
            let at = target.span;
            let span = Span::new(at.line, at.col + module.chars().count() + 1, member.chars().count());
            let name = Name { text: member.to_string(), span };
            if !self.is_module(module) {
                if self.scopes.find(module).is_some() {
                    return Err(error(
                        format!("\"{module}\" isn't a library, so {} can't be pretended.", target.text),
                        at,
                    )
                    .with_fix("pretend works with functions, like: pretend files.read(path):"));
                }
                return Err(error(
                    format!("pretend {} needs the library {module}, but it isn't brought in.", target.text),
                    at,
                )
                .with_fix(format!("put `use {module}` at the top of the file.")));
            }
            if module == "math" && matches!(self.imports[module], Import::Builtin(_)) {
                return Err(error(
                    format!("{} always gives the same answer, so there's nothing to pretend.", target.text),
                    at,
                )
                .with_fix("pretend what changes from run to run: files, time, random, net, system."));
            }
            return self.module_function(module, &name);
        }
        match self.scopes.find(&target.text) {
            Some(Entry { made_with: MadeWith::Fn, function: Some(k), .. }) if self.scopes.at_top(&target.text) => {
                Ok(Callee::User(k))
            }
            Some(Entry { made_with: MadeWith::CFn, .. }) => Err(error(
                format!("{} is a C function, so it can't be pretended.", target.text),
                target.span,
            )
            .with_fix("call it from a function of its own, and pretend that one.")),
            Some(_) => Err(error(
                format!("\"{}\" isn't a function at the top of the file, so it can't be pretended.", target.text),
                target.span,
            )),
            None if target.text == "input" => Ok(Callee::Builtin(builtin("input").unwrap())),
            None if builtin(&target.text).is_some() => Err(error(
                format!("{} is part of the language, so it can't be pretended.", target.text),
                target.span,
            )
            .with_fix("call it from a function of its own, and pretend that one.")),
            None => {
                let err = error(format!("I don't know a function called \"{}\".", target.text), target.span);
                let functions = self.scopes.function_names();
                Err(match did_you_mean(&target.text, functions.iter().map(String::as_str)) {
                    Some(guess) => err.with_pointer(format!("did you mean \"{guess}\"?")),
                    None => err,
                })
            }
        }
    }

    /// What `using NAME` refers to. `using text` means the settings for
    /// values shown inside `{ }`.
    pub(super) fn using_target(&mut self, feature: &Name) -> CheckResult<Option<Callee>> {
        if let Some((module, member)) = feature.text.split_once('.') {
            let at = feature.span;
            let span = Span::new(at.line, at.col + module.chars().count() + 1, member.chars().count());
            let name = Name { text: member.to_string(), span };
            if self.is_module(module) {
                if matches!(self.module_value(module, &name), Ok(ty) if ty != Ty::Function) {
                    return Err(error(
                        format!("{} isn't a function, so it has no settings to use.", feature.text),
                        span,
                    )
                    .with_fix("using works with functions, like: using time.date <zone: \"UTC\">"));
                }
                return self.module_function(module, &name).map(Some);
            }
            if self.scopes.find(module).is_some() {
                return Err(error(
                    format!("\"{module}\" isn't a library, so using {} has nothing to set.", feature.text),
                    feature.span,
                )
                .with_fix("using works with functions, like: using time.date <zone: \"UTC\">"));
            }
            return Err(error(
                format!("using {} needs the library {module}, but it isn't brought in.", feature.text),
                feature.span,
            )
            .with_fix(format!("put `use {module}` at the top of the file.")));
        }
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

    pub(super) fn function_body(&mut self, function: &Function) -> CheckResult<()> {
        let saved = (self.in_function, self.loop_depth, self.in_section, self.in_test);
        self.in_function = true;
        self.loop_depth = 0;
        self.in_section = function.name.text.starts_with('<');
        // A section runs where it's written, so one inside a test is part
        // of that test and can use expect.
        self.in_test = function.is_rule() || (self.in_section && self.in_test);
        self.scopes.push();
        let result = self.function_in_scope(function);
        self.scopes.pop();
        (self.in_function, self.loop_depth, self.in_section, self.in_test) = saved;
        result
    }

    pub(super) fn function_in_scope(&mut self, function: &Function) -> CheckResult<()> {
        let mut reassigned = HashSet::new();
        collect_reassigned(&function.body, self.info.operators, &mut reassigned);
        let given = self.params(&function.params, &reassigned);
        self.keep(given, ());
        // Not for the checks Rove adds, like "mean's promises".
        for param in function.params.iter().filter(|_| function.is_rule() || !function.name.text.contains('\'')) {
            self.made.push(Made {
                name: param.name.clone(),
                block: self.scopes.block_id(),
                what: MadeAs::Param { function: key(function.name.span), of: function.name.text.clone() },
            });
        }
        if !function.settings.is_empty() {
            self.scopes.define("settings", Entry::settings(key(function.name.span)));
        }
        let wider = &self.reassigned | &reassigned;
        let saved = std::mem::replace(&mut self.reassigned, wider);
        let result = self.block_in_scope(&function.body);
        self.reassigned = saved;
        result
    }

    pub(super) fn match_statement(&mut self, subject: &Expr, arms: &[MatchArm]) -> CheckResult<()> {
        let found = self.expr(subject);
        let subject_ty = self.keep(found, Ty::Unknown);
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
            let fits = self.check_pattern(pattern, subject_ty).and_then(|()| match self.lists_words(subject) {
                Some((kind, name)) => self.known_words_in(Some(&kind), &name, pattern),
                None => Ok(()),
            });
            self.keep(fits, ());
            if let (PatternKind::Bind(name), None) = (&pattern.kind, &arm.guard) {
                let words = self.lists_words(subject);
                let words = words.as_ref().and_then(|(kind, _)| kind_words(kind)).unwrap_or_default();
                if words.contains(&name.text.as_str()) {
                    return Err(error(
                        format!("{} without quotes is a new name, which fits everything, not the word.", name.text),
                        name.span,
                    )
                    .with_fix(format!("put quotes round it:  \"{}\" => ...", name.text)));
                }
            }
            let names = pattern.names();
            for (i, name) in names.iter().enumerate() {
                if names[..i].iter().any(|n| n.text == name.text) {
                    return Err(error(format!("{} is used twice in this case.", name.text), name.span)
                        .with_fix("give each part its own name, or use _ for a part you don't need."));
                }
            }
            if let (PatternKind::Bind(name), None) = (&pattern.kind, &arm.guard) {
                if self.scopes.peek(&name.text).is_some() {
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
            // ok(message) of `match Message.from(sent):` holds a Message.
            let made = match &pattern.kind {
                PatternKind::Record { module: None, type_name, .. } if type_name.text == "ok" => self.said_when_ok(subject),
                _ => None,
            };
            self.scopes.push();
            let result = (|| {
                for name in pattern.names() {
                    let said = match &pattern.kind {
                        PatternKind::Record { fields, .. } if matches!(&fields[..], [(_, Pattern { kind: PatternKind::Bind(_), .. })]) => {
                            made.clone().filter(|_| !self.reassigned.contains(&name.text)).map(said_for_good)
                        }
                        _ => None,
                    };
                    let ty = said.map_or(Ty::Unknown, |said| self.held_ty(&said.field(&name.text)));
                    self.define(name, Entry { said, ..Entry::value(MadeWith::Var, ty) })?;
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
    pub(super) fn check_pattern(&mut self, pattern: &Pattern, subject: Ty) -> CheckResult<()> {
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
                if info.dict {
                    return Err(self.dict_is_no_value(&info, type_name.span));
                }
                self.info.patterns.insert(key(pattern.span), callee.clone());
                for (field, inner) in fields {
                    let Some(declared) = info.field(&field.text) else {
                        return Err(self.no_such_field(&info, field));
                    };
                    let field_ty = self.held_ty(declared);
                    let kind = declared.kind.clone();
                    self.check_pattern(inner, field_ty)?;
                    self.known_words_in(kind.as_deref(), &field.text, inner)?;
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
}

fn not_saved_for_later(name: &Name) -> CheckResult<()> {
    if matches!(name.text.as_str(), "spawn" | "await") {
        let what = if name.text == "spawn" { "starts a task" } else { "waits for a task" };
        return Err(error(format!("\"{}\" {what} in Rove, so it can't be a name.", name.text), name.span)
            .with_fix(format!("pick a different name, like my_{}", name.text)));
    }
    match saved_for_later(&name.text) {
        Some(what) => Err(error(
            format!(
                "\"{}\" is saved for a part of Rove that's still to come ({what}), so it can't be a name.",
                name.text
            ),
            name.span,
        )
        .with_fix(format!("pick a different name, like my_{}", name.text))),
        None => Ok(()),
    }
}

/// Words kept for parts of Rove that are planned but not built, so that
/// adding them later can't break a program that used one as a name.
fn saved_for_later(name: &str) -> Option<&'static str> {
    match name {
        "import" => Some("reading C headers and Python libraries directly"),
        _ => None,
    }
}
