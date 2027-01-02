//! Values given to a function in the wrong order, or of the wrong kind.
//!
//! `fn grid(things, shop)` doesn't say what it takes, but its lines do: one
//! goes through `things` with `map`, another reads `shop.currency`. So
//! `grid(shop, found)` can only stop. `rove check` points at the value with
//! a note.
//!
//! What a name holds is worked out from what every run of its function does
//! with it: a list for `map`, a number to multiply, a value whose parts
//! have names. When two lines disagree, or a line asks for its `kind`, or
//! it gets a new value later, nothing is said about it. The same goes for
//! what a function gives back.
//!
//! Two values of the same kind, like `move(to, from)` where the function
//! says `fn move(from, to)`, are told apart by their names.

use super::results::{all_functions, called, expressions, parts};
use super::*;

/// What a value is, as far as its use tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Number,
    Text,
    Bool,
    List,
    /// A dictionary or a record: its parts have names.
    Named,
    Function,
    /// Something C gave back, like an open database.
    Pointer,
}

impl Shape {
    fn described(self) -> &'static str {
        match self {
            Shape::Number => "a number",
            Shape::Text => "text",
            Shape::Bool => "true or false",
            Shape::List => "a list",
            Shape::Named => "a dictionary or a record",
            Shape::Function => "a function",
            Shape::Pointer => "something from C",
        }
    }

    /// The kind a field is declared with. A name that isn't a kind is a type.
    pub fn of_field(kind: &str) -> Option<Shape> {
        if kind_words(kind).is_some() {
            return Some(Shape::Text);
        }
        if list_of(kind).is_some() {
            return Some(Shape::List);
        }
        match kind {
            "number" => Some(Shape::Number),
            "text" => Some(Shape::Text),
            "bool" => Some(Shape::Bool),
            "list" => Some(Shape::List),
            "function" => Some(Shape::Function),
            "any" => None,
            _ => Some(Shape::Named),
        }
    }

    fn of_type(ty: Ty) -> Option<Shape> {
        match ty {
            Ty::Number => Some(Shape::Number),
            Ty::Text => Some(Shape::Text),
            Ty::List => Some(Shape::List),
            Ty::Dict => Some(Shape::Named),
            _ => None,
        }
    }

    fn of_c(kind: &str) -> Option<Shape> {
        match kind {
            "text" => Some(Shape::Text),
            "int" | "long" | "float" | "double" => Some(Shape::Number),
            "pointer" => Some(Shape::Pointer),
            _ => None,
        }
    }

    /// Text or a number written out.
    fn written(expr: &Expr) -> Option<Shape> {
        match &expr.kind {
            ExprKind::Whole(_) | ExprKind::Decimal(_) => Some(Shape::Number),
            ExprKind::Text(_) | ExprKind::TextWithSlots(_) => Some(Shape::Text),
            ExprKind::Bool(_) => Some(Shape::Bool),
            ExprKind::List(_) => Some(Shape::List),
            ExprKind::Dict(_) => Some(Shape::Named),
            _ => None,
        }
    }

    fn of(returns: Returns) -> Option<Shape> {
        match returns {
            Returns::Number => Some(Shape::Number),
            Returns::Text => Some(Shape::Text),
            Returns::Bool => Some(Shape::Bool),
            Returns::List | Returns::SameList => Some(Shape::List),
            Returns::Dict => Some(Shape::Named),
            _ => None,
        }
    }
}

/// What is known about one name.
#[derive(Clone, Default)]
struct Held {
    /// It's made once, from a value of this shape.
    made_as: Option<Shape>,
    uses: Vec<Use>,
    /// What it's compared with, what it is when it's left out, and what
    /// the functions it's given to most likely take.
    hints: Vec<Use>,
    /// It could hold several things, so nothing is said about it.
    unclear: bool,
    /// It was made with its kind, so a new value has that kind too.
    keeps: bool,
}

#[derive(Clone, Copy)]
struct Use {
    shape: Shape,
    /// Every run of the function uses it that way.
    sure: bool,
    /// The call it was given to, if that's what the use is.
    given_to: Option<Key>,
}

