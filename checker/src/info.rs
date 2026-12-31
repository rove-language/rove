//! What the checker learned, for the stages after it.
//!
//! Positions are used as keys: a call is known by where its function name
//! starts, and a function by where its name is written. The reader gives
//! every node a position, so this needs no changes to the tree.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::shapes::Shape;
use rove_library::{Builtin, BuiltinModule, SettingKind, SettingSpec};
use rove_reader::ast::{BinaryOp, DeclaredKind, Expr, ExprKind, FieldDecl, Function, Param, SettingDecl};
use rove_reader::{RoveError, Span};

/// The value in `name: value`, or the whole of a value without a name.
pub fn without_name(arg: &Expr) -> &Expr {
    match &arg.kind {
        ExprKind::Named { value, .. } => value,
        _ => arg,
    }
}

/// A position in the file, `(line, column)`.
pub type Key = (usize, usize);

pub fn key(span: Span) -> Key {
    (span.line, span.col)
}

/// Which function a call or a `using` line refers to.
#[derive(Debug, Clone, PartialEq)]
pub enum Callee {
    Builtin(&'static Builtin),
    /// A function written in Rove, known by the position of its name.
    User(Key),
    /// A function at the top of a library written in Rove: which library
    /// (its place in the list of files being compiled) and its name.
    Module {
        unit: usize,
        name: String,
    },
    /// Making a value of a `type` in this file, known by its name's position.
    Type(Key),
    /// Making a value of a `type` from a library, like `geo.Point(x: 1)`.
    ModuleType {
        unit: usize,
        name: String,
    },
    /// `Message.from(value)`: what `dict Message:` or `type Message:` says,
    /// which `kind` names, made from a value from outside. `list`: a whole
    /// list of them, `Message.list_from(value)`.
    From { kind: Box<Callee>, list: bool },
    /// A C function from a `c fn` line, known by the position of its name.
    C(Key),
}

/// A `c fn` line: the C function's name, and the C type of each value it
/// takes and of what it gives back (None when it gives nothing back).
#[derive(Debug, Clone, PartialEq)]
pub struct CFnInfo {
    /// Its name in C.
    pub name: String,
    /// The name Rove code calls it by: the same, unless `as` gave another.
    pub rove_name: String,
    pub params: Vec<(String, String)>,
    pub returns: Option<String>,
    /// A `cpp fn`: a C++ function, reached through a bridge Rove writes.
    pub cpp: bool,
    /// The name (in Rove) of the `c fn` that frees the pointer this gives back.
    pub free: Option<String>,
}

impl CFnInfo {
    pub fn new(f: &rove_reader::ast::CFunction) -> CFnInfo {
        let mut params: Vec<(String, String)> =
            f.params.iter().map(|(n, t)| (n.text.clone(), t.text.clone())).collect();
        let mut returns = f.returns.as_ref().map(|r| r.text.clone());
        match f.cpp_method() {
            // Making an object gives back a pointer to it.
            Some((_, "new")) => returns = Some("pointer".into()),
            // A method is called on an object, which comes first.
            Some((class, _)) => {
                let class = class.rsplit("::").next().unwrap_or(class).to_lowercase();
                params.insert(0, (class, "pointer".into()));
            }
            None => {}
        }
        CFnInfo {
            name: f.name.text.clone(),
            rove_name: f.rove_name().text,
            params,
            returns,
            cpp: f.cpp,
            free: f.free.as_ref().map(|n| n.text.clone()),
        }
    }
}

/// A `use c` line: a header to include and libraries to link.
#[derive(Debug, Clone, PartialEq)]
pub struct CUse {
    pub header: Option<String>,
    pub links: Vec<String>,
    /// `use cpp`: the header is C++.
    pub cpp: bool,
    /// `<web: "draw.js">`: the JavaScript with this file's `c fn`s, for a
    /// program that runs in a browser.
    pub web: Option<String>,
}

/// A `type`: its name and fields, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeInfo {
    pub name: String,
    /// Made with `dict`: it says which keys a dictionary has.
    pub dict: bool,
    pub fields: Vec<FieldInfo>,
    /// `+ = plus`: each operator it has, and the function that does it.
    pub operators: Vec<(BinaryOp, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldInfo {
    pub name: String,
    /// `number`, `text`, `bool`, `list`, `function`, `any`, or a type's name.
    pub kind: Option<String>,
    pub has_default: bool,
    /// It says so, or its default is `nothing`: it can be that too.
    pub or_nothing: bool,
    /// The library its kind comes from, when that's a type from another file.
    pub unit: Option<usize>,
}

impl FieldInfo {
    pub(crate) fn of_field(field: &FieldDecl) -> FieldInfo {
        FieldInfo {
            name: field.name.text.clone(),
            kind: field.kind.as_ref().map(|k| k.text.clone()),
            has_default: field.default.is_some(),
            or_nothing: field.or_nothing(),
            unit: None,
        }
    }

    pub(crate) fn of_param(param: &Param) -> FieldInfo {
        FieldInfo {
            name: param.name.text.clone(),
            kind: param.kind.as_ref().map(|k| k.text.clone()),
            has_default: param.default.is_some(),
            or_nothing: param.or_nothing(),
            unit: None,
        }
    }

    /// Does it say it takes only one kind of value?
    pub fn checks(&self) -> bool {
        self.kind.as_ref().is_some_and(|k| k != "any")
    }

    /// As the files that use `module` see it: its type `Point` is `geo.Point`.
    fn seen_from_outside(&mut self, module: &str, unit: usize, types: &[&str]) {
        let Some(kind) = &self.kind else { return };
        let of = rove_reader::ast::list_of(kind);
        let name = of.unwrap_or(kind);
        if types.contains(&name) {
            self.kind = Some(format!("{}{module}.{name}", if of.is_some() { "list of " } else { "" }));
            self.unit = Some(unit);
        }
    }
}

impl TypeInfo {
    pub fn new(decl: &rove_reader::ast::TypeDecl) -> TypeInfo {
        TypeInfo {
            name: decl.name.text.clone(),
            dict: decl.dict,
            fields: decl.fields.iter().map(FieldInfo::of_field).collect(),
            operators: decl.operators.iter().map(|o| (o.op, o.function.text.clone())).collect(),
        }
    }

    pub fn has_operator(&self, op: BinaryOp) -> bool {
        self.operators.iter().any(|(o, _)| *o == op)
    }

    pub fn field(&self, name: &str) -> Option<&FieldInfo> {
        self.fields.iter().find(|f| f.name == name)
    }
}

/// A setting as the later stages need it, whoever declared it.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingInfo {
    pub name: String,
    pub kind: Kind,
    /// The default, as Rove code (a choice word, a number, or quoted text).
    pub default: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Choice(Vec<String>),
    /// A whole number, 0 or more, like a built-in's `<digits: 2>`.
    Count,
    /// Any number, like a function's `<seconds: number = 1.5>`.
    Number,
    Text,
    Function,
}

impl SettingInfo {
    pub fn from_builtin(spec: &SettingSpec) -> SettingInfo {
        let kind = match spec.kind {
            SettingKind::Choice(choices) => Kind::Choice(choices.iter().map(|c| c.to_string()).collect()),
            SettingKind::Number => Kind::Count,
            SettingKind::Text => Kind::Text,
            SettingKind::Function => Kind::Function,
        };
        SettingInfo { name: spec.name.to_string(), kind, default: spec.default.map(str::to_string) }
    }

