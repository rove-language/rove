//! `pretend files.read(path):` in a test: calls that may run a stand-in.
//!
//! The checker lists what the program's tests stand in for, and the place of
//! each in that list is its number in the runtime. Only those functions get
//! the extra question "is something standing in for me?", so a program whose
//! tests pretend nothing is written as if `pretend` didn't exist.
//!
//! A function written in Rove asks when it starts, so it doesn't matter who
//! calls it or how. One that comes with Rove is C, so its calls ask.

use rove_checker::Callee;
use rove_library::{Builtin, Returns};

use crate::captures::FnId;

/// The number of the function at `id`, called `name`, in the file `unit`.
pub(crate) fn of_function(list: &[Callee], id: FnId, unit: Option<usize>, name: &str) -> Option<usize> {
    list.iter().position(|callee| match (callee, unit) {
        (Callee::User(at), None) => *at == id,
        (Callee::Module { unit: of, name: called }, Some(unit)) => *of == unit && called == name,
        _ => false,
    })
}

pub(crate) fn of_builtin(list: &[Callee], b: &'static Builtin) -> Option<usize> {
    list.iter().position(|callee| matches!(callee, Callee::Builtin(of) if std::ptr::eq(*of, b)))
}

/// The kind of value it always gives back, as `rv_stand_in` takes it: what
/// the checker told the rest of the program to count on.
pub(crate) fn gives(b: &Builtin) -> char {
    match b.returns {
        Returns::Number => 'n',
        Returns::Text => 't',
        Returns::Bool => 'b',
        Returns::List | Returns::SameList => 'l',
        Returns::Dict => 'd',
        _ => '-',
    }
}