impl Held {
    /// `except`: a call that's being looked at. What it was given says
    /// nothing about what it should have been given.
    fn shape(&self, except: Option<Key>) -> Option<Shape> {
        if self.unclear || self.made_as.is_some() {
            return self.made_as.filter(|_| !self.unclear);
        }
        let mut uses = self.uses.iter().filter(|u| except.is_none() || u.given_to != except);
        let first = uses.clone().next()?.shape;
        (uses.clone().all(|u| u.shape == first) && uses.any(|u| u.sure)).then_some(first)
    }

    /// The same, with less to go on.
    fn likely(&self, except: Option<Key>) -> Option<Shape> {
        if self.unclear || self.made_as.is_some() {
            return self.made_as.filter(|_| !self.unclear);
        }
        let uses = self.uses.iter().chain(&self.hints).filter(|u| except.is_none() || u.given_to != except);
        agree(uses.map(|u| Some(u.shape)))
    }
}

/// The one shape all of these are, if there is one.
fn agree(shapes: impl IntoIterator<Item = Option<Shape>>) -> Option<Shape> {
    let mut shapes = shapes.into_iter();
    let first = shapes.next()??;
    shapes.all(|s| s == Some(first)).then_some(first)
}

/// The names made in a function, or at the top of the file.
struct Names<'a> {
    info: &'a Checked,
    held: HashMap<&'a str, Held>,
}

