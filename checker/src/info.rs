//! What the checker learned, for the stages after it.
//!
//! Positions are used as keys: a call is known by where its function name
//! starts, and a function by where its name is written. The reader gives
//! every node a position, so this needs no changes to the tree.

use std::collections::HashMap;

use rove_library::{Builtin, BuiltinModule, SettingKind, SettingSpec};
use rove_reader::ast::{Function, SettingChoices};
use rove_reader::Span;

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
    Number,
    Text,
    Function,
}

impl SettingInfo {
    pub fn from_builtin(spec: &SettingSpec) -> SettingInfo {
        let kind = match spec.kind {
            SettingKind::Choice(choices) => Kind::Choice(choices.iter().map(|c| c.to_string()).collect()),
            SettingKind::Number => Kind::Number,
            SettingKind::Text => Kind::Text,
            SettingKind::Function => Kind::Function,
        };
        SettingInfo { name: spec.name.to_string(), kind, default: spec.default.map(str::to_string) }
    }

    pub fn from_declared(declared: &SettingChoices) -> SettingInfo {
        SettingInfo {
            name: declared.name.text.clone(),
            kind: Kind::Choice(declared.choices.iter().map(|c| c.text.clone()).collect()),
            default: Some(declared.default.text.clone()),
        }
    }

    pub fn choices(&self) -> &[String] {
        match &self.kind {
            Kind::Choice(choices) => choices,
            _ => &[],
        }
    }
}

/// A function written in Rove.
#[derive(Debug, Clone, PartialEq)]
pub struct FnInfo {
    pub name: String,
    pub params: Vec<String>,
    pub required: usize,
    pub settings: Vec<SettingInfo>,
}

impl FnInfo {
    pub fn new(function: &Function) -> FnInfo {
        FnInfo {
            name: function.name.text.clone(),
            params: function.params.iter().map(|p| p.name.text.clone()).collect(),
            required: function.params.iter().filter(|p| p.default.is_none()).count(),
            settings: function.settings.iter().map(SettingInfo::from_declared).collect(),
        }
    }
}

/// Everything the checker found out, handed to the later stages.
#[derive(Debug, Default, Clone)]
pub struct Checked {
    /// Every call whose function is a plain name that the checker could
    /// pin down, keyed by the position of that name.
    pub calls: HashMap<Key, Callee>,
    /// What each `using` line refers to, keyed by the position of `using`.
    /// `None` means `using text`, the settings for values inside `{ }`.
    pub usings: HashMap<Key, Option<Callee>>,
    /// Every function written in Rove, keyed by the position of its name.
    pub functions: HashMap<Key, FnInfo>,
    /// Functions from libraries written in Rove that this file calls.
    pub imported: HashMap<(usize, String), FnInfo>,
}

impl Checked {
    pub fn settings_of(&self, callee: &Callee) -> Vec<SettingInfo> {
        match callee {
            Callee::Builtin(b) => b.settings.iter().map(SettingInfo::from_builtin).collect(),
            _ => self.function(callee).settings.clone(),
        }
    }

    pub fn name_of(&self, callee: &Callee) -> String {
        match callee {
            Callee::Builtin(b) => b.name.to_string(),
            _ => self.function(callee).name.clone(),
        }
    }

    /// A function written in Rove, here or in a library.
    pub fn function(&self, callee: &Callee) -> &FnInfo {
        match callee {
            Callee::User(k) => &self.functions[k],
            Callee::Module { unit, name } => &self.imported[&(*unit, name.clone())],
            Callee::Builtin(b) => panic!("{} is a built-in, not written in Rove", b.name),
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
/// file. Function names are shown as `robot.follow`.
#[derive(Debug, Clone, Default)]
pub struct ModuleInterface {
    /// Its place in the list of files being compiled.
    pub unit: usize,
    pub functions: HashMap<String, FnInfo>,
    pub values: Vec<String>,
}

/// The libraries a file can use, by name.
pub type Imports = HashMap<String, Import>;

/// What a checked library offers to the files that use it.
pub fn interface(program: &rove_reader::Program, unit: usize, module: &str) -> ModuleInterface {
    use rove_reader::ast::StmtKind;
    let mut out = ModuleInterface { unit, ..ModuleInterface::default() };
    for stmt in &program.statements {
        match &stmt.kind {
            StmtKind::Function(function) => {
                let mut info = FnInfo::new(function);
                info.name = format!("{module}.{}", function.name.text);
                out.functions.insert(function.name.text.clone(), info);
            }
            StmtKind::Let { name, .. } => out.values.push(name.text.clone()),
            _ => {}
        }
    }
    out
}
