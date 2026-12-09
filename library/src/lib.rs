//! Rove's built-in library.
//!
//! Two halves live here:
//!
//! - [`catalog`]: what every built-in takes, gives back, and which settings
//!   it has, with their choices and defaults. The checker, the settings
//!   resolver, the translator and `rove settings` all read this one list,
//!   so a built-in is described in exactly one place.
//! - [`RUNTIME_C`]: the C code that does the work when a program runs.
//!   The translator pastes it in front of every program it writes.

pub mod catalog;

pub use catalog::{
    builtin, builtin_module, Builtin, BuiltinModule, Method, Returns, SettingKind, SettingSpec, BUILTINS,
    FORMAT_SETTINGS, MODULES,
};

/// The C side of the library, pasted in front of every translated program.
pub const RUNTIME_C: &str = include_str!("../runtime/rove.c");