    pub fn from_declared(declared: &SettingDecl) -> SettingInfo {
        let (kind, default) = match &declared.kind {
            DeclaredKind::Choice { choices, default } => {
                (Kind::Choice(choices.iter().map(|c| c.text.clone()).collect()), Some(default.text.clone()))
            }
            DeclaredKind::Number { default } => (Kind::Number, Some(number_text(default))),
            // Quoted, like a built-in's text default.
            DeclaredKind::Text { default } => (Kind::Text, Some(format!("\"{default}\""))),
        };
        SettingInfo { name: declared.name.text.clone(), kind, default }
    }

    pub fn choices(&self) -> &[String] {
        match &self.kind {
            Kind::Choice(choices) => choices,
            _ => &[],
        }
    }
}

/// A number default written out plainly, like 8000 or -1.5.
fn number_text(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Whole(n) => n.to_string(),
        ExprKind::Decimal(n) => format!("{n:?}"),
        ExprKind::Unary { operand, .. } => format!("-{}", number_text(operand)),
        _ => unreachable!("the parser only takes a number written out"),
    }
}

/// A function written in Rove.
#[derive(Debug, Clone, PartialEq)]
pub struct FnInfo {
    pub name: String,
    pub params: Vec<String>,
    /// The same, with the kind of value each says it takes.
    pub kinds: Vec<FieldInfo>,
    pub required: usize,
    pub settings: Vec<SettingInfo>,
    /// It can give back an `err(...)`: see results.rs.
    pub can_fail: bool,
    /// It can give back `nothing` in place of something: see missing.rs.
    pub can_be_nothing: bool,
    /// What each value it takes has to be, and what it gives back, where
    /// its lines leave no doubt: see shapes.rs.
    pub takes: Vec<Option<Shape>>,
    /// What each value most likely is, where only a hint says so.
    pub likely: Vec<Option<Shape>>,
    pub gives: Option<Shape>,
    /// Which of the values it's given it changes, and whether it always
    /// does (true) or only sometimes: see changes.rs.
    pub changes: HashMap<usize, bool>,
    /// It has a `needs` line, so a call to it says where it was made.
    pub needs: bool,
}

