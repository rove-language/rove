//! Write the catalog of built-ins as Rove code, for the compiler written
//! in Rove (selfhost/catalog.rv):
//!
//!     cargo run -q -p rove-library --example catalog_rv > selfhost/catalog.rv
//!
//! library/src/catalog.rs stays the one place a built-in is described;
//! this copies it, so the two compilers always know the same built-ins.

use rove_library::catalog::{CHANGING_METHODS, DICT_METHODS, LIST_METHODS, TEXT_METHODS, TO_THE_END};
use rove_library::{Builtin, Method, Returns, SettingKind, SettingSpec, BUILTINS, FORMAT_SETTINGS, MODULES};

/// Text in quotes, as Rove writes it.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '"' | '\\' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn optional(text: Option<&str>) -> String {
    text.map_or("nothing".to_string(), quoted)
}

fn list(items: &[String]) -> String {
    format!("[{}]", items.join(", "))
}

fn returns(r: Returns) -> &'static str {
    match r {
        Returns::Nothing => "\"nothing\"",
        Returns::Number => "\"number\"",
        Returns::Text => "\"text\"",
        Returns::Bool => "\"bool\"",
        Returns::List => "\"list\"",
        Returns::SameList => "\"same_list\"",
        Returns::SameKind => "\"same_kind\"",
        Returns::Dict => "\"dict\"",
        Returns::ItemOfFirst => "\"item_of_first\"",
        Returns::Unknown => "\"unknown\"",
    }
}

fn setting(s: &SettingSpec) -> String {
    let (kind, choices) = match s.kind {
        SettingKind::Choice(choices) => ("choice", choices.iter().map(|c| quoted(c)).collect()),
        SettingKind::Number => ("number", Vec::new()),
        SettingKind::Text => ("text", Vec::new()),
        SettingKind::Function => ("function", Vec::new()),
    };
    format!(
        "SettingSpec({}, \"{kind}\", {}, {}, {}, {})",
        quoted(s.name),
        list(&choices),
        optional(s.default),
        optional(s.default_text),
        quoted(s.about)
    )
}

fn builtin(b: &Builtin, module: Option<&str>, indent: &str) -> String {
    let params: Vec<String> = b.params.iter().map(|p| quoted(p)).collect();
    let settings: Vec<String> = b.settings.iter().map(setting).collect();
    format!(
        "{indent}Builtin({}, {}, {}, {}, {}, {}, {})",
        quoted(b.name),
        list(&params),
        quoted(b.about),
        list(&settings),
        returns(b.returns),
        optional(b.tip),
        optional(module)
    )
}

fn methods(name: &str, methods: &[Method]) -> String {
    let items: Vec<String> = methods
        .iter()
        .map(|m| format!("    Method({}, {}, {})", quoted(m.name), m.args, returns(m.returns)))
        .collect();
    format!("let {name} = [\n{}\n]\n", items.join(",\n"))
}

