//! What the checker learned, for the stages after it.
//!
//! Positions are used as keys: a call is known by where its function name
//! starts, and a function by where its name is written. The reader gives
//! every node a position, so this needs no changes to the tree.

use std::collections::HashMap;

use rove_library::{Builtin, SettingKind, SettingSpec};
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
}

impl Checked {
    pub fn settings_of(&self, callee: &Callee) -> Vec<SettingInfo> {
        match callee {
            Callee::Builtin(b) => b.settings.iter().map(SettingInfo::from_builtin).collect(),
            Callee::User(k) => self.functions[k].settings.clone(),
        }
    }

    pub fn name_of(&self, callee: &Callee) -> String {
        match callee {
            Callee::Builtin(b) => b.name.to_string(),
            Callee::User(k) => self.functions[k].name.clone(),
        }
    }
}