impl FnInfo {
    /// Which library each kind like `geo.Point` comes from.
    pub(crate) fn find_units(&mut self, function: &Function, units: &HashMap<Key, usize>) {
        for (kind, param) in self.kinds.iter_mut().zip(&function.params) {
            kind.unit = param.kind.as_ref().and_then(|k| units.get(&key(k.span)).copied());
        }
    }

    pub fn new(function: &Function) -> FnInfo {
        FnInfo {
            name: function.name.text.clone(),
            params: function.params.iter().map(|p| p.name.text.clone()).collect(),
            kinds: function.params.iter().map(FieldInfo::of_param).collect(),
            required: function.params.iter().filter(|p| p.default.is_none()).count(),
            settings: function.settings.iter().map(SettingInfo::from_declared).collect(),
            can_fail: false,
            can_be_nothing: false,
            takes: Vec::new(),
            likely: Vec::new(),
            gives: None,
            changes: HashMap::new(),
            needs: function.needs_line(),
        }
    }
}

/// Something made at the top of a file, used by other code: see
/// [`Checked::reaches`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reach {
    /// The function or value at the top of this file whose code uses it,
    /// `IN_A_TEST`, or None for the other lines at the top.
    pub from: Option<String>,
    /// The library it's in, or None for this file.
    pub unit: Option<usize>,
    pub name: String,
}

/// Where code in a `test` at the top of a file is: no name can look like it.
pub(crate) const IN_A_TEST: &str = "a test";

