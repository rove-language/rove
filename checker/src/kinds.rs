//! Mistakes that only show once it's known what functions give back.
//!
//! `fn age(p: Person) = "{p.years}"` always gives back text, so `age(mia) + 1`
//! can only ever stop. The checker reads a file from top to bottom and knows
//! nothing of what a function gives back when it meets a call to it. Here,
//! with every line understood, what each function gives back is worked out
//! from its own lines, and with it what each name holds: the record a loop
//! picks out of a list, or what `map` makes of one.
//!
//! Like in certain.rs, `rove check` counts what it finds as mistakes, and
//! `rove run` still runs the program. Nothing is said about:
//!
//! - a name that could hold two kinds of value, or whose kind something
//!   asks for with `kind(x)`,
//! - what's inside a function with no name, unless it's for `map` or
//!   `filter`: it may be there for `attempt`,
//! - tests, where a `pretend` can stand in for a function.
//!
//! A kind is text, as in selfhost/kinds.rv: "" for nothing seen so far,
//! "?" for anything, "number", "text", "bool", "dict", "function", "list"
//! (of anything), "list of ..." and "record|LINE:COL|Name".

use super::results::{all_functions, before_promises, called, expressions, parts};
use super::*;
use rove_reader::lower::blocks;

type Scope<'a> = HashMap<&'a str, String>;

struct Kinds<'a> {
    info: &'a Checked,
    /// What each function gives back, by where its name is.
    gives: HashMap<Key, String>,
    /// How many values each function gives a function it's handed, by the
    /// place of that value.
    hands: HashMap<Key, HashMap<usize, usize>>,
    functions: HashMap<&'a str, &'a Function>,
    /// Names that could hold anything.
    loose: HashSet<&'a str>,
    scopes: Vec<Scope<'a>>,
    told: HashSet<Key>,
    notes: Vec<RoveError>,
}

const ANY: &str = "?";

pub(super) fn find_kinds(statements: &[Stmt], info: &Checked) -> Vec<RoveError> {
    let mut all = Vec::new();
    all_functions(statements, &mut all);
    let mut k = Kinds {
        info,
        gives: HashMap::new(),
        hands: HashMap::new(),
        functions: HashMap::new(),
        loose: HashSet::new(),
        scopes: Vec::new(),
        told: HashSet::new(),
        notes: Vec::new(),
    };
    asked(statements, &mut k.loose);
    let mut twice = HashSet::new();
    for &f in &all {
        if k.functions.insert(&f.name.text, f).is_some() {
            twice.insert(f.name.text.as_str());
        }
        // A function can give a new value to a name from outside it.
        let mut own: HashSet<&str> = f.params.iter().map(|p| p.name.text.as_str()).collect();
        made_here(&f.body, &mut own);
        let mut set = HashSet::new();
        certain::names_assigned(&f.body, &mut set);
        k.loose.extend(set.difference(&own).copied());
        k.hands.insert(key(f.name.span), hands(f, info));
    }
    k.functions.retain(|name, _| !twice.contains(name));
    // One function gives back what another does, so look until nothing
    // new is found.
    for _ in 0..12 {
        let before = k.gives.clone();
        k.scopes.clear();
        k.enter(&[], statements);
        k.inside(statements);
        if k.gives == before {
            k.scopes.clear();
            k.enter(&[], statements);
            k.look_at(statements);
            return k.notes;
        }
    }
    Vec::new()
}

/// The names made in these lines, without those given a new value.
fn made_here<'a>(statements: &'a [Stmt], out: &mut HashSet<&'a str>) {
    for stmt in statements {
        match &stmt.kind {
            StmtKind::Let { name, .. } | StmtKind::For { name, .. } => {
                out.insert(&name.text);
            }
            StmtKind::Match { arms, .. } => {
                out.extend(arms.iter().flat_map(|a| a.pattern.names()).map(|n| n.text.as_str()));
            }
            StmtKind::Function(_) => continue,
            _ => {}
        }
        for block in blocks(stmt) {
            made_here(block, out);
        }
    }
}

/// The names, and the fields, whose kind something asks for: `kind(x)`.
fn asked<'a>(statements: &'a [Stmt], out: &mut HashSet<&'a str>) {
    for stmt in statements {
        for expr in expressions(stmt) {
            asked_in(expr, out);
        }
        for block in blocks(stmt) {
            asked(block, out);
        }
    }
}