/// Work out what every function takes and gives back. One hands its values
/// on to another, so look until nothing changes.
pub(super) fn find_shapes(statements: &[Stmt], info: &mut Checked) {
    let mut functions = Vec::new();
    all_functions(statements, &mut functions);
    for function in &functions {
        if let Some(known) = info.functions.get_mut(&key(function.name.span)) {
            known.find_units(function, &info.kind_units);
        }
    }
    for _ in 0..10 {
        let mut changed = false;
        let top = Names::new(&[], statements, info).held;
        let top = top.into_iter().map(|(name, held)| (name.to_string(), held)).collect::<HashMap<_, _>>();
        for function in &functions {
            let k = key(function.name.span);
            let names = Names::new(&function.params, &function.body, info);
            let takes: Vec<_> = function.params.iter().map(|p| declared(p).or_else(|| names.known(&p.name.text))).collect();
            let likely: Vec<_> = function.params.iter().map(|p| names.held[p.name.text.as_str()].likely(None)).collect();
            let mut given = Vec::new();
            names.gives(&function.body, &top, &mut given);
            let gives = agree(given);
            if let Some(known) = info.functions.get_mut(&k) {
                if known.takes != takes || known.likely != likely || known.gives != gives {
                    known.takes = takes;
                    known.likely = likely;
                    known.gives = gives;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    // What this file's own calls agree on, for the files that use it.
    let given = Given::new(statements, info);
    for function in &functions {
        let k = key(function.name.span);
        let Some(known) = info.functions.get_mut(&k) else { continue };
        for i in 0..known.likely.len() {
            if known.likely[i].is_none() {
                known.likely[i] = given.agreed(&Callee::User(k), i, None);
            }
        }
    }
}

/// What a parameter says it takes, like `width: number`.
fn declared(param: &Param) -> Option<Shape> {
    param.kind.as_ref().and_then(|k| Shape::of_field(&k.text))
}

/// What every call gives to each function.
struct Given(HashMap<String, Vec<(Key, Vec<Option<Shape>>)>>);

impl Given {
    fn new(statements: &[Stmt], info: &Checked) -> Given {
        let mut given = Given(HashMap::new());
        every_call(statements, info, &mut |names, top, _, call, callee, args| {
            let mut shapes = Vec::new();
            for (slot, arg) in info.slots(callee, args).into_iter().zip(args).filter(|(slot, _)| *slot != usize::MAX) {
                shapes.resize(shapes.len().max(slot + 1), None);
                shapes[slot] = names.shape(without_name(arg), top, Some(key(call.span)));
            }
            given.0.entry(format!("{callee:?}")).or_default().push((key(call.span), shapes));
        });
        given
    }

    /// The shape that at least two calls give for this value, when no call
    /// gives another.
    fn agreed(&self, callee: &Callee, place: usize, except: Option<Key>) -> Option<Shape> {
        let calls = self.0.get(&format!("{callee:?}"))?.iter().filter(|(at, _)| Some(*at) != except);
        let shapes: Vec<_> = calls.filter_map(|(_, shapes)| shapes.get(place).copied().flatten()).collect();
        if shapes.len() < 2 { None } else { agree(shapes.into_iter().map(Some)) }
    }
}

/// A note for each call that gets a value where another one goes.
pub(super) fn wrong_places(statements: &[Stmt], info: &Checked, notes: &mut Vec<RoveError>) {
    let given = Given::new(statements, info);
    every_call(statements, info, &mut |names, top, inside, call, callee, args| {
        notes.extend(wrong_place(names, top, inside, &given, call, callee, args));
    });
}

type Seen<'s> = dyn FnMut(&Names, &HashMap<String, Held>, Option<Key>, &Expr, &Callee, &[Expr]) + 's;

/// Show `seen` each call to a function or a type written in Rove: the names
/// around it, the names at the top of the file, and the function it's in.
fn every_call(statements: &[Stmt], info: &Checked, seen: &mut Seen) {
    let names = Names::new(&[], statements, info);
    let top: HashMap<_, _> = names.held.iter().map(|(name, held)| (name.to_string(), held.clone())).collect();
    let mut look = Look { names, top: &top, inside: None, seen };
    look.block(statements);
    let mut functions = Vec::new();
    all_functions(statements, &mut functions);
    for function in functions {
        look.names = Names::new(&function.params, &function.body, info);
        look.inside = Some(key(function.name.span));
        look.block(&function.body);
    }
}

/// What a method can only be called on, like text for `.trim()`.
fn owner(name: &str) -> Option<Shape> {
    let has = |methods: &[Method]| methods.iter().any(|m| m.name == name);
    match (has(TEXT_METHODS), has(LIST_METHODS), has(DICT_METHODS)) {
        (true, false, false) => Some(Shape::Text),
        (false, true, false) => Some(Shape::List),
        (false, false, _) => Some(Shape::Named),
        _ => None,
    }
}

impl<'a> Names<'a> {
    fn new(params: &'a [Param], body: &'a [Stmt], info: &'a Checked) -> Names<'a> {
        let mut names = Names { info, held: HashMap::new() };
        names.make_all(params);
        names.find_names(body);
        names.changed_inside(body);
        names.block(body, true);
        names
    }

    fn known(&self, name: &str) -> Option<Shape> {
        self.held.get(name)?.shape(None)
    }

    /// A name made twice could hold two things.
    fn make(&mut self, name: &'a str) {
        let unclear = self.held.contains_key(name);
        self.held.insert(name, Held { unclear, ..Held::default() });
    }

    fn make_all(&mut self, params: &'a [Param]) {
        for param in params {
            self.make(&param.name.text);
            if param.kind.is_some() {
                let held = self.held.get_mut(param.name.text.as_str()).expect("just made");
                // Or nothing, for some: then what it holds when it's there.
                held.made_as = declared(param);
                held.unclear |= held.made_as.is_none();
                continue;
            }
            if let Some(shape) = param.default.as_ref().and_then(Shape::written) {
                self.held.get_mut(param.name.text.as_str()).expect("just made").hints.push(Use { shape, sure: false, given_to: None });
            }
        }
    }

    fn unclear(&mut self, expr: &Expr) {
        if let ExprKind::Name(name) = &expr.kind {
            if let Some(held) = self.held.get_mut(name.as_str()).filter(|held| !held.keeps) {
                held.unclear = true;
            }
        }
    }

    /// A function inside this one has names of its own, but it can change
    /// one of these.
    fn changed_inside(&mut self, statements: &[Stmt]) {
        for stmt in statements {
            if let StmtKind::Function(f) = &stmt.kind {
                self.changed_in(&f.body);
            }
            for block in rove_reader::lower::blocks(stmt) {
                self.changed_inside(block);
            }
        }
    }

    fn find_names(&mut self, statements: &'a [Stmt]) {
        for stmt in statements {
            match &stmt.kind {
                StmtKind::Let { name, kind, .. } => {
                    self.make(&name.text);
                    self.held.get_mut(name.text.as_str()).expect("just made").keeps = kind.is_some();
                }
                StmtKind::For { name, .. } => self.make(&name.text),
                StmtKind::Function(_) | StmtKind::Test { .. } => continue,
                StmtKind::Match { arms, .. } => {
                    for name in arms.iter().flat_map(|a| a.pattern.names()) {
                        self.make(&name.text);
                    }
                }
                _ => {}
            }
            for expr in expressions(stmt) {
                self.find_in(expr);
            }
            for block in rove_reader::lower::blocks(stmt) {
                self.find_names(block);
            }
        }
    }

    fn changed_in(&mut self, statements: &[Stmt]) {
        for stmt in statements {
            if let StmtKind::Assign { target, .. } = &stmt.kind {
                self.unclear(target);
            }
            for block in rove_reader::lower::blocks(stmt) {
                self.changed_in(block);
            }
        }
    }

    fn find_in(&mut self, expr: &'a Expr) {
        if let ExprKind::Lambda { params, body } = &expr.kind {
            self.make_all(params);
            self.find_in(body);
        }
        for part in parts(expr) {
            self.find_in(part);
        }
    }

    /// `expr` is used as a `shape`. `sure`: each time the function runs.
    fn used_as(&mut self, expr: &Expr, shape: Shape, sure: bool) {
        self.used(expr, Use { shape, sure, given_to: None });
    }

    fn hint(&mut self, expr: &Expr, shape: Shape, given_to: Option<Key>) {
        if let ExprKind::Name(name) = &expr.kind {
            if let Some(held) = self.held.get_mut(name.as_str()) {
                held.hints.push(Use { shape, sure: false, given_to });
            }
        }
    }

    fn used(&mut self, expr: &Expr, how: Use) {
        let ExprKind::Name(name) = &expr.kind else { return };
        if let Some(held) = self.held.get_mut(name.as_str()) {
            held.uses.push(how);
        }
    }

    fn block(&mut self, statements: &'a [Stmt], sure: bool) {
        for stmt in statements {
            let mut inside = sure;
            match &stmt.kind {
                StmtKind::Function(_) | StmtKind::Test { .. } => continue,
                StmtKind::If { condition, .. } | StmtKind::While { condition, .. } => {
                    self.hint(condition, Shape::Bool, None);
                    inside = false;
                }
                StmtKind::Match { .. } => inside = false,
                StmtKind::Assign { target, op: AssignOp::Set, .. } => self.unclear(target),
                StmtKind::Let { name, value, kind, .. } => {
                    let said = kind.as_ref().and_then(|kind| Shape::of_field(&kind.text));
                    let shape = said.or_else(|| self.shape(value, &HashMap::new(), None));
                    self.held.get_mut(name.text.as_str()).expect("made in find_names").made_as = shape;
                }
                _ => {}
            }
            for (i, expr) in expressions(stmt).into_iter().enumerate() {
                // Only what comes first in a match is always looked at.
                self.uses(expr, sure && (i == 0 || !matches!(stmt.kind, StmtKind::Match { .. })));
            }
            for block in rove_reader::lower::blocks(stmt) {
                self.block(block, inside);
            }
        }
    }

    fn uses(&mut self, expr: &'a Expr, sure: bool) {
        match &expr.kind {
            ExprKind::Binary { op: BinaryOp::And | BinaryOp::Or | BinaryOp::OrElse, left, right } => {
                self.uses(left, sure);
                self.uses(right, false);
                return;
            }
            ExprKind::Binary {
                op: BinaryOp::Subtract | BinaryOp::Multiply | BinaryOp::Divide | BinaryOp::Remainder,
                left,
                right,
            } if !self.info.operators => {
                self.used_as(left, Shape::Number, sure);
                self.used_as(right, Shape::Number, sure);
            }
            ExprKind::Binary {
                op: op @ (BinaryOp::Add | BinaryOp::Less | BinaryOp::LessOrEqual | BinaryOp::Greater | BinaryOp::GreaterOrEqual
                | BinaryOp::Equal | BinaryOp::NotEqual),
                left,
                right,
            } if !self.info.operators => {
                for (name, other) in [(left, right), (right, left)] {
                    let Some(shape) = Shape::written(other) else { continue };
                    if matches!(op, BinaryOp::Equal | BinaryOp::NotEqual) {
                        self.hint(name, shape, None);
                    } else {
                        self.used_as(name, shape, sure);
                    }
                }
            }
            ExprKind::Unary { op: UnaryOp::Not, operand } => self.hint(operand, Shape::Bool, None),
            ExprKind::IfValue { condition, yes, no } => {
                self.hint(condition, Shape::Bool, None);
                self.uses(condition, sure);
                self.uses(yes, false);
                self.uses(no, false);
                return;
            }
            ExprKind::Lambda { body, .. } => self.uses(body, sure),
            ExprKind::Field { target, name } if name.text != "length" => self.used_as(target, Shape::Named, sure),
            ExprKind::Index { target, index } if matches!(index.kind, ExprKind::Text(_)) => {
                self.used_as(target, Shape::Named, sure);
            }
            ExprKind::Call { func, args } => {
                if self.call(expr, func, args, sure) {
                    for arg in args {
                        self.uses(arg, sure);
                    }
                }
                return;
            }
            _ => {}
        }
        for part in parts(expr) {
            self.uses(part, sure);
        }
    }

    /// What a call says about the values it's given. False when what's
    /// inside says nothing.
    fn call(&mut self, call: &Expr, func: &'a Expr, args: &[Expr], sure: bool) -> bool {
        let info = self.info;
        match info.calls.get(&key(call.span)) {
            Some(Callee::Builtin(b)) if module_of(b).is_none() => match b.name {
                // It may be there to stop.
                "attempt" | "spawn" => return false,
                "kind" => args.iter().for_each(|a| self.unclear(a)),
                "round" => self.used_as(&args[0], Shape::Number, sure),
                "map" | "filter" => {
                    self.used_as(&args[0], Shape::List, sure);
                    self.used_as(&args[1], Shape::Function, sure);
                }
                "sort" | "average" | "sum" | "min" | "max" | "join" => self.used_as(&args[0], Shape::List, sure),
                _ => {}
            },
            Some(callee @ (Callee::User(_) | Callee::Module { .. })) => {
                let function = info.function(callee);
                for (i, arg) in info.slots(callee, args).into_iter().zip(args.iter().map(without_name)) {
                    if let Some(shape) = function.takes.get(i).copied().flatten() {
                        self.used(arg, Use { shape, sure, given_to: Some(key(call.span)) });
                    } else if let Some(shape) = function.likely.get(i).copied().flatten() {
                        self.hint(arg, shape, Some(key(call.span)));
                    }
                }
            }
            Some(Callee::Builtin(b)) => {
                let module = module_of(b).map_or("", |m| m.name);
                for (arg, wanted) in args.iter().zip(module_wants(module, b.name)) {
                    if let Some(shape) = Shape::of_type(*wanted) {
                        self.used_as(arg, shape, sure);
                    }
                }
            }
            Some(callee @ (Callee::Type(_) | Callee::ModuleType { .. })) => {
                let takes = places(callee, info).1;
                for (i, arg) in info.slots(callee, args).into_iter().zip(args.iter().map(without_name)) {
                    if let Some(shape) = takes.get(i).copied().flatten() {
                        self.used(arg, Use { shape, sure, given_to: Some(key(call.span)) });
                    }
                }
            }
            Some(Callee::From { .. }) => {}
            Some(Callee::C(k)) => {
                for (arg, (_, kind)) in args.iter().zip(&info.c_functions[k].params) {
                    if let Some(shape) = Shape::of_c(kind) {
                        self.used_as(arg, shape, sure);
                    }
                }
            }
            None => match &func.kind {
                ExprKind::Field { target, name } => {
                    if !info.fields.contains(&name.text) {
                        if let Some(shape) = owner(&name.text) {
                            self.used_as(target, shape, sure);
                        }
                    }
                    self.uses(target, sure);
                }
                _ => self.uses(func, sure),
            },
        }
        true
    }

    /// The shape of a value, when there's no doubt. `top`: the names at the
    /// top of the file. `except`: see [`Held::shape`].
    fn shape(&self, expr: &Expr, top: &HashMap<String, Held>, except: Option<Key>) -> Option<Shape> {
        match &expr.kind {
            ExprKind::Whole(_) | ExprKind::Decimal(_) => Some(Shape::Number),
            ExprKind::Text(_) | ExprKind::TextWithSlots(_) => Some(Shape::Text),
            ExprKind::Bool(_) => Some(Shape::Bool),
            ExprKind::List(_) => Some(Shape::List),
            ExprKind::Dict(_) => Some(Shape::Named),
            ExprKind::Lambda { .. } => Some(Shape::Function),
            ExprKind::Name(name) => match self.held.get(name.as_str()) {
                Some(held) => held.shape(except),
                None => top.get(name)?.shape(except),
            },
            ExprKind::Tagged { expr, .. } => self.shape(expr, top, except),
            ExprKind::Field { name, .. } if name.text == "length" && !self.info.fields.contains("length") => {
                Some(Shape::Number)
            }
            ExprKind::IfValue { yes, no, .. } => {
                if self.gives_none(yes) {
                    return self.shape(no, top, except);
                }
                let shape = self.shape(yes, top, except);
                shape.filter(|_| self.gives_none(no) || self.shape(no, top, except) == shape)
            }
            ExprKind::Binary { op, left, right } => match op {
                BinaryOp::Add => {
                    let shape = self.shape(left, top, except);
                    shape.filter(|_| !self.info.operators && self.shape(right, top, except) == shape)
                }
                BinaryOp::Subtract | BinaryOp::Multiply | BinaryOp::Divide | BinaryOp::Remainder => {
                    Some(Shape::Number).filter(|_| !self.info.operators)
                }
                BinaryOp::And | BinaryOp::Or | BinaryOp::OrElse => None,
                _ => Some(Shape::Bool),
            },
            ExprKind::Call { func, .. } => match self.info.calls.get(&key(expr.span)) {
                Some(Callee::Builtin(b)) => Shape::of(b.returns),
                Some(callee @ (Callee::User(_) | Callee::Module { .. })) => self.info.function(callee).gives,
                Some(Callee::Type(_) | Callee::ModuleType { .. }) => Some(Shape::Named),
                Some(Callee::From { .. }) => None,
                Some(Callee::C(k)) => self.info.c_functions[k].returns.as_deref().and_then(Shape::of_c),
                None => match &func.kind {
                    ExprKind::Field { name, .. } if !self.info.fields.contains(&name.text) => {
                        owner(&name.text)?;
                        let methods = TEXT_METHODS.iter().chain(LIST_METHODS).chain(DICT_METHODS);
                        methods.into_iter().find(|m| m.name == name.text).and_then(|m| Shape::of(m.returns))
                    }
                    _ => None,
                },
            },
            _ => None,
        }
    }

    fn likely(&self, expr: &Expr, top: &HashMap<String, Held>, except: Option<Key>) -> Option<Shape> {
        let ExprKind::Name(name) = &expr.kind else { return None };
        self.held.get(name.as_str()).or_else(|| top.get(name))?.likely(except)
    }

    /// `nothing`, or a `stop(...)`: it says nothing about the rest.
    fn gives_none(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Nothing => true,
            ExprKind::Call { .. } => {
                matches!(self.info.calls.get(&key(expr.span)), Some(Callee::Builtin(b)) if b.name == "stop")
            }
            _ => false,
        }
    }

    /// The shape of everything these lines give back.
    fn gives(&self, statements: &[Stmt], top: &HashMap<String, Held>, out: &mut Vec<Option<Shape>>) {
        for stmt in statements {
            match &stmt.kind {
                StmtKind::Function(_) => continue,
                StmtKind::Return { value: Some(value) } if !self.gives_none(value) => out.push(self.shape(value, top, None)),
                _ => {}
            }
            for block in rove_reader::lower::blocks(stmt) {
                self.gives(block, top, out);
            }
        }
    }
}

/// Looking through the calls.
struct Look<'a, 'n, 's> {
    names: Names<'a>,
    top: &'n HashMap<String, Held>,
    /// The function the lines are in.
    inside: Option<Key>,
    seen: &'n mut Seen<'s>,
}

impl Look<'_, '_, '_> {
    fn block(&mut self, statements: &[Stmt]) {
        for stmt in statements {
            // A test that stops has failed, as it should.
            if matches!(stmt.kind, StmtKind::Function(_) | StmtKind::Test { .. }) {
                continue;
            }
            for expr in expressions(stmt) {
                self.expr(expr);
            }
            for block in rove_reader::lower::blocks(stmt) {
                self.block(block);
            }
        }
    }

    fn expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Lambda { body, .. } => self.expr(body),
            ExprKind::Call { args, .. } => match self.names.info.calls.get(&key(expr.span)) {
                Some(Callee::Builtin(b)) if b.name == "attempt" => return,
                Some(callee @ (Callee::User(_) | Callee::Module { .. } | Callee::Type(_) | Callee::ModuleType { .. })) => {
                    (self.seen)(&self.names, self.top, self.inside, expr, callee, args);
                }
                _ => {}
            },
            _ => {}
        }
        for part in parts(expr) {
            self.expr(part);
        }
    }
}

