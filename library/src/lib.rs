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
//!
//! Built-in libraries like `math` and `files` are written in C, in the
//! runtime. The rest of the standard library is written in Rove itself, in
//! `std/`, on top of them: [`STANDARD_LIBRARY`].

pub mod catalog;

pub use catalog::{
    builtin, builtin_module, Builtin, BuiltinModule, Method, Returns, SettingKind, SettingSpec, BUILTINS,
    FORMAT_SETTINGS, MODULES,
};

/// The C side of the library, pasted in front of every translated program.
pub const RUNTIME_C: &str = include_str!("../runtime/rove.c");

/// The JavaScript side: the same runtime for programs built as JavaScript
/// (`rove run --js`, and web pages).
pub const RUNTIME_JS: &str = include_str!("../runtime/rove.js");

/// The standard library written in Rove: `(name, source)`. Each is a
/// library like any other, built into the `rove` command so there's
/// nothing to install. Read them to see how they work.
pub const STANDARD_LIBRARY: &[(&str, &str)] = &[
    ("process", include_str!("../std/process.rv")),
    ("cli", include_str!("../std/cli.rv")),
    ("compare", include_str!("../std/compare.rv")),
    ("http", include_str!("../std/http.rv")),
];

/// The source of a standard library written in Rove, by its name.
pub fn standard_library(name: &str) -> Option<&'static str> {
    STANDARD_LIBRARY.iter().find(|(n, _)| *n == name).map(|(_, text)| *text)
}