fn asked_in<'a>(expr: &'a Expr, out: &mut HashSet<&'a str>) {
    match &expr.kind {
        ExprKind::Call { func, args } if matches!(&func.kind, ExprKind::Name(name) if name == "kind") => {
            for arg in args {
                match &arg.kind {
                    ExprKind::Name(name) => out.insert(name),
                    ExprKind::Field { name, .. } => out.insert(&name.text),
                    _ => false,
                };
            }
        }
        ExprKind::Lambda { body, .. } => asked_in(body, out),
        _ => {}
    }
    for part in parts(expr) {
        asked_in(part, out);
    }
}

/// For each value this function calls as a function: how many values it
/// gives it, when that's the same everywhere.
fn hands(f: &Function, info: &Checked) -> HashMap<usize, usize> {
    let mut remade = HashSet::new();
    changes::names_made(&f.body, &mut remade);
    let places = f.params.iter().enumerate();
    let places: HashMap<&str, usize> =
        places.map(|(i, p)| (p.name.text.as_str(), i)).filter(|(name, _)| !remade.contains(name)).collect();
    let mut found = HashMap::new();
    let mut unsure = HashSet::new();
    hands_in(&f.body, &places, info, &mut |place, count| {
        if *found.entry(place).or_insert(count) != count {
            unsure.insert(place);
        }
    });
    found.retain(|place, _| !unsure.contains(place));
    found
}

fn hands_in(statements: &[Stmt], places: &HashMap<&str, usize>, info: &Checked, out: &mut impl FnMut(usize, usize)) {
    for stmt in statements {
        if matches!(stmt.kind, StmtKind::Function(_)) {
            continue;
        }
        for expr in expressions(stmt) {
            hands_by(expr, places, info, out);
        }
        for block in blocks(stmt) {
            hands_in(block, places, info, out);
        }
    }
}

fn hands_by(expr: &Expr, places: &HashMap<&str, usize>, info: &Checked, out: &mut impl FnMut(usize, usize)) {
    let place = |e: &Expr| match &e.kind {
        ExprKind::Name(name) => places.get(name.as_str()).copied(),
        _ => None,
    };
    if let ExprKind::Call { func, args } = &expr.kind {
        match info.calls.get(&key(expr.span)) {
            Some(Callee::Builtin(b)) if module_of(b).is_none() && matches!(b.name, "map" | "filter") => {
                if let Some(place) = args.get(1).and_then(place) {
                    out(place, 1);
                }
            }
            None if !args.iter().any(|a| matches!(a.kind, ExprKind::Named { .. })) => {
                if let Some(place) = place(func) {
                    out(place, args.len());
                }
            }
            _ => {}
        }
    }
    for part in parts(expr) {
        hands_by(part, places, info, out);
    }
}

/// The kind of a value that could be either of these.
fn either(a: &str, b: &str) -> String {
    if a == b || b.is_empty() {
        return a.into();
    }
    if a.is_empty() {
        return b.into();
    }
    if is_list(a) && is_list(b) {
        return list_of_kind(&either(item_of(a), item_of(b)));
    }
    ANY.into()
}

fn is_list(kind: &str) -> bool {
    kind.starts_with("list")
}

/// What a list holds.
fn item_of(list: &str) -> &str {
    list.strip_prefix("list of ").unwrap_or(ANY)
}

fn list_of_kind(item: &str) -> String {
    // A function that puts what it gives back in a list never ends growing.
    if item == ANY || item.len() > 200 { "list".into() } else { format!("list of {item}") }
}

fn is_sure(kind: &str) -> bool {
    !kind.is_empty() && kind != ANY
}

/// The same without what's inside a list.
fn plain(kind: &str) -> &str {
    if is_list(kind) { "list" } else { kind }
}

fn shown(kind: &str) -> String {
    match plain(kind) {
        "number" => "a number".into(),
        "text" => "text".into(),
        "bool" => "a true/false value".into(),
        "list" => "a list".into(),
        "dict" => "a dictionary".into(),
        "function" => "a function".into(),
        record => described(record.rsplit('|').next().unwrap_or(record)),
    }
}

