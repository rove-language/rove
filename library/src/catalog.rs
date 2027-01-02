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
    /// The same kind of value as the first argument: text for text.
    SameKind,
    Dict,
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
    // Takes the last item off the list and gives it back.
    Method { name: "pop", args: 0, returns: Returns::Unknown },
    // Takes the first item equal to this off the list.
    Method { name: "remove", args: 1, returns: Returns::Nothing },
    // Where the first equal item is, or nothing.
    Method { name: "find", args: 1, returns: Returns::Unknown },
    // The items from one position up to (not including) another.
    Method { name: "slice", args: 2, returns: Returns::List },
];

/// Is this one of the actions values have, with that many values? If not, but
/// the name is, it's a function in a field of that name, like `cart.add(a, b)`.
pub fn is_action(name: &str, args: usize) -> bool {
    LIST_METHODS
        .iter()
        .chain(TEXT_METHODS)
        .chain(DICT_METHODS)
        .any(|m| m.name == name && (m.args == args || (TO_THE_END.contains(&name) && m.args == args + 1)))
}

pub fn is_action_name(name: &str) -> bool {
    LIST_METHODS.iter().chain(TEXT_METHODS).chain(DICT_METHODS).any(|m| m.name == name)
}

/// Methods on a dictionary, like `ages.get("Mia", 0)`.
pub const DICT_METHODS: &[Method] = &[
    Method { name: "contains", args: 1, returns: Returns::Bool },
    // The value for a key, or the second value when the key isn't there.
    Method { name: "get", args: 2, returns: Returns::Unknown },
    Method { name: "keys", args: 0, returns: Returns::List },
    Method { name: "values", args: 0, returns: Returns::List },
    // Each key and its value, as [key, value] lists.
    Method { name: "items", args: 0, returns: Returns::List },
    // Takes the key and its value out.
    Method { name: "remove", args: 1, returns: Returns::Nothing },
];

/// Methods whose last value can be left out: `xs.slice(2)` goes to the end.
/// The runtime has these as `rv_m_NAME_from`.
pub const TO_THE_END: &[&str] = &["slice", "slice_bytes"];

/// Methods that change a list or dictionary, so a `let` one can't use them.
pub const CHANGING_METHODS: &[&str] = &["add", "pop", "remove"];

pub const TEXT_METHODS: &[Method] = &[
    Method { name: "upper", args: 0, returns: Returns::Text },
    Method { name: "lower", args: 0, returns: Returns::Text },
    Method { name: "contains", args: 1, returns: Returns::Bool },
    Method { name: "starts_with", args: 1, returns: Returns::Bool },
    Method { name: "ends_with", args: 1, returns: Returns::Bool },
    // Where the text first appears (counting characters from 0), or nothing.
    Method { name: "find", args: 1, returns: Returns::Unknown },
    Method { name: "slice", args: 2, returns: Returns::Text },
    Method { name: "replace", args: 2, returns: Returns::Text },
    // Without spaces, tabs and new lines at either end.
    Method { name: "trim", args: 0, returns: Returns::Text },
    // Cut into a list of text at each place the separator appears.
    Method { name: "split", args: 1, returns: Returns::List },
    // The words, split wherever there are spaces, tabs or new lines.
    Method { name: "words", args: 0, returns: Returns::List },
    Method { name: "lines", args: 0, returns: Returns::List },
    // The text this many times over: "ab".repeat(3) is "ababab".
    Method { name: "repeat", args: 1, returns: Returns::Text },
    // True if all of the text fits a pattern (a POSIX extended regular
    // expression): "2024".matches("[0-9]+").
    Method { name: "matches", args: 1, returns: Returns::Bool },
    // Every piece of the text that fits a pattern, as a list.
    Method { name: "find_all", args: 1, returns: Returns::List },
    // A one-character text's number (its Unicode code point): "A".code() is 65.
    Method { name: "code", args: 0, returns: Returns::Number },
    // Like slice, with positions that count bytes, for files that aren't text.
    Method { name: "slice_bytes", args: 2, returns: Returns::Text },
    // Each byte of the text as a number from 0 to 255.
    Method { name: "bytes", args: 0, returns: Returns::List },
    // False for a file's bytes that aren't text, like a picture's.
    Method { name: "is_text", args: 0, returns: Returns::Bool },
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
        SettingKind::Choice(&["left", "right", "center"]),
        "left",
        "which side to line up on when padding",
    ),
    setting(
        "commas",
        SettingKind::Choice(&["no", "yes", "lakhs"]),
        "no",
        "commas in a big number: yes is 1,234,567, and lakhs is 12,34,567",
    ),
];

