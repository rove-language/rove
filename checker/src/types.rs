//! The kinds of value the checker can tell apart.
//!
//! Types in Rove are optional, so the checker only knows a type when it is
//! certain: a number literal, text, a `let` made from one, and so on.
//! Everything else is [`Ty::Unknown`] and is checked while the program runs.
//! The checker only complains when it is sure, so it never rejects a
//! program that would have worked.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    Unknown,
    Number,
    Text,
    Bool,
    Nothing,
    List,
    Dict,
    Function,
    /// A value made from a `type` in this file: where the type's name is
    /// written, and the name.
    Record(crate::Key, &'static str),
}

impl Ty {
    pub fn is_known(self) -> bool {
        self != Ty::Unknown
    }

    /// The type of a value that could be either `self` or `other`.
    pub fn join(self, other: Ty) -> Ty {
        if self == other {
            self
        } else {
            Ty::Unknown
        }
    }
}

/// How Rove talks about a type in messages: "I can't add text and a number."
impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Ty::Record(_, name) = self {
            return write!(f, "{}", described(name));
        }
        f.write_str(match self {
            Ty::Unknown => "a value",
            Ty::Number => "a number",
            Ty::Text => "text",
            Ty::Bool => "a true/false value",
            Ty::Nothing => "nothing",
            Ty::List => "a list",
            Ty::Dict => "a dictionary",
            Ty::Function => "a function",
            Ty::Record(..) => unreachable!(),
        })
    }
}

/// "a Player", or "an Apple".
pub fn described(name: &str) -> String {
    let vowel = name
        .trim_start_matches(|c: char| !c.is_alphabetic())
        .starts_with(['A', 'E', 'I', 'O', 'U', 'a', 'e', 'i', 'o', 'u']);
    let name = name.rsplit('.').next().unwrap_or(name);
    format!("{} {name}", if vowel { "an" } else { "a" })
}