fn returned(returns: Returns) -> &'static str {
    match returns {
        Returns::Nothing => "",
        Returns::Number => "number",
        Returns::Text => "text",
        Returns::Bool => "bool",
        Returns::List | Returns::SameList => "list",
        Returns::Dict => "dict",
        _ => ANY,
    }
}

fn has_try(statements: &[Stmt]) -> bool {
    fn tries(expr: &Expr) -> bool {
        matches!(expr.kind, ExprKind::Try(_)) || parts(expr).into_iter().any(tries)
    }
    statements.iter().any(|stmt| {
        !matches!(stmt.kind, StmtKind::Function(_))
            && (expressions(stmt).into_iter().any(tries) || blocks(stmt).into_iter().any(|b| has_try(b)))
    })
}

impl<'a> Kinds<'a> {
    /// What something said to be of this kind holds: `price: number`.
    fn said(&self, kind: Option<&str>, unit: Option<usize>) -> String {
        let Some(kind) = kind else { return ANY.into() };
        if kind_words(kind).is_some() {
            return "text".into();
        }
        if let Some(item) = list_of(kind) {
            return list_of_kind(&self.said(Some(item), unit));
        }
        if matches!(kind, "number" | "text" | "bool" | "list" | "dict" | "function") {
            return kind.into();
        }
        if unit.is_some() {
            return ANY.into();
        }
        let mut named = self.info.types.iter().filter(|(_, t)| t.name == kind);
        match (named.next(), named.next()) {
            (Some((_, t)), None) if t.dict => "dict".into(),
            (Some((at, t)), None) => record(at, &t.name),
            _ => ANY.into(),
        }
    }

