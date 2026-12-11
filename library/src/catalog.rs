//! The list of built-ins and their settings.
//!
//! Settings are part of a function's signature: each one has a kind, a
//! default, and (for choices) the words it accepts. Nobody has to write a
//! tag unless they want to change a default.

/// What a setting accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingKind {
    /// One word from a fixed list, like `high_first`.
    Choice(&'static [&'static str]),
    /// A number, like `<digits: 2>`.
    Number,
    /// Text in quotes, like `<with: " and ">`.
    Text,
    /// A function, like `<by: fn(w) = w.length>`.
    Function,
}

/// One setting a built-in offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingSpec {
    pub name: &'static str,
    pub kind: SettingKind,
    /// The default, as Rove code: a choice word, a number, or quoted text.
    /// `None` means "no value", which the built-in treats specially (for
    /// `by` it means "sort by the item itself").
    pub default: Option<&'static str>,
    /// How `rove settings` shows the default when it isn't a plain value.
    pub default_text: Option<&'static str>,
    pub about: &'static str,
}

impl SettingSpec {
    pub fn choices(&self) -> &'static [&'static str] {
        match self.kind {
            SettingKind::Choice(choices) => choices,
            _ => &[],
        }
    }

    /// The default as shown to people.
    pub fn default_shown(&self) -> String {
        if let Some(text) = self.default_text {
            return text.to_string();
        }
        self.default.unwrap_or("nothing").to_string()
    }

    /// The choices as shown to people: `a | b | c`, or the kind of value.
    pub fn options_shown(&self) -> String {
        match self.kind {
            SettingKind::Choice(choices) => choices.join(" | "),
            SettingKind::Number => "a number".into(),
            SettingKind::Text => "some text".into(),
            SettingKind::Function => "a function".into(),
        }
    }
}

/// What a built-in gives back, as far as the checker needs to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Returns {
    Nothing,
    Number,
    Text,
    Bool,
    /// A list. `SameList` means the same kind of list as the first argument.
    List,
    SameList,
    /// The kind of thing inside the first argument (`min`, `max`).
    ItemOfFirst,
    /// Can't tell before running.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Builtin {
    pub name: &'static str,
    /// Parameter names. A trailing `?` marks an optional one, a leading
    /// `*` means "any number of values".
    pub params: &'static [&'static str],
    pub about: &'static str,
    pub settings: &'static [SettingSpec],
    pub returns: Returns,
    pub tip: Option<&'static str>,
}

impl Builtin {
    pub fn setting(&self, name: &str) -> Option<&'static SettingSpec> {
        self.settings.iter().find(|s| s.name == name)
    }

    pub fn takes_any_number(&self) -> bool {
        self.params.first().is_some_and(|p| p.starts_with('*'))
    }

    pub fn required_args(&self) -> usize {
        self.params.iter().filter(|p| !p.ends_with('?') && !p.starts_with('*')).count()
    }

    pub fn max_args(&self) -> Option<usize> {
        (!self.takes_any_number()).then_some(self.params.len())
    }

    pub fn param_names(&self) -> String {
        let names: Vec<&str> =
            self.params.iter().map(|p| p.trim_end_matches('?').trim_start_matches('*')).collect();
        names.join(", ")
    }
}

/// A method on a kind of value, like `scores.add(5)` or `name.upper()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Method {
    pub name: &'static str,
    pub args: usize,
    pub returns: Returns,
}

pub const LIST_METHODS: &[Method] = &[
    Method { name: "add", args: 1, returns: Returns::Nothing },
    Method { name: "contains", args: 1, returns: Returns::Bool },
];

pub const TEXT_METHODS: &[Method] = &[
    Method { name: "upper", args: 0, returns: Returns::Text },
    Method { name: "lower", args: 0, returns: Returns::Text },
    Method { name: "contains", args: 1, returns: Returns::Bool },
];

const fn setting(
    name: &'static str,
    kind: SettingKind,
    default: &'static str,
    about: &'static str,
) -> SettingSpec {
    SettingSpec { name, kind, default: Some(default), default_text: None, about }
}