/// Everything the checker found out, handed to the later stages.
#[derive(Debug, Default, Clone)]
pub struct Checked {
    /// Every call whose function is a plain name that the checker could
    /// pin down, keyed by the position of that name.
    pub calls: HashMap<Key, Callee>,
    /// What the `pretend` lines in its tests stand in for. The place of each
    /// in this list is its number in the runtime.
    pub stand_ins: Vec<Callee>,
    /// Which of them each `pretend` line is about, by where the line starts.
    pub pretended: HashMap<Key, Callee>,
    /// What each `using` line refers to, keyed by the position of `using`.
    /// `None` means `using text`, the settings for values inside `{ }`.
    pub usings: HashMap<Key, Option<Callee>>,
    /// Every function written in Rove, keyed by the position of its name.
    pub functions: HashMap<Key, FnInfo>,
    /// Functions from libraries written in Rove that this file calls.
    pub imported: HashMap<(usize, String), FnInfo>,
    /// Every `type` in this file, keyed by the position of its name.
    pub types: HashMap<Key, TypeInfo>,
    /// Types from libraries that this file uses.
    pub imported_types: HashMap<(usize, String), TypeInfo>,
    /// The type each `Player(...)` case in a match is about, by the
    /// position of the case.
    pub patterns: HashMap<Key, Callee>,
    /// Which library each kind like `geo.Point` comes from, by the position
    /// of the kind.
    pub kind_units: HashMap<Key, usize>,
    /// Every `c fn` line in this file, keyed by the position of its name.
    pub c_functions: HashMap<Key, CFnInfo>,
    /// The `use c` lines, in order.
    pub c_uses: Vec<CUse>,
    /// A type in this file, or in a library it uses, has its own operators.
    pub operators: bool,
    /// Every field of every type in this file and in the libraries it uses,
    /// and the ones they use: a value can come from any of them.
    pub fields: HashSet<String>,
    /// The names of values in dictionaries in this file and in the ones it
    /// uses: true for one made or used more than once, and false for a
    /// word in some SQL, which can be a column.
    pub keys: HashMap<String, bool>,
    /// What each `dict` holds in the libraries this file uses, and in the
    /// ones they use, by file and name.
    pub dicts: HashMap<(usize, String), TypeInfo>,
    /// Things worth a look that don't stop the program from running, like
    /// a value a function is given but never uses.
    pub notes: Vec<RoveError>,
    /// Which code uses what: every name made at the top of this file or of
    /// a library, by the code that uses it. A page's build follows these to
    /// leave out what only a server needs.
    pub reaches: BTreeSet<Reach>,
}

impl Checked {
    pub fn settings_of(&self, callee: &Callee) -> Vec<SettingInfo> {
        match callee {
            Callee::Builtin(b) => b.settings.iter().map(SettingInfo::from_builtin).collect(),
            Callee::Type(_) | Callee::ModuleType { .. } | Callee::From { .. } | Callee::C(_) => Vec::new(),
            _ => self.function(callee).settings.clone(),
        }
    }

    pub fn name_of(&self, callee: &Callee) -> String {
        match callee {
            Callee::Builtin(b) => b.name.to_string(),
            Callee::Type(_) | Callee::ModuleType { .. } => self.type_info(callee).unwrap().name.clone(),
            Callee::From { kind, list } => format!("{}.{}", self.name_of(kind), if *list { "list_from" } else { "from" }),
            Callee::C(k) => self.c_functions[k].rove_name.clone(),
            _ => self.function(callee).name.clone(),
        }
    }

    /// A function written in Rove, here or in a library.
    pub fn function(&self, callee: &Callee) -> &FnInfo {
        match callee {
            Callee::User(k) => &self.functions[k],
            Callee::Module { unit, name } => &self.imported[&(*unit, name.clone())],
            Callee::Builtin(b) => panic!("{} is a built-in, not written in Rove", b.name),
            Callee::Type(_) | Callee::ModuleType { .. } | Callee::From { .. } => panic!("a type is not a function"),
            Callee::C(_) => panic!("a C function is not written in Rove"),
        }
    }

    /// Which of the values it's given this function changes: see
    /// [`FnInfo::changes`].
    pub fn changes(&self, callee: &Callee) -> &HashMap<usize, bool> {
        &self.function(callee).changes
    }

    /// Which of the values a function or type takes each of these is, once
    /// the call is known to be right: `f(1, z: 2)`.
    pub fn slots(&self, callee: &Callee, args: &[Expr]) -> Vec<usize> {
        let place = |name: &str| match self.type_info(callee) {
            Some(made) => made.fields.iter().position(|f| f.name == name),
            None => self.function(callee).params.iter().position(|p| p == name),
        };
        args.iter()
            .enumerate()
            .map(|(i, arg)| match &arg.kind {
                ExprKind::Named { name, .. } => place(&name.text).unwrap_or(usize::MAX),
                _ => i,
            })
            .collect()
    }