    fn type_of(&self, kind: &str) -> Option<&'a TypeInfo> {
        let (line, col) = kind.strip_prefix("record|")?.split('|').next()?.split_once(':')?;
        self.info.types.get(&(line.parse().ok()?, col.parse().ok()?))
    }

    fn holds(&self, name: &str) -> String {
        if !self.loose.contains(name) {
            for scope in self.scopes.iter().rev() {
                if let Some(kind) = scope.get(name) {
                    return kind.clone();
                }
            }
        }
        ANY.into()
    }

    /// Start a new scope with these values and the names made in these lines.
    fn enter(&mut self, params: &'a [Param], statements: &'a [Stmt]) {
        let mut scope = Scope::new();
        for param in params {
            let unit = param.kind.as_ref().and_then(|k| self.info.kind_units.get(&key(k.span)).copied());
            scope.insert(&param.name.text, self.said(param.kind.as_ref().map(|k| k.text.as_str()), unit));
        }
        self.scopes.push(scope);
        for _ in 0..12 {
            if !self.names_in(statements) {
                return;
            }
        }
        self.scopes.last_mut().expect("just made").values_mut().for_each(|kind| *kind = ANY.into());
    }

    fn put(&mut self, name: &'a str, kind: &str) -> bool {
        let held = self.scopes.last_mut().expect("in a scope").entry(name).or_default();
        let now = either(held, kind);
        let new = now != *held;
        *held = now;
        new
    }

    /// Note what each name made in these lines holds. True if that's news.
    fn names_in(&mut self, statements: &'a [Stmt]) -> bool {
        let mut new = false;
        for stmt in statements {
            match &stmt.kind {
                StmtKind::Function(f) => {
                    new |= self.put(&f.name.text, "function");
                    continue;
                }
                StmtKind::Test { .. } => continue,
                StmtKind::Let { name, value, kind, can_change, .. } => {
                    let held = match kind {
                        Some(k) => self.said(Some(&k.text), self.info.kind_units.get(&key(k.span)).copied()),
                        None => self.kind(value),
                    };
                    // What's added to a list later could be anything.
                    new |= self.put(&name.text, if *can_change { plain(&held) } else { &held });
                }
                StmtKind::For { name, items, .. } => {
                    let items = self.kind(items);
                    let item = match plain(&items) {
                        "list" => item_of(&items),
                        "text" => "text",
                        "" => "",
                        _ => ANY,
                    };
                    let item = item.to_string();
                    new |= self.put(&name.text, &item);
                }
                StmtKind::Assign { target: Expr { kind: ExprKind::Name(name), .. }, op, value } => {
                    let mut kind = self.kind(value);
                    if let Some(op) = op_of(*op) {
                        kind = self.worked_out(op, &self.holds(name), &kind);
                    }
                    if self.scopes.last().expect("in a scope").contains_key(name.as_str()) {
                        new |= self.put(name, plain(&kind));
                    }
                }
                StmtKind::Match { arms, .. } => {
                    for name in arms.iter().flat_map(|a| a.pattern.names()) {
                        new |= self.put(&name.text, ANY);
                    }
                }
                _ => {}
            }
            for block in blocks(stmt) {
                new |= self.names_in(block);
            }
        }
        new
    }

    /// Work out what every function made in these lines gives back.
    fn inside(&mut self, statements: &'a [Stmt]) {
        for stmt in statements {
            match &stmt.kind {
                StmtKind::Function(f) => {
                    self.enter(&f.params, &f.body);
                    self.inside(&f.body);
                    let fails = self.info.functions.get(&key(f.name.span)).is_none_or(|f| f.can_fail);
                    let gives = if fails || has_try(&f.body) { ANY.into() } else { self.given_back(&f.body) };
                    self.gives.insert(key(f.name.span), gives);
                    self.scopes.pop();
                }
                StmtKind::Test { .. } => {}
                _ => {
                    for block in blocks(stmt) {
                        self.inside(block);
                    }
                }
            }
        }
    }

    fn given_back(&self, statements: &[Stmt]) -> String {
        let mut out = String::new();
        for stmt in statements {
            match &stmt.kind {
                StmtKind::Function(_) => continue,
                StmtKind::Return { value: Some(value) } => out = either(&out, &self.kind(before_promises(value))),
                _ => {}
            }
            for block in blocks(stmt) {
                out = either(&out, &self.given_back(block));
            }
        }
        out
    }

    fn worked_out(&self, op: BinaryOp, left: &str, right: &str) -> String {
        let number = |kind: &str| kind == "number" || !self.info.operators;
        match op {
            BinaryOp::Add if left.is_empty() || right.is_empty() => String::new(),
            BinaryOp::Add if is_list(left) && is_list(right) || left == right && matches!(left, "number" | "text") => {
                either(left, right)
            }
            BinaryOp::Add => ANY.into(),
            BinaryOp::Subtract | BinaryOp::Multiply | BinaryOp::Divide | BinaryOp::Remainder => {
                if number(left) && number(right) { "number".into() } else { ANY.into() }
            }
            BinaryOp::And | BinaryOp::Or | BinaryOp::OrElse => either(left, right),
            _ => "bool".into(),
        }
    }

    /// What a value is, apart from `nothing`.
    fn kind(&self, expr: &Expr) -> String {
        match &expr.kind {
            ExprKind::Whole(_) | ExprKind::Decimal(_) => "number".into(),
            ExprKind::Text(_) | ExprKind::TextWithSlots(_) => "text".into(),
            ExprKind::Bool(_) => "bool".into(),
            ExprKind::Nothing => String::new(),
            ExprKind::Name(name) => self.holds(name),
            ExprKind::List(items) => list_of_kind(&items.iter().fold(String::new(), |all, e| either(&all, &self.kind(e)))),
            ExprKind::Dict(_) => "dict".into(),
            ExprKind::Lambda { .. } => "function".into(),
            ExprKind::Range { .. } => list_of_kind("number"),
            ExprKind::Unary { op: UnaryOp::Not, .. } => "bool".into(),
            ExprKind::Unary { .. } if !self.info.operators => "number".into(),
            ExprKind::Binary { op, left, right } => self.worked_out(*op, &self.kind(left), &self.kind(right)),
            ExprKind::IfValue { yes, no, .. } => either(&self.kind(yes), &self.kind(no)),
            // A setting can change what a built-in gives back.
            ExprKind::Tagged { expr, .. } => match self.info.calls.get(&key(expr.span)) {
                Some(Callee::User(_) | Callee::Module { .. }) => self.kind(expr),
                _ => ANY.into(),
            },
            ExprKind::Index { target, index } => {
                let target = self.kind(target);
                if self.kind(index) != "number" {
                    return ANY.into();
                }
                match plain(&target) {
                    "list" => item_of(&target).into(),
                    "text" => "text".into(),
                    _ => ANY.into(),
                }
            }
            ExprKind::Field { target, name } if !self.loose.contains(name.text.as_str()) => {
                let target = self.kind(target);
                if let Some(made) = self.type_of(&target) {
                    return made.field(&name.text).map_or(ANY.into(), |f| self.said(f.kind.as_deref(), f.unit));
                }
                if name.text == "length" && matches!(plain(&target), "list" | "text") { "number".into() } else { ANY.into() }
            }
            ExprKind::Call { func, args } => self.call_kind(expr, func, args),
            _ => ANY.into(),
        }
    }

    fn call_kind(&self, call: &Expr, func: &Expr, args: &[Expr]) -> String {
        let Some(callee) = self.info.calls.get(&key(call.span)) else {
            let ExprKind::Field { target, name } = &func.kind else { return ANY.into() };
            let methods = methods_of(plain(&self.kind(target)));
            return methods.iter().find(|m| m.name == name.text).map_or(ANY, |m| returned(m.returns)).into();
        };
        if self.info.stand_ins.contains(callee) {
            return ANY.into();
        }
        match callee {
            Callee::User(k) => self.gives.get(k).cloned().unwrap_or_default(),
            Callee::Module { .. } => match self.info.function(callee) {
                f if f.can_fail => ANY.into(),
                f => match f.gives {
                    Some(Shape::Number) => "number".into(),
                    Some(Shape::Text) => "text".into(),
                    Some(Shape::Bool) => "bool".into(),
                    Some(Shape::List) => "list".into(),
                    _ => ANY.into(),
                },
            },
            Callee::Type(k) => record(k, &self.info.types[k].name),
            Callee::Builtin(b) if module_of(b).is_some() => returned(b.returns).into(),
            Callee::Builtin(b) => {
                let first = args.first().map_or(ANY.into(), |a| self.kind(a));
                match (b.name, b.returns) {
                    ("map", _) => list_of_kind(&args.get(1).map_or(ANY.into(), |f| self.made_by(f, item_of(&first)))),
                    (_, Returns::SameList) if is_list(&first) => first,
                    (_, Returns::SameKind) => first,
                    (_, Returns::ItemOfFirst) if args.len() == 1 => item_of(&first).into(),
                    (_, returns) => returned(returns).into(),
                }
            }
            _ => ANY.into(),
        }
    }

    /// What `map` gets from this function, given items of this kind.
    fn made_by(&self, f: &Expr, item: &str) -> String {
        match &f.kind {
            ExprKind::Lambda { params, body } if params.len() == 1 => {
                let mut inner = Kinds {
                    info: self.info,
                    gives: self.gives.clone(),
                    hands: HashMap::new(),
                    functions: HashMap::new(),
                    loose: self.loose.clone(),
                    scopes: self.scopes.clone(),
                    told: HashSet::new(),
                    notes: Vec::new(),
                };
                inner.scopes.push(HashMap::from([(params[0].name.text.as_str(), item.to_string())]));
                inner.kind(body)
            }
            _ => match self.function_named(f) {
                Some(f) => self.gives.get(&key(f.name.span)).cloned().unwrap_or_default(),
                None => ANY.into(),
            },
        }
    }

    /// The function this names, when it can only be that one.
    fn function_named(&self, expr: &Expr) -> Option<&'a Function> {
        let ExprKind::Name(name) = &expr.kind else { return None };
        (self.holds(name) == "function").then(|| self.functions.get(name.as_str()).copied())?
    }

    fn tell(&mut self, message: String, at: Span, fix: Option<String>, pointer: Option<String>) {
        if self.told.insert(key(at)) {
            let mut problem = RoveError::new(message, at);
            if let Some(fix) = fix {
                problem = problem.with_fix(fix);
            }
            if let Some(pointer) = pointer {
                problem = problem.with_pointer(pointer);
            }
            self.notes.push(problem);
        }
    }

    fn look_at(&mut self, statements: &'a [Stmt]) {
        for stmt in statements {
            match &stmt.kind {
                StmtKind::Function(f) => {
                    self.enter(&f.params, &f.body);
                    self.look_at(&f.body);
                    self.scopes.pop();
                    continue;
                }
                StmtKind::Test { .. } => continue,
                _ => {}
            }
            for expr in expressions(stmt) {
                self.look(expr);
            }
            for block in blocks(stmt) {
                self.look_at(block);
            }
        }
    }

    fn look(&mut self, expr: &'a Expr) {
        match &expr.kind {
            ExprKind::Binary { op, left, right } => self.binary(*op, left, right, expr.span),
            ExprKind::Field { target, name } => self.field(target, name),
            ExprKind::Index { target, .. } => {
                let kind = self.kind(target);
                if is_sure(&kind) && !matches!(plain(&kind), "list" | "text" | "dict") {
                    self.tell(
                        format!("only lists, text and dictionaries can be looked into with [ ], but this is {}.", shown(&kind)),
                        target.span,
                        None,
                        None,
                    );
                }
                self.missing(target);
            }
            ExprKind::Call { func, args } => {
                match (self.info.calls.get(&key(expr.span)), &func.kind) {
                    (None, ExprKind::Field { target, name }) => self.method(target, name),
                    (None, _) => self.look(func),
                    (Some(callee), _) => self.call(callee, func, args),
                }
                args.iter().for_each(|arg| self.look(arg));
                return;
            }
            _ => {}
        }
        for part in parts(expr) {
            self.look(part);
        }
    }

    /// A call that can give back nothing, used at once as if it couldn't.
    fn missing(&mut self, value: &Expr) {
        if matches!(value.kind, ExprKind::Call { .. } | ExprKind::Tagged { .. })
            && missing::can_be_nothing(value, self.info)
            && self.told.insert(key(value.span))
        {
            let from = called(value);
            self.notes.push(note(
                format!("{from} can give back nothing, and nothing here checks."),
                value.span,
                format!("say what to use then:\n    {from}(...) or else ...\nor check first:\n    let found = {from}(...)\n    if found == nothing:\n        return ..."),
            ));
        }
    }

    fn binary(&mut self, op: BinaryOp, left: &Expr, right: &Expr, at: Span) {
        let words = match op {
            BinaryOp::Add => "add",
            BinaryOp::Subtract => "subtract",
            BinaryOp::Multiply => "multiply",
            BinaryOp::Divide => "divide",
            BinaryOp::Remainder => "find the remainder of",
            BinaryOp::Less | BinaryOp::LessOrEqual | BinaryOp::Greater | BinaryOp::GreaterOrEqual => "compare",
            _ => return,
        };
        let (a, b) = (self.kind(left), self.kind(right));
        let (a, b) = (plain(&a), plain(&b));
        // A type can say what `+` does to its values.
        if self.info.operators && (a.starts_with("record") || b.starts_with("record")) {
            return;
        }
        let differ = is_sure(a) && is_sure(b) && a != b;
        let at = Span::new(at.line, at.col, op.symbol().len());
        let texts = a == "text" || b == "text";
        if words == "add" {
            if differ {
                let fix = texts.then(|| "put the value inside the text with curly braces, like \"Total: {total}\"".into());
                self.tell(format!("I can't add {} and {}.", shown(a), shown(b)), at, fix, None);
            }
        } else if words == "compare" {
            if differ {
                let fix = (texts && (a == "number" || b == "number"))
                    .then(|| "turn text into a number first, like: number(age)".into());
                self.tell(format!("I can't compare {} with {} using {}.", shown(a), shown(b), op.symbol()), at, fix, None);
            }
        } else if let Some(bad) = [a, b].into_iter().find(|k| is_sure(k) && *k != "number") {
            let fix = texts.then(|| "turn text into a number first, like: number(age)".into());
            self.tell(format!("I can only {words} numbers, but this is {}.", shown(bad)), at, fix, None);
        }
        if words != "compare" {
            self.missing(left);
            self.missing(right);
        }
    }

    fn no_field(&mut self, made: &TypeInfo, name: &Name) {
        let names: Vec<&str> = made.fields.iter().map(|f| f.name.as_str()).collect();
        let pointer = did_you_mean(&name.text, names.iter().copied()).map(|guess| format!("did you mean \"{guess}\"?"));
        let fix = pointer.is_none().then(|| format!("the fields of {} are: {}", made.name, names.join(", ")));
        self.tell(format!("{} doesn't have a field called \"{}\".", made.name, name.text), name.span, fix, pointer);
    }

    fn field(&mut self, target: &Expr, name: &Name) {
        let kind = self.kind(target);
        if let Some(made) = self.type_of(&kind) {
            if made.field(&name.text).is_none() {
                self.no_field(made, name);
            }
        } else if matches!(kind.as_str(), "number" | "bool" | "text") && !(name.text == "length" && kind == "text") {
            self.tell(format!("{} doesn't have anything called \".{}\".", shown(&kind), name.text), name.span, None, None);
        }
        self.missing(target);
    }

    fn method(&mut self, target: &'a Expr, name: &Name) {
        let kind = self.kind(target);
        if let Some(made) = self.type_of(&kind) {
            if made.field(&name.text).is_none() {
                self.no_field(made, name);
            }
        } else if matches!(plain(&kind), "number" | "bool" | "text" | "list") {
            let methods = methods_of(plain(&kind));
            if !methods.iter().any(|m| m.name == name.text) {
                let pointer = did_you_mean(&name.text, methods.iter().map(|m| m.name)).map(|guess| format!("did you mean \".{guess}()\"?"));
                self.tell(
                    format!("{} doesn't have an action called \".{}()\".", shown(&kind), name.text),
                    name.span,
                    None,
                    pointer,
                );
            }
        }
        self.missing(target);
        self.look(target);
    }

    fn call(&mut self, callee: &Callee, func: &Expr, args: &'a [Expr]) {
        let name = match &func.kind {
            ExprKind::Name(name) => name.clone(),
            ExprKind::Field { name, .. } => name.text.clone(),
            _ => return,
        };
        let wants = match callee {
            Callee::Builtin(b) if module_of(b).is_none() && matches!(b.name, "map" | "filter") => {
                if let [items, Expr { kind: ExprKind::Lambda { params, body }, .. }] = args {
                    if let [param] = params.as_slice() {
                        let item = item_of(&self.kind(items)).to_string();
                        self.scopes.push(HashMap::from([(param.name.text.as_str(), item)]));
                        self.look(body);
                        self.scopes.pop();
                    }
                }
                return;
            }
            Callee::User(k) => &self.info.functions[k].kinds,
            Callee::Type(k) => &self.info.types[k].fields,
            _ => return,
        };
        let hands = match callee {
            Callee::User(k) => self.hands.get(k).cloned().unwrap_or_default(),
            _ => HashMap::new(),
        };
        for (slot, arg) in self.info.slots(callee, args).into_iter().zip(args.iter().map(without_name)) {
            let Some(param) = wants.get(slot) else { continue };
            let want = self.said(param.kind.as_deref(), param.unit);
            let got = self.kind(arg);
            if is_sure(&want) && is_sure(&got) && plain(&want) != plain(&got) {
                let message = match callee {
                    Callee::User(_) => format!("{name} needs {} for {}, but this is {}.", shown(&want), param.name, shown(&got)),
                    _ => format!("{name}'s {} should be {}, but this is {}.", param.name, shown(&want), shown(&got)),
                };
                self.tell(message, arg.span, None, None);
            }
            let takes = match &arg.kind {
                ExprKind::Lambda { params, .. } => Some(lambda_arity(params)),
                _ => self.function_named(arg).map(|f| lambda_arity(&f.params)),
            };
            if let (Some(count), Some((required, total))) = (hands.get(&slot), takes) {
                if *count < required || *count > total {
                    let needs = if *count < required { required } else { total };
                    self.tell(
                        format!(
                            "{name} gives {} {} each time it calls it, but this function takes {needs}.",
                            param.name,
                            values(&count.to_string(), *count)
                        ),
                        arg.span,
                        None,
                        None,
                    );
                }
            }
        }
    }
}

fn record(at: &Key, name: &str) -> String {
    format!("record|{}:{}|{name}", at.0, at.1)
}

fn methods_of(kind: &str) -> &'static [Method] {
    match kind {
        "list" => LIST_METHODS,
        "text" => TEXT_METHODS,
        "dict" => DICT_METHODS,
        _ => &[],
    }
}