fn main() {
    print!(
        "{}",
        r#"# The built-ins: what each takes and gives back, and its settings.
#
# Made from library/src/catalog.rs by library/examples/catalog_rv.rs, so
# both compilers know the same built-ins. Don't change it by hand: change
# catalog.rs, then run
#
#     cargo run -q -p rove-library --example catalog_rv > selfhost/catalog.rv

# One setting a built-in offers. `kind` is "choice", "number", "text" or
# "function"; `choices` lists the words of a choice. `default` is Rove
# code (a choice word, a number or quoted text), or nothing.
type SettingSpec:
    name: text
    kind: text
    choices: list
    default
    default_text
    about: text

# A built-in function. In `params`, a ? at the end marks one that can be
# left out, and a * at the start means any number of values. `returns`
# is "nothing", "number", "text", "bool", "list", "same_list", "same_kind",
# "dict", "item_of_first" or "unknown". `module` is the built-in library it
# belongs to, like "math", or nothing.
type Builtin:
    name: text
    params: list
    about: text
    settings: list
    returns: text
    tip
    module

# A method on a kind of value, like scores.add(5) or name.upper().
type Method:
    name: text
    args: number
    returns: text

# A library that comes with Rove. Each constant is [name, value, about,
# written], where `written` is the value as Rust's {:?} writes it, which
# is how the C shows it.
type BuiltinModule:
    name: text
    about: text
    functions: list
    constants: list

"#
    );
    let format: Vec<String> = FORMAT_SETTINGS.iter().map(|s| format!("    {}", setting(s))).collect();
    println!("# Settings for a value inside \\{{ \\}} in text, like \\{{avg <digits: 1>\\}}.");
    println!("let FORMAT_SETTINGS = [\n{}\n]\n", format.join(",\n"));
    let builtins: Vec<String> = BUILTINS.iter().map(|b| builtin(b, None, "    ")).collect();
    println!("let BUILTINS = [\n{}\n]\n", builtins.join(",\n"));
    print!("{}", methods("LIST_METHODS", LIST_METHODS));
    println!();
    print!("{}", methods("DICT_METHODS", DICT_METHODS));
    println!();
    print!("{}", methods("TEXT_METHODS", TEXT_METHODS));
    println!();
    let changing: Vec<String> = CHANGING_METHODS.iter().map(|m| quoted(m)).collect();
    let to_the_end: Vec<String> = TO_THE_END.iter().map(|m| quoted(m)).collect();
    println!("# Methods whose last value can be left out: xs.slice(2) goes to the end.");
    println!("let TO_THE_END = {}\n", list(&to_the_end));
    println!("# Methods that change a list or dictionary, so a let one can't use them.");
    println!("let CHANGING_METHODS = {}\n", list(&changing));
    let modules: Vec<String> = MODULES
        .iter()
        .map(|m| {
            let functions: Vec<String> = m.functions.iter().map(|f| builtin(f, Some(m.name), "        ")).collect();
            let constants: Vec<String> =
                m.constants.iter().map(|(n, v, a)| format!("[{}, {v:?}, {}, {}]", quoted(n), quoted(a), quoted(&format!("{v:?}")))).collect();
            format!(
                "    BuiltinModule({}, {}, [\n{}\n    ], {})",
                quoted(m.name),
                quoted(m.about),
                functions.join(",\n"),
                list(&constants)
            )
        })
        .collect();
    println!("let MODULES = [\n{}\n]\n", modules.join(",\n"));
    print!(
        "{}",
        r#"# A built-in function by its name, or nothing.
fn builtin(name):
    for b in BUILTINS:
        if b.name == name:
            return b
    return nothing

# A library that comes with Rove, by its name, or nothing.
fn builtin_module(name):
    for m in MODULES:
        if m.name == name:
            return m
    return nothing

# A built-in library's function, or nothing.
fn module_function(m, name):
    for f in m.functions:
        if f.name == name:
            return f
    return nothing

# A built-in library's constant's value, or nothing.
fn module_constant(m, name):
    for c in m.constants:
        if c[0] == name:
            return c[1]
    return nothing

fn takes_any_number(b) = b.params.length > 0 and b.params[0].starts_with("*")

fn required_args(b):
    var count = 0
    for p in b.params:
        if not p.ends_with("?") and not p.starts_with("*"):
            count += 1
    return count

# The most values a built-in takes, or nothing for any number.
fn max_args(b):
    if takes_any_number(b):
        return nothing
    return b.params.length

fn param_names(b):
    var names = []
    for p in b.params:
        var name = p
        if name.ends_with("?"):
            name = name.slice(0, name.length - 1)
        if name.starts_with("*"):
            name = name.slice(1, name.length)
        names.add(name)
    return join(names) <with: ", ">

fn setting_of(b, name):
    for s in b.settings:
        if s.name == name:
            return s
    return nothing

test "the catalog counts values like catalog.rs":
    expect required_args(builtin("take")) == 2
    expect required_args(builtin("input")) == 0
    expect max_args(builtin("input")) == 1
    expect max_args(builtin("print")) == nothing
"#
    );
}
