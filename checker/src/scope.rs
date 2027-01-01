//! The names a piece of code can see, one map per block.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::info::{Key, Reach};
use crate::types::Ty;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MadeWith {
    Let,
    /// `var`, a parameter, or a loop's variable: all of these can change.
    Var,
    Fn,
    /// The `settings` inside a function that declares some.
    Settings,
    /// A library brought in with `use`.
    Module,
    /// A `type`.
    Type,
    /// A `c fn` line.
    CFn,
}

/// A kind that says more than which kind of value it is: the words a text
/// can be, the dictionaries made with `dict`, and what's in a list.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub kind: String,
    /// The file a `dict` comes from, when it isn't this one and `kind` comes
    /// from there.
    pub unit: Option<usize>,
    /// It can be nothing instead.
    pub maybe: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub made_with: MadeWith,
    pub ty: Ty,
    /// For functions: where the function's name is written.
    pub function: Option<Key>,
    /// For `settings`: the function they belong to.
    pub settings_of: Option<Key>,
    /// For a `let` holding a function with no name, like
    /// `let double = fn(x) = x * 2`: how many values it takes.
    pub arity: Option<(usize, usize)>,
    /// For a `let` that is another name for a function, like
    /// `let part = look.part`: where the name is written. See
    /// `Checker::second_names`.
    pub second_name: Option<Key>,
    /// For a `let` made from a list written out in full: true when it holds
    /// values that can't be put in order together, like `[1, "a"]`.
    pub no_order: Option<Ty>,
    /// For a `type`: where its name is written.
    pub type_key: Option<Key>,
    /// What it says it holds, like `m: Message` or `state: writing | done`.
    pub said: Option<&'static Said>,
    /// It was made with that written next to it, so it always holds that.
    pub keeps: bool,
}

impl Entry {
    pub fn value(made_with: MadeWith, ty: Ty) -> Entry {
        Entry {
            made_with,
            ty,
            function: None,
            settings_of: None,
            arity: None,
            second_name: None,
            no_order: None,
            type_key: None,
            said: None,
            keeps: false,
        }
    }

    pub fn function(k: Key) -> Entry {
        Entry {
            made_with: MadeWith::Fn,
            ty: Ty::Function,
            function: Some(k),
            settings_of: None,
            arity: None,
            second_name: None,
            no_order: None,
            type_key: None,
            said: None,
            keeps: false,
        }
    }

    pub fn c_function(k: Key) -> Entry {
        Entry { made_with: MadeWith::CFn, ..Entry::function(k) }
    }

    pub fn type_of(k: Key) -> Entry {
        Entry { type_key: Some(k), ..Entry::value(MadeWith::Type, Ty::Unknown) }
    }

    pub fn settings(k: Key) -> Entry {
        Entry {
            made_with: MadeWith::Settings,
            ty: Ty::Unknown,
            function: None,
            settings_of: Some(k),
            arity: None,
            second_name: None,
            no_order: None,
            type_key: None,
            said: None,
            keeps: false,
        }
    }
}

#[derive(Debug, Default)]
pub struct Scopes {
    blocks: Vec<HashMap<String, Entry>>,
    /// A number for each open block, so a name can be told from the same
    /// name in another block.
    ids: Vec<usize>,
    opened: usize,
    /// The line each name was made on, by its block.
    lines: HashMap<(usize, String), usize>,
    /// Every name some code has used, with the block it was made in.
    used: RefCell<HashSet<(usize, String)>>,
    /// The name made at the top of the file whose code is being checked, or
    /// None for lines there that make no name.
    pub within: Option<String>,
    /// See [`crate::Checked::reaches`].
    pub reaches: RefCell<BTreeSet<Reach>>,
}

impl Scopes {
    pub fn push(&mut self) {
        self.blocks.push(HashMap::new());
        self.opened += 1;
        self.ids.push(self.opened);
    }

    pub fn pop(&mut self) {
        self.blocks.pop();
        self.ids.pop();
    }

    pub fn define(&mut self, name: &str, entry: Entry) {
        self.blocks.last_mut().expect("a block is open").insert(name.to_string(), entry);
    }

    /// The name just made is from this line.
    pub fn made_on(&mut self, name: &str, line: usize) {
        if let Some(id) = self.ids.last() {
            self.lines.insert((*id, name.to_string()), line);
        }
    }

    /// The line the name that's meant here was made on.
    pub fn line_of(&self, name: &str) -> Option<usize> {
        let (_, id) = self.blocks.iter().zip(&self.ids).rev().find(|(block, _)| block.contains_key(name))?;
        self.lines.get(&(*id, name.to_string())).copied()
    }

    pub fn depth(&self) -> usize {
        self.blocks.len()
    }

    pub fn defined_here(&self, name: &str) -> bool {
        self.blocks.last().is_some_and(|block| block.contains_key(name))
    }

    /// What a name means here, for code that uses it.
    pub fn find(&self, name: &str) -> Option<Entry> {
        let (block, id) = self.blocks.iter().zip(&self.ids).rev().find(|(block, _)| block.contains_key(name))?;
        self.used.borrow_mut().insert((*id, name.to_string()));
        if self.ids.first() == Some(id) {
            self.reach(None, name);
        }
        block.get(name).copied()
    }

    /// Note that the code being checked uses something made at the top of
    /// this file, or of the file `unit`.
    pub fn reach(&self, unit: Option<usize>, name: &str) {
        let reach = Reach { from: self.within.clone(), unit, name: name.to_string() };
        self.reaches.borrow_mut().insert(reach);
    }

    /// The same, when the name means something made at the top of this file.
    pub fn reach_if_top(&self, name: &str) {
        if self.blocks.iter().rposition(|block| block.contains_key(name)) == Some(0) {
            self.reach(None, name);
        }
    }

    /// The same, for a look that doesn't count as using it.
    pub fn peek(&self, name: &str) -> Option<Entry> {
        self.blocks.iter().rev().find_map(|block| block.get(name)).copied()
    }

    /// Is what this name means here made at the top of the file?
    pub fn at_top(&self, name: &str) -> bool {
        self.blocks.iter().rposition(|block| block.contains_key(name)) == Some(0)
    }

    /// The innermost open block's number.
    pub fn block_id(&self) -> usize {
        self.ids.last().copied().unwrap_or(0)
    }

    pub fn is_used(&self, block: usize, name: &str) -> bool {
        self.used.borrow().contains(&(block, name.to_string()))
    }

    /// The names of every function in sight.
    pub fn type_names(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .blocks
            .iter()
            .flat_map(|b| b.iter().filter(|(_, e)| e.type_key.is_some()).map(|(n, _)| n.clone()))
            .collect();
        out.sort();
        out
    }

    pub fn function_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .blocks
            .iter()
            .flat_map(|block| block.iter().filter(|(_, e)| e.function.is_some()).map(|(n, _)| n.clone()))
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// Every name in sight, for "did you mean". Sorted so the suggestion
    /// doesn't depend on hash order.
    pub fn all_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.blocks.iter().flat_map(|block| block.keys().cloned()).collect();
        names.sort();
        names.dedup();
        names
    }
}