/// Settings for a value inside `{ }` in text, like `{avg <digits: 1>}`.
pub const FORMAT_SETTINGS: &[SettingSpec] = &[
    SettingSpec {
        name: "digits",
        kind: SettingKind::Number,
        default: None,
        default_text: Some("as many as needed"),
        about: "how many digits to show after the decimal point",
    },
    setting("width", SettingKind::Number, "0", "pad with spaces so it takes at least this many characters"),
    setting(
        "align",
        SettingKind::Choice(&["left", "right"]),
        "left",
        "which side to line up on when padding",
    ),
];

pub static BUILTINS: &[Builtin] = &[
    Builtin {
        name: "print",
        params: &["*values"],
        about: "show values on the screen",
        settings: &[setting(
            "end",
            SettingKind::Choice(&["new_line", "space", "nothing"]),
            "new_line",
            "what to write after the values",
        )],
        returns: Returns::Nothing,
        tip: None,
    },
    Builtin {
        name: "sort",
        params: &["list"],
        about: "put a list in order (it changes the list, and also gives it back)",
        settings: &[
            setting(
                "order",
                SettingKind::Choice(&["low_first", "high_first"]),
                "low_first",
                "smallest first, or biggest first",
            ),
            setting(
                "method",
                SettingKind::Choice(&["auto", "quick", "merge", "insertion", "radix"]),
                "auto",
                "which sorting method to use (radix works on numbers and text)",
            ),
            setting(
                "stable",
                SettingKind::Choice(&["yes", "no"]),
                "yes",
                "keep items that tie in the order they were in (no lets auto pick a faster method)",
            ),
            SettingSpec {
                name: "by",
                kind: SettingKind::Function,
                default: None,
                default_text: Some("the item itself"),
                about: "a function that picks what to sort by",
            },
        ],
        returns: Returns::SameList,
        tip: Some("sort(x) <by: fn(row) = row[1]> sorts a list of lists by their second item."),
    },
    Builtin {
        name: "average",
        params: &["list"],
        about: "the average of a list of numbers",
        settings: &[],
        returns: Returns::Number,
        tip: None,
    },
    Builtin {
        name: "sum",
        params: &["list"],
        about: "add up a list of numbers",
        settings: &[],
        returns: Returns::Number,
        tip: None,
    },
    Builtin {
        name: "min",
        params: &["list"],
        about: "the smallest item in a list",
        settings: &[],
        returns: Returns::ItemOfFirst,
        tip: None,
    },
    Builtin {
        name: "max",
        params: &["list"],
        about: "the biggest item in a list",
        settings: &[],
        returns: Returns::ItemOfFirst,
        tip: None,
    },
    Builtin {
        name: "round",
        params: &["number"],
        about: "round a number",
        settings: &[setting(
            "digits",
            SettingKind::Number,
            "0",
            "how many digits to keep after the decimal point",
        )],
        returns: Returns::Number,
        tip: None,
    },
    Builtin {
        name: "filter",
        params: &["list", "function"],
        about: "keep only the items where the function says true",
        settings: &[],
        returns: Returns::SameList,
        tip: None,
    },
    Builtin {
        name: "map",
        params: &["list", "function"],
        about: "run the function on every item and collect the answers",
        settings: &[],
        returns: Returns::List,
        tip: None,
    },
    Builtin {
        name: "take",
        params: &["list", "count"],
        about: "take some items from a list",
        settings: &[setting(
            "from",
            SettingKind::Choice(&["start", "end"]),
            "start",
            "take from the start or from the end",
        )],
        returns: Returns::SameList,
        tip: None,
    },
    Builtin {
        name: "join",
        params: &["list"],
        about: "join a list into one piece of text",
        settings: &[SettingSpec {
            name: "with",
            kind: SettingKind::Text,
            default: Some("\", \""),
            default_text: None,
            about: "what goes between the items",
        }],
        returns: Returns::Text,
        tip: None,
    },
    Builtin {
        name: "text",
        params: &["value"],
        about: "turn any value into text",
        settings: &[],
        returns: Returns::Text,
        tip: None,
    },
    Builtin {
        name: "number",
        params: &["text"],
        about: "turn text like \"42\" into a number",
        settings: &[],
        returns: Returns::Number,
        tip: None,
    },
    Builtin {
        name: "input",
        params: &["prompt?"],
        about: "ask the person running the program to type something",
        settings: &[],
        returns: Returns::Text,
        tip: None,
    },
];