    /// The type a call makes, if it makes one.
    pub fn type_info(&self, callee: &Callee) -> Option<&TypeInfo> {
        match callee {
            Callee::Type(k) => self.types.get(k),
            Callee::ModuleType { unit, name } => self.imported_types.get(&(*unit, name.clone())),
            _ => None,
        }
    }
}

/// A library a file can `use`.
#[derive(Debug, Clone)]
pub enum Import {
    /// One that comes with Rove, like `math`.
    Builtin(&'static BuiltinModule),
    /// One written in Rove.
    Rove(ModuleInterface),
}

/// What a library written in Rove offers: everything at the top of its
/// file. Function names are shown as `robot_sim.follow`.
#[derive(Debug, Clone, Default)]
pub struct ModuleInterface {
    /// Its place in the list of files being compiled.
    pub unit: usize,
    pub functions: HashMap<String, FnInfo>,
    pub values: Vec<String>,
    pub types: HashMap<String, TypeInfo>,
    /// See [`Checked::operators`].
    pub operators: bool,
    /// See [`Checked::fields`].
    pub fields: HashSet<String>,
    /// See [`Checked::keys`].
    pub keys: HashMap<String, bool>,
    /// See [`Checked::dicts`].
    pub dicts: HashMap<(usize, String), TypeInfo>,
}

/// The libraries a file can use, by name.
pub type Imports = HashMap<String, Import>;

/// What a checked library offers to the files that use it.
pub fn interface(
    program: &rove_reader::Program,
    checked: &Checked,
    unit: usize,
    module: &str,
) -> ModuleInterface {
    use rove_reader::ast::StmtKind;
    let mut out = ModuleInterface {
        unit,
        operators: checked.operators,
        fields: checked.fields.clone(),
        keys: checked.keys.clone(),
        dicts: checked.dicts.clone(),
        ..ModuleInterface::default()
    };
    let types: Vec<&str> = program
        .statements
        .iter()
        .filter_map(|s| match &s.kind {
            StmtKind::Type(decl) => Some(decl.name.text.as_str()),
            _ => None,
        })
        .collect();
    for stmt in &program.statements {
        match &stmt.kind {
            // Not the checks Rove adds, like "mean's promises", or a test.
            StmtKind::Function(function) if !function.is_rule() && !function.name.text.contains('\'') => {
                let mut info = FnInfo::new(function);
                info.name = format!("{module}.{}", function.name.text);
                info.find_units(function, &checked.kind_units);
                info.kinds.iter_mut().for_each(|k| k.seen_from_outside(module, unit, &types));
                if let Some(found) = checked.functions.get(&key(function.name.span)) {
                    info.can_fail = found.can_fail;
                    info.can_be_nothing = found.can_be_nothing;
                    info.takes = found.takes.clone();
                    info.likely = found.likely.clone();
                    info.gives = found.gives;
                    info.changes = found.changes.clone();
                }
                out.functions.insert(function.name.text.clone(), info);
            }
            StmtKind::Let { name, .. } => out.values.push(name.text.clone()),
            StmtKind::Type(decl) => {
                let mut info = TypeInfo::new(decl);
                info.name = format!("{module}.{}", decl.name.text);
                for (field, written) in info.fields.iter_mut().zip(&decl.fields) {
                    field.unit = written.kind.as_ref().and_then(|k| checked.kind_units.get(&key(k.span)).copied());
                    field.seen_from_outside(module, unit, &types);
                }
                if info.dict {
                    out.dicts.insert((unit, decl.name.text.clone()), info.clone());
                }
                out.types.insert(decl.name.text.clone(), info);
            }
            _ => {}
        }
    }
    out
}