/// The names of what it takes, what each has to be, and what each most
/// likely is.
type Places = (Vec<String>, Vec<Option<Shape>>, Vec<Option<Shape>>);

fn places(callee: &Callee, info: &Checked) -> Places {
    match info.type_info(callee) {
        Some(made) => {
            let takes = made.fields.iter().map(|f| f.kind.as_deref().and_then(Shape::of_field)).collect();
            (made.fields.iter().map(|f| f.name.clone()).collect(), takes, Vec::new())
        }
        None => {
            let function = info.function(callee);
            (function.params.clone(), function.takes.clone(), function.likely.clone())
        }
    }
}

fn wrong_place(
    names: &Names,
    top: &HashMap<String, Held>,
    inside: Option<Key>,
    given: &Given,
    call: &Expr,
    callee: &Callee,
    args: &[Expr],
) -> Option<RoveError> {
    let (all, takes, likely) = places(callee, names.info);
    let slots = names.info.slots(callee, args);
    if slots.iter().any(|slot| *slot >= all.len()) {
        return None;
    }
    let params: Vec<&String> = slots.iter().map(|slot| &all[*slot]).collect();
    let by_name = args.iter().any(|a| matches!(a.kind, ExprKind::Named { .. }));
    let args: Vec<&Expr> = args.iter().map(without_name).collect();
    let this = Some(key(call.span));
    let is: Vec<_> = args.iter().map(|a| names.shape(a, top, this)).collect();
    let wanted: Vec<_> = slots.iter().map(|slot| takes.get(*slot).copied().flatten()).collect();
    let name = called(call);
    let order =
        if by_name { format!("it takes: {}", all.join(", ")) } else { format!("the order is: {name}({})", all.join(", ")) };
    let differ = |a: Option<Shape>, b: Option<Shape>| a.is_some() && b.is_some() && a != b;
    let same = |a: Option<Shape>, b: Option<Shape>| a.is_some() && a == b;
    let word = |i: usize| match &args[i].kind {
        ExprKind::Name(name) => Some(name),
        _ => None,
    };
    // It can only stop.
    if let Some(i) = (0..args.len()).find(|i| differ(is[*i], wanted[*i])) {
        let told = RoveError::new(
            format!(
                "{name} needs {} for {}, but {} is {}.",
                wanted[i]?.described(),
                params[i],
                word(i).map_or("this", |n| n),
                is[i]?.described()
            ),
            args[i].span,
        )
        .with_fix(order);
        let other = (0..args.len()).find(|j| {
            *j != i
                && !differ(is[i], wanted[*j])
                && !differ(is[*j], wanted[i])
                && (same(is[i], wanted[*j]) || same(is[*j], wanted[i]))
        });
        return Some(match other {
            Some(j) => told.with_pointer(format!("swapped with {}?", params[j])),
            None => told,
        });
    }
    // Turning them round is often what a function calls itself for.
    if matches!(callee, Callee::User(k) if inside == Some(*k)) {
        return None;
    }
    // Two that would each fit where the other one is.
    let fits: Vec<_> = (0..args.len())
        .map(|i| wanted[i].or(likely.get(slots[i]).copied().flatten()).or_else(|| given.agreed(callee, slots[i], this)))
        .collect();
    let maybe: Vec<_> = args.iter().zip(&is).map(|(a, is)| is.or_else(|| names.likely(a, top, this))).collect();
    for i in 0..args.len() {
        for j in (0..args.len()).filter(|j| *j != i) {
            let by_shape = differ(maybe[i], fits[i])
                && same(maybe[i], fits[j])
                && (same(maybe[j], fits[i]) || is[i].is_some() && maybe[j].is_none());
            let has_its_name = word(i) == Some(params[j]) && word(j) != Some(params[j]);
            let by_name = has_its_name
                && same(maybe[i], fits[j])
                && !same(maybe[i], fits[i])
                && !same(maybe[j], fits[j]);
            let by_both_names = i < j && has_its_name && word(j) == Some(params[i]) && params[i].len() > 1 && params[j].len() > 1;
            if by_shape || by_name || by_both_names {
                return Some(
                    note(format!("{name} gets \"{}\" where \"{}\" goes.", params[j], params[i]), args[i].span, order)
                        .with_pointer(format!("swapped with {}?", params[j])),
                );
            }
        }
    }
    None
}