/// Look up a built-in by name.
pub fn builtin(name: &str) -> Option<&'static Builtin> {
    BUILTINS.iter().find(|b| b.name == name)
}

const fn math(name: &'static str, params: &'static [&'static str], about: &'static str) -> Builtin {
    Builtin { name, params, about, settings: &[], returns: Returns::Number, tip: None }
}

/// The `math` module, built into Rove: `use math`, then `math.sqrt(2)`.
pub static MATH: &[Builtin] = &[
    math("sqrt", &["x"], "the square root"),
    math("abs", &["x"], "the distance from zero: abs(-3) is 3"),
    math("floor", &["x"], "the whole number at or below x"),
    math("ceil", &["x"], "the whole number at or above x"),
    math("sin", &["angle"], "sine of an angle in radians"),
    math("cos", &["angle"], "cosine of an angle in radians"),
    math("tan", &["angle"], "tangent of an angle in radians"),
    math("atan2", &["y", "x"], "the angle (in radians) from the x axis to the point (x, y)"),
    math("hypot", &["x", "y"], "the length of the line from (0, 0) to (x, y)"),
    math("clamp", &["x", "low", "high"], "x, kept between low and high"),
    math("radians", &["degrees"], "turn degrees into radians"),
    math("degrees", &["radians"], "turn radians into degrees"),
];

pub const MATH_CONSTANTS: &[(&str, f64, &str)] = &[
    ("pi", std::f64::consts::PI, "half a turn in radians, 3.14159..."),
    ("tau", std::f64::consts::TAU, "a whole turn in radians, 6.28318..."),
    ("e", std::f64::consts::E, "2.71828..."),
];

/// A module that comes with Rove, rather than from a .rv file.
#[derive(Debug)]
pub struct BuiltinModule {
    pub name: &'static str,
    pub about: &'static str,
    pub functions: &'static [Builtin],
    pub constants: &'static [(&'static str, f64, &'static str)],
}

pub static MODULES: &[BuiltinModule] = &[BuiltinModule {
    name: "math",
    about: "square roots, angles and other number tools",
    functions: MATH,
    constants: MATH_CONSTANTS,
}];

pub fn builtin_module(name: &str) -> Option<&'static BuiltinModule> {
    MODULES.iter().find(|m| m.name == name)
}

impl BuiltinModule {
    pub fn function(&self, name: &str) -> Option<&'static Builtin> {
        self.functions.iter().find(|b| b.name == name)
    }

    pub fn constant(&self, name: &str) -> Option<f64> {
        self.constants.iter().find(|c| c.0 == name).map(|c| c.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_default_is_one_of_its_choices() {
        for b in BUILTINS {
            for s in b.settings {
                if let SettingKind::Choice(choices) = s.kind {
                    assert!(choices.contains(&s.default.unwrap()), "{}.{}", b.name, s.name);
                }
            }
        }
    }

    #[test]
    fn names_are_unique() {
        for (i, b) in BUILTINS.iter().enumerate() {
            assert!(BUILTINS[i + 1..].iter().all(|other| other.name != b.name), "{}", b.name);
        }
    }

    #[test]
    fn counts_arguments() {
        assert_eq!(builtin("take").unwrap().required_args(), 2);
        assert_eq!(builtin("input").unwrap().required_args(), 0);
        assert_eq!(builtin("input").unwrap().max_args(), Some(1));
        assert_eq!(builtin("print").unwrap().max_args(), None);
    }
}