pub static BUILTINS: &[Builtin] = &[
    Builtin {
        name: "print",
        params: &["*values"],
        about: "show values on the screen",
        settings: &[
            setting(
                "end",
                SettingKind::Choice(&["new_line", "space", "nothing"]),
                "new_line",
                "what to write after the values",
            ),
            setting(
                "to",
                SettingKind::Choice(&["output", "errors"]),
                "output",
                "where it goes: the program's output, or its errors (standard error), which a pipe doesn't capture",
            ),
        ],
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
        about: "take some items from a list, or letters from text",
        settings: &[setting(
            "from",
            SettingKind::Choice(&["start", "end"]),
            "start",
            "take from the start or from the end",
        )],
        returns: Returns::SameKind,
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
        name: "kind",
        params: &["value"],
        about: "what kind of value this is: \"number\", \"text\", \"bool\", \"list\", \"dict\", \"nothing\", \"function\", \"result\", or a record's type name",
        settings: &[],
        returns: Returns::Text,
        tip: Some("if kind(reply) == \"dict\":"),
    },
    Builtin {
        name: "number",
        params: &["text"],
        about: "turn text like \"42\" into a number",
        settings: &[],
        returns: Returns::Number,
        tip: Some("attempt(fn() = number(t)) or else 0 goes on with 0 when t isn't a number."),
    },
    Builtin {
        name: "ok",
        params: &["value"],
        about: "a result that worked, holding its value: match it with ok(v), or take the value with ?",
        settings: &[],
        returns: Returns::Unknown,
        tip: None,
    },
    Builtin {
        name: "err",
        params: &["message"],
        about: "a result that failed, holding why: match it with err(e); ? passes it up to the caller",
        settings: &[],
        returns: Returns::Unknown,
        tip: None,
    },
    Builtin {
        name: "attempt",
        params: &["function"],
        about: "run a function, and give back ok(what it gives back), or err(why) if it stopped",
        settings: &[setting(
            "place",
            SettingKind::Choice(&["hidden", "shown"]),
            "hidden",
            "shown ends why with the file and line it stopped at, for a log",
        )],
        returns: Returns::Unknown,
        tip: Some("let got = attempt(fn() = files.read(path))"),
    },
    // `spawn f(x)`, `await task` and `await first(tasks)` are read as calls
    // of these three.
    Builtin {
        name: "spawn",
        params: &["call"],
        about: "start a call as a task, and go on without waiting for its answer",
        settings: &[],
        returns: Returns::Unknown,
        tip: Some("let page = spawn fetch(url)"),
    },
    Builtin {
        name: "await",
        params: &["task"],
        about: "wait for a task or a list of tasks, and give what it gave back; await first(tasks) takes the first one done",
        settings: &[],
        returns: Returns::Unknown,
        tip: Some("print(await page)"),
    },
    Builtin {
        name: "await first",
        params: &["tasks"],
        about: "wait for the first of these tasks to be done, and cancel the others",
        settings: &[],
        returns: Returns::Unknown,
        tip: Some("print(await first([a, b]))"),
    },
    Builtin {
        name: "character",
        params: &["code"],
        about: "the character with this number: character(65) is \"A\" (the other way is \"A\".code())",
        settings: &[],
        returns: Returns::Text,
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
    Builtin {
        name: "stop",
        params: &["message"],
        about: "stop the program with this message, the way Rove stops on a mistake",
        settings: &[],
        returns: Returns::Nothing,
        tip: Some(
            "a library can use it to say what went wrong: stop(\"the color must be a name or #rrggbb\")",
        ),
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
    math("pow", &["x", "n"], "x to the power n: math.pow(2, 10) is 1024"),
    math("exp", &["x"], "e to the power x"),
    Builtin {
        name: "log",
        params: &["x"],
        about: "the natural logarithm of x, or another with <base: 10>",
        settings: &[SettingSpec {
            name: "base",
            kind: SettingKind::Number,
            default: None,
            default_text: Some("math.e"),
            about: "the number the answer is a power of",
        }],
        returns: Returns::Number,
        tip: Some("math.log(1000) <base: 10> is 3"),
    },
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

const fn tool(
    name: &'static str,
    params: &'static [&'static str],
    returns: Returns,
    about: &'static str,
) -> Builtin {
    Builtin { name, params, about, settings: &[], returns, tip: None }
}

/// The `files` module: reading and writing files and folders. Paths are relative to the
/// folder the program runs in.
pub static FILES: &[Builtin] = &[
    tool("read", &["path"], Returns::Text, "all the text in a file"),
    tool("lines", &["path"], Returns::List, "the lines of a file, as a list of text"),
    tool("write", &["path", "text"], Returns::Nothing, "make or replace a file holding this text"),
    tool("append", &["path", "text"], Returns::Nothing, "add text to the end of a file, making it if needed"),
    tool("exists", &["path"], Returns::Bool, "true if there is a file or folder at this path"),
    tool("delete", &["path"], Returns::Nothing, "delete a file, or a folder with nothing in it"),
    Builtin {
        name: "list",
        params: &["folder"],
        about: "the names in a folder, in order (\".\" is the folder it runs in)",
        settings: &[setting(
            "deep",
            SettingKind::Choice(&["no", "yes"]),
            "no",
            "yes: the files in the folders inside it too, as paths like \"guide/start.md\"",
        )],
        returns: Returns::List,
        tip: None,
    },
    tool("is_folder", &["path"], Returns::Bool, "true if this path is a folder"),
    tool(
        "make_folder",
        &["path"],
        Returns::Nothing,
        "make a folder, and any folders above it that are missing",
    ),
    tool("copy", &["from", "to"], Returns::Nothing, "copy a file, or a folder with everything in it"),
    tool("move", &["from", "to"], Returns::Nothing, "move or rename a file or folder"),
    tool("delete_folder", &["path"], Returns::Nothing, "delete a folder and everything in it"),
    tool("size", &["path"], Returns::Number, "how many bytes a file holds"),
    tool(
        "modified",
        &["path"],
        Returns::Number,
        "when a file last changed, in seconds since 1970 (like time.seconds())",
    ),
    tool(
        "full_path",
        &["path"],
        Returns::Unknown,
        "the full path of a file or folder, from the top of the disk, with any links followed; nothing if it isn't there",
    ),
    tool(
        "temp_folder",
        &[],
        Returns::Text,
        "make a new, empty folder for temporary files, and give back its path",
    ),
    tool(
        "wait_for_change",
        &["paths", "seconds"],
        Returns::List,
        "wait until a file in a path or list of paths (folders all the way down) changes, appears or goes, \
         and give back which; [] if the seconds pass first (0 waits as long as it takes)",
    ),
];

/// The `time` module: clocks and waiting.
pub static TIME: &[Builtin] = &[
    tool("now", &[], Returns::Number, "seconds since the program started, as a decimal"),
    tool("sleep", &["seconds"], Returns::Nothing, "wait this many seconds (decimals are fine)"),
    tool("seconds", &[], Returns::Number, "seconds since 1 January 1970, the usual clock time"),
    Builtin {
        name: "date",
        params: &["seconds"],
        about: "a moment (seconds since 1970, like time.seconds()) as a dictionary: year, month, day, hour, \
                minute, second, weekday (\"Tuesday\"), month_name, day_of_year, zone (\"UTC+05:30\") and offset_minutes",
        settings: &[setting(
            "zone",
            SettingKind::Text,
            "\"local\"",
            "the time zone: \"local\" (this computer's), \"UTC\", or a name like \"Asia/Kolkata\" or \"America/New_York\"",
        )],
        returns: Returns::Dict,
        tip: Some("let now = time.date(time.seconds()) <zone: \"Asia/Tokyo\"> then \"{now[\"hour\"]}:{now[\"minute\"]}\""),
    },
];

/// The `board` module: the pins of a microcontroller board, for programs
/// built with `rove build --board`. On a computer it pretends, so the same
/// program runs (and its tests pass) before it goes onto the board.
pub static BOARD: &[Builtin] = &[
    tool("output", &["pin"], Returns::Nothing, "use a pin as an output, to turn something on and off"),
    Builtin {
        name: "input",
        params: &["pin"],
        about: "use a pin as an input, to read a button or a sensor",
        settings: &[setting(
            "pull",
            SettingKind::Choice(&["none", "up", "down"]),
            "none",
            "up or down: hold the pin high or low when nothing drives it, as for a button to ground",
        )],
        returns: Returns::Nothing,
        tip: None,
    },
    tool("write", &["pin", "on"], Returns::Nothing, "turn an output pin on (true) or off (false)"),
    tool("read", &["pin"], Returns::Bool, "true if an input pin is high (on), false if it's low"),
    tool(
        "analog_read",
        &["pin"],
        Returns::Number,
        "the voltage on an analog pin, as a whole number (0 to 1023 on most boards, 0 to 4095 on an ESP32)",
    ),
    tool(
        "analog_write",
        &["pin", "level"],
        Returns::Nothing,
        "a level from 0 (off) to 255 (fully on) on a pin, by switching it fast (PWM): dims a light, slows a motor",
    ),
    tool("led", &[], Returns::Number, "the pin of the board's own little light"),
    tool("on_board", &[], Returns::Bool, "true when the program is running on a board, false on a computer"),
    tool(
        "pretend",
        &["pin", "value"],
        Returns::Nothing,
        "on a computer, what board.read or board.analog_read give back for this pin, for trying and testing; \
         on a board it does nothing",
    ),
];

/// The `random` module: random numbers and choices.
pub static RANDOM: &[Builtin] = &[
    tool("number", &["low", "high"], Returns::Number, "a decimal from low up to (not including) high"),
    tool("whole", &["low", "high"], Returns::Number, "a whole number from low to high, both included"),
    tool("pick", &["items"], Returns::Unknown, "one item of a list, chosen at random"),
    tool(
        "shuffle",
        &["items"],
        Returns::List,
        "put a list in a random order (a let list gives back a shuffled copy)",
    ),
    tool("seed", &["n"], Returns::Nothing, "start the same random numbers every run, for tests"),
    tool(
        "token",
        &["bytes"],
        Returns::Text,
        "random text for secrets like session ids, from the system's secure source, as hex (2 letters a byte)",
    ),
];

/// The `system` module: the plain tools the standard library's `process`
/// and `cli` are built from.
pub static SYSTEM: &[Builtin] = &[
    tool(
        "run",
        &["command", "options"],
        Returns::Dict,
        "run a program and wait. command is text for the shell, or a list like [\"ls\", \"-l\"]; \
         options is a dictionary of \"input\", \"seconds\" (a time limit), \"folder\", \"env\", \"memory\" \
         and \"most_output\" (megabytes), \"keep_input_open\", \"terminal\" and \"passthrough\". Gives back a dictionary: output, errors, code, timed_out, \
         output_cut, signal, seconds, cpu_seconds, memory (peak megabytes), input_used and stopped_while",
    ),
    tool(
        "run_all",
        &["jobs", "at_once"],
        Returns::List,
        "run several programs at once: jobs is a list of commands, or dictionaries with a \"command\" and any of \
         run's options; at_once 0 means one per processor. Gives back run's results (each with its \"command\"), in order",
    ),
    tool(
        "args",
        &[],
        Returns::List,
        "the words typed after the program's name, like rove run app.rv these words",
    ),
    tool("env", &["name"], Returns::Unknown, "an environment variable's text, or nothing if it isn't set"),
    tool("exit", &["code"], Returns::Nothing, "end the program now; 0 means it went fine"),
    tool(
        "is_terminal",
        &[],
        Returns::Bool,
        "true if what the program prints goes to a terminal, not a file or pipe",
    ),
    tool(
        "is_testing",
        &[],
        Returns::Bool,
        "true while rove test runs this program for its tests: put what should only happen for real, like \
         starting a server, under if not system.is_testing():",
    ),
    tool(
        "input_ended",
        &[],
        Returns::Bool,
        "true once input() has met the end of the input (Ctrl-D, or the end of a file piped in), \
         to tell that apart from an empty line",
    ),
    tool("folder", &[], Returns::Text, "the folder the program is in now, as a full path"),
    tool(
        "change_folder",
        &["path"],
        Returns::Nothing,
        "go into another folder, like a shell's cd: files and programs run after it start from there",
    ),
    tool(
        "set_env",
        &["name", "value"],
        Returns::Nothing,
        "set an environment variable for this program and every program it runs; nothing as the value takes it away",
    ),
    tool(
        "ignore_interrupts",
        &["on"],
        Returns::Nothing,
        "true: Ctrl-C no longer ends this program, nor Ctrl-Z stops it (programs it runs still get them); \
         false: they do again",
    ),
    tool(
        "pipeline",
        &["commands", "options"],
        Returns::Dict,
        "run programs joined by pipes, like a shell's a | b | c: each one's output flows into the next as it's printed. \
         options is a dictionary of \"from\" (a file for the first one's input), \"to\" (a file for the last one's output), \
         \"append\", \"errors_to\" (a file, or \"output\"), \"capture\" (true gives the output back instead of printing it), \
         \"folder\" and \"env\". Gives back a dictionary: code (the last one's), codes, signal, output, errors, seconds \
         and stopped (a job number if Ctrl-Z stopped them, for system.resume; otherwise nothing)",
    ),
    tool(
        "start",
        &["command", "options"],
        Returns::Number,
        "start a program, or a list of commands joined by pipes, in the background and go on at once; gives back its \
         job number for system.wait, system.end and system.resume. \
         options: \"from\", \"to\", \"append\", \"errors_to\", \"folder\" and \"env\", as for system.pipeline",
    ),
    tool(
        "wait",
        &["job", "seconds"],
        Returns::Unknown,
        "wait for a job from system.start to end, or to be stopped, and give back a dictionary of its code, signal, \
         seconds, command and stopped; nothing if the seconds pass first (0 waits as long as it takes)",
    ),
    tool(
        "end",
        &["job"],
        Returns::Dict,
        "end a job from system.start, and everything it started, and give back what system.wait would",
    ),
    tool(
        "resume",
        &["job", "front"],
        Returns::Unknown,
        "let a stopped job go on. front true: it gets the terminal and this waits for it, like a shell's fg, \
         giving back what system.pipeline would; false: it runs in the background, like bg, and this gives back nothing",
    ),
    tool(
        "jobs",
        &[],
        Returns::List,
        "the jobs that are running or stopped, and those that ended since the last look (each listed once), as \
         dictionaries of job, command, state (\"running\", \"stopped\" or \"done\"), code and signal",
    ),
    tool(
        "read_key",
        &[],
        Returns::Unknown,
        "wait for one key and give back its name: a character like \"a\", or \"enter\", \"tab\", \"backspace\", \
         \"escape\", \"up\", \"down\", \"left\", \"right\", \"home\", \"end\", \"delete\", \"ctrl-c\" and the like; \
         nothing at the end of the input. Typed keys don't show while a program reads keys",
    ),
];

/// The `json` module: reading and writing JSON, the text format web services
/// and many tools use for data.
pub static JSON: &[Builtin] = &[
    tool(
        "parse",
        &["text"],
        Returns::Unknown,
        "the value JSON text holds: objects become dictionaries, arrays lists, null nothing",
    ),
    tool("text", &["value"], Returns::Text, "a value written as JSON, on one line"),
    tool("pretty", &["value"], Returns::Text, "a value written as JSON, over several lines with indents"),
];

/// The `net` module: talking to other programs over the network with TCP,
/// the plain connection the web and most services are built on. Servers
/// and connections are whole numbers. The standard library's `http` and
/// the `harbor` package are built on it.
pub static NET: &[Builtin] = &[
    tool(
        "listen",
        &["host", "port"],
        Returns::Number,
        "start a server on a port and give it back; host \"localhost\" lets only this computer connect, \
         \"\" any computer; port 0 picks a free one",
    ),
    tool(
        "accept",
        &["server", "seconds"],
        Returns::Unknown,
        "wait for the next connection to a server and give it back; nothing if the seconds pass first \
         (0 waits as long as it takes)",
    ),
    tool(
        "connect",
        &["host", "port", "seconds"],
        Returns::Number,
        "connect to a server, like (\"example.com\", 80, 10), and give back the connection",
    ),
    tool(
        "send",
        &["connection", "text"],
        Returns::Bool,
        "send text; false if the other side has hung up",
    ),
    tool(
        "receive",
        &["connection", "seconds"],
        Returns::Unknown,
        "the text that has arrived (maybe only part of a message), \"\" once the other side hangs up, \
         or nothing if the seconds pass first (0 waits as long as it takes)",
    ),
    tool(
        "send_file",
        &["connection", "path"],
        Returns::Bool,
        "send everything in a file, straight from the disk (pictures too); false if the other side has hung up",
    ),
    tool(
        "ready",
        &["handles", "seconds"],
        Returns::List,
        "wait until any of a list of servers and connections has something to read, and give back those that do; \
         [] if the seconds pass first (0 waits as long as it takes)",
    ),
    tool(
        "run",
        &["command", "options"],
        Returns::Number,
        "start a program and give back a connection to it, for net.ready and net.receive: what it prints arrives as it's printed. command and options are as for system.run, with \"input\", \"folder\" and \"env\"; without \"input\", net.send types into it. net.close stops it",
    ),
    tool(
        "ask",
        &["options"],
        Returns::Unknown,
        "ask a website for something, and give back a connection its answer arrives over, or nothing where that needs the curl program. http.start does this for you, and explains more",
    ),
    tool(
        "outcome",
        &["connection"],
        Returns::Dict,
        "how a program from net.run, or an answer from net.ask, ended, once net.receive gives \"\": a dictionary of its code, signal and errors. This closes the connection",
    ),
    tool("close", &["handle"], Returns::Nothing, "hang up a connection, or stop a server"),
    tool("port", &["server"], Returns::Number, "the port a server is listening on"),
    tool("byte_size", &["text"], Returns::Number, "how many bytes text takes when it's sent (letters like é take two or more)"),
    tool("peer", &["connection"], Returns::Unknown, "the address of who is on the other end, like \"127.0.0.1\""),
    tool(
        "websocket",
        &["connection", "key"],
        Returns::Bool,
        "answer a browser's request for a WebSocket (key is its Sec-WebSocket-Key header) so the connection carries whole messages; false if the other side has hung up",
    ),
    tool("send_message", &["connection", "text"], Returns::Bool, "send one text message over a WebSocket; false if the other side has hung up"),
    tool(
        "receive_message",
        &["connection", "seconds"],
        Returns::Unknown,
        "the next whole message from a WebSocket, \"\" once the other side hangs up, or nothing if none came before the seconds passed (0 waits as long as it takes; pings are answered for you)",
    ),
];

/// The `js` module: a program built for the web (`rove build --web`) using
/// the browser and any JavaScript library. Values are copied across as
/// JSON; things that can't be, like a canvas or a library, come back as a
/// handle (a dictionary like {"$js": 3}) to pass to js.method and the rest.
/// A path is text like "document.title" or "Math.max", read from the page's
/// global names, or a handle.
pub static JS: &[Builtin] = &[
    tool(
        "call",
        &["path", "values"],
        Returns::Unknown,
        "call a JavaScript function, like js.call(\"Math.max\", [3, 9]), with a list of values; \
         Rove functions in the list can be called back",
    ),
    tool(
        "method",
        &["object", "name", "values"],
        Returns::Unknown,
        "call a method on a handle or a path, like js.method(canvas, \"getContext\", [\"2d\"])",
    ),
    tool("get", &["path"], Returns::Unknown, "read a value, like js.get(\"location.hash\") or js.get([handle, \"width\"])"),
    tool("set", &["path", "value"], Returns::Nothing, "change a value, like js.set(\"document.title\", \"Hi\")"),
    tool("new", &["path", "values"], Returns::Unknown, "make a new object, like js.new(\"Date\", []), and give back its handle"),
    tool(
        "run",
        &["code", "values"],
        Returns::Unknown,
        "run a few lines of JavaScript, which see the list of values as `values`, and give back what it returns",
    ),
    tool(
        "load",
        &["name", "then"],
        Returns::Nothing,
        "load a JavaScript module: an npm package name like \"canvas-confetti\" (from esm.sh) or an address; \
         then(ok(handle)) is called once it's ready, or then(err(why))",
    ),
    tool("free", &["object"], Returns::Nothing, "let go of a handle once it's not needed"),
    tool("in_browser", &[], Returns::Bool, "true when the program is running in a web browser"),
];

pub static MODULES: &[BuiltinModule] = &[
    BuiltinModule {
        name: "math",
        about: "square roots, angles and other number tools",
        functions: MATH,
        constants: MATH_CONSTANTS,
    },
    BuiltinModule {
        name: "files",
        about: "reading and writing files and folders",
        functions: FILES,
        constants: &[],
    },
    BuiltinModule { name: "time", about: "clocks and waiting", functions: TIME, constants: &[] },
    BuiltinModule { name: "random", about: "random numbers and choices", functions: RANDOM, constants: &[] },
    BuiltinModule {
        name: "board",
        about: "the pins of a microcontroller board, like an ESP32 or a Raspberry Pi Pico",
        functions: BOARD,
        constants: &[],
    },
    BuiltinModule {
        name: "system",
        about: "running other programs, arguments and the environment",
        functions: SYSTEM,
        constants: &[],
    },
    BuiltinModule { name: "json", about: "reading and writing JSON data", functions: JSON, constants: &[] },
    BuiltinModule {
        name: "js",
        about: "the web browser and JavaScript libraries, for programs built with --web",
        functions: JS,
        constants: &[],
    },
    BuiltinModule {
        name: "net",
        about: "connections over the network (TCP): servers and clients",
        functions: NET,
        constants: &[],
    },
];

pub fn builtin_module(name: &str) -> Option<&'static BuiltinModule> {
    MODULES.iter().find(|m| m.name == name)
}

/// The built-in module a function belongs to, if it belongs to one.
pub fn module_of(function: &Builtin) -> Option<&'static BuiltinModule> {
    MODULES.iter().find(|m| m.functions.iter().any(|f| std::ptr::eq(f, function)))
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

    /// `let f = board.write` needs a function in rove.c that takes its values
    /// as a list, and a missing one only shows when a C compiler sees it.
    #[test]
    fn every_function_can_be_a_value() {
        let c = crate::RUNTIME_C;
        for b in BUILTINS {
            assert!(c.contains(&format!("rvb_{}(", b.name.replace(' ', "_"))), "{}", b.name);
        }
        let mut missing = Vec::new();
        for m in MODULES {
            for f in m.functions {
                let (module, name) = (m.name, f.name);
                let short = if module == "math" { format!("({name})") } else { format!("({module}, {name})") };
                let by_macro = c.match_indices(&short).any(|(at, _)| {
                    let before = c[..at].trim_end_matches(|d: char| d.is_ascii_digit());
                    before.ends_with("RV_LIB") || before.ends_with("RV_MATH")
                });
                if !by_macro && !c.contains(&format!("rvb_{module}_{name}(")) {
                    missing.push(format!("{module}.{name}"));
                }
            }
        }
        assert!(missing.is_empty(), "rove.c has no rvb_ function for {missing:?}");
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
