//! What the editor asks for: mistakes, hover, completion, go-to-definition,
//! the outline, and help with a call's values.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rove_library::{Builtin, BuiltinModule, Method, SettingSpec};
use rove_reader::ast::SettingDecl;

use super::index::{self, Def, DefKind, Index, Library, Owner, Target};
use super::json::{obj, Json};
use super::text;
use crate::compile::{Failure, Source};

/// One open file, and what is known about it.
pub struct Document {
    pub path: PathBuf,
    pub text: String,
    /// From the last time the file read without mistakes.
    pub index: Option<Index>,
    pub libraries: HashMap<String, Library>,
    /// Functions sure to keep their promises, from the last check of this text.
    pub proved: Vec<rove_checker::Proof>,
}

impl Document {
    pub fn new(path: PathBuf, text: String) -> Document {
        let mut doc = Document { path, text, index: None, libraries: HashMap::new(), proved: Vec::new() };
        doc.reindex();
        doc
    }

    pub fn set_text(&mut self, text: String) {
        self.text = text;
        self.proved.clear();
        self.reindex();
    }

    fn reindex(&mut self) {
        let text = self.text.strip_prefix('\u{feff}').unwrap_or(&self.text);
        if let Ok(program) = rove_reader::read(text) {
            let index = Index::build(&program, text);
            self.libraries = index::libraries(&index.uses, &self.path);
            self.index = Some(index);
        }
    }

    pub fn lines(&self) -> Vec<&str> {
        self.text.split('\n').map(|l| l.trim_end_matches('\r')).collect()
    }
}

// ---------------------------------------------------------------- mistakes

/// A mistake or a note `rove check` would report, taken apart.
#[derive(Debug, PartialEq)]
pub struct Problem {
    pub message: String,
    /// The file it's in, as the report names it, and where.
    pub file: Option<String>,
    pub line: usize,
    pub col: usize,
    pub len: usize,
    pub pointer: Option<String>,
    pub fix: Option<String>,
    /// A note: the program can be built, but this is worth a look.
    pub note: bool,
}

/// Check a file exactly as `rove check` does, and give back its mistakes,
/// or its notes when it has none, and the functions sure to keep their
/// promises.
pub fn check(doc: &Document) -> (Vec<Problem>, Vec<rove_checker::Proof>) {
    let filename =
        doc.path.file_name().map_or_else(|| "program.rv".into(), |f| f.to_string_lossy().into_owned());
    let text = doc.text.strip_prefix('\u{feff}').unwrap_or(&doc.text).to_string();
    let source = Source { path: doc.path.clone(), filename, text };
    // A bug in a later stage must not stop the editor's help.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::compile::notes(&source)));
    match result {
        Ok(Ok(found)) => (found.mistakes.iter().chain(&found.notes).map(|m| read_report(&m.shown())).collect(), found.proved),
        Ok(Err(Failure::Rove(report))) => {
            (report.0.iter().map(|m| read_report(&m.shown())).collect(), Vec::new())
        }
        Ok(Err(Failure::Other(report))) => (vec![read_report(&report)], Vec::new()),
        Err(_) => {
            let problem = Problem {
                message: "Rove itself ran into a problem checking this file. This is a bug in Rove: please report it, with the program.".into(),
                file: None,
                line: 1,
                col: 1,
                len: 1,
                pointer: None,
                fix: None,
                note: false,
            };
            (vec![problem], Vec::new())
        }
    }
}

/// Take a report apart: its message, where it points and its fix.
pub fn read_report(report: &str) -> Problem {
    let mut problem = Problem {
        message: String::new(),
        file: None,
        line: 1,
        col: 1,
        len: 1,
        pointer: None,
        fix: None,
        note: report.starts_with("Note: "),
    };
    let lines: Vec<&str> = report.lines().collect();
    let mut message = Vec::new();
    let mut i = 0;
    while i < lines.len() && !lines[i].starts_with("  --> ") && !lines[i].starts_with("  Fix: ") {
        let line = lines[i];
        let line = ["Error: ", "Stopped: ", "Note: "]
            .iter()
            .find_map(|word| line.strip_prefix(word))
            .unwrap_or(line);
        message.push(line);
        i += 1;
    }
    problem.message = message.join("\n").trim().to_string();
    if let Some(place) = lines.get(i).and_then(|l| l.strip_prefix("  --> ")) {
        if let Some((file, line)) = place.rsplit_once(", line ") {
            problem.file = Some(file.to_string());
            problem.line = line.trim().parse().unwrap_or(1);
        }
        // Then "   |", the line of code, and the marks under it.
        if let Some(marks) = lines.get(i + 3).and_then(|l| l.split_once("| ").map(|(_, m)| m)) {
            let spaces = marks.chars().take_while(|&c| c == ' ').count();
            let hats = marks.chars().skip(spaces).take_while(|&c| c == '^').count();
            if hats > 0 {
                problem.col = spaces + 1;
                problem.len = hats;
                let pointer = marks.chars().skip(spaces + hats).collect::<String>();
                problem.pointer = Some(pointer.trim().to_string()).filter(|p| !p.is_empty());
            }
        }
        i += 4;
    }
    let mut fix = Vec::new();
    for line in &lines[i.min(lines.len())..] {
        if let Some(first) = line.strip_prefix("  Fix: ") {
            fix.push(first.to_string());
        } else if !fix.is_empty() {
            fix.push(line.strip_prefix("       ").unwrap_or(line).to_string());
        }
    }
    if !fix.is_empty() {
        problem.fix = Some(fix.join("\n").trim_end().to_string());
    }
    problem
}

/// The `publishDiagnostics` list for a file: empty when there's nothing to
/// say about it.
pub fn diagnostics(doc: &mut Document) -> Json {
    let (problems, proved) = check(doc);
    doc.proved = proved;
    Json::List(problems.iter().map(|problem| diagnostic(doc, problem)).collect())
}

fn diagnostic(doc: &Document, problem: &Problem) -> Json {
    let lines = doc.lines();
    let own_name = doc.path.file_name().map(|f| f.to_string_lossy().into_owned());
    let mut message = problem.message.clone();
    if let Some(pointer) = &problem.pointer {
        message.push_str(&format!(" ({pointer})"));
    }
    if let Some(fix) = &problem.fix {
        message.push_str(&format!("\n\nFix: {fix}"));
    }
    let in_this_file = problem.file.is_none() || problem.file == own_name;
    let (line, col, len) = if in_this_file {
        (problem.line, problem.col, problem.len)
    } else {
        // A mistake inside a library: point at the `use` line that brings it in.
        let file = problem.file.clone().unwrap_or_default();
        message = format!("in {file}, line {}: {message}", problem.line);
        let library = library_of(&file);
        let use_line = doc.index.as_ref().and_then(|index| {
            index
                .mentions
                .iter()
                .find(|m| {
                    matches!(&m.target, Target::Module(name) if *name == library)
                        && index.line(m.span.line).starts_with("use ")
                })
                .map(|m| (m.span.line, m.span.col, m.span.len))
        });
        use_line.unwrap_or((1, 1, lines.first().map_or(1, |l| l.chars().count().max(1))))
    };
    // A mistake at the very end of a line (like a missing `:`) still gets a mark.
    let line_len = lines.get(line.wrapping_sub(1)).map_or(0, |l| l.chars().count());
    let (col, len) = if col > line_len { (line_len.max(1), 1) } else { (col, len) };
    obj([
        ("range", text::range(&lines, line, col, len)),
        // 1: a mistake; 2: a warning.
        ("severity", if problem.note { 2 } else { 1 }.into()),
        ("source", "rove".into()),
        ("message", message.into()),
    ])
}

/// The library a report's file name belongs to: `robot` for
/// `rove_packages/robot/robot.rv`, `cli` for `cli.rv (standard library)`.
fn library_of(file: &str) -> String {
    let file = file.trim_end_matches(" (standard library)");
    let name = Path::new(file).file_stem().map(|s| s.to_string_lossy().into_owned());
    name.unwrap_or_default()
}

// ------------------------------------------------------------------ hover

pub fn hover(doc: &Document, line: usize, col: usize) -> Json {
    let lines = doc.lines();
    let current = lines.get(line - 1).copied().unwrap_or("");
    let found = doc.index.as_ref().and_then(|index| {
        let mention = index.mention_at(line, col)?;
        let shown = describe_target(doc, index, &mention.target)?;
        Some((shown, mention.span))
    });
    let (markdown, span) = match found {
        Some(found) => found,
        None => {
            // Keywords, and built-ins in code that doesn't read yet.
            let Some((word, start)) = text::word_at(current, col) else {
                return Json::Null;
            };
            let shown = keyword_about(&word)
                .map(|about| format!("```rove\n{word}\n```\n{about}"))
                .or_else(|| rove_library::builtin(&word).map(describe_builtin))
                .or_else(|| rove_library::builtin_module(&word).map(describe_builtin_module));
            match shown {
                Some(shown) => (shown, rove_reader::Span::new(line, start, word.chars().count())),
                None => return Json::Null,
            }
        }
    };
    obj([
        ("contents", obj([("kind", "markdown".into()), ("value", markdown.into())])),
        ("range", text::range(&lines, span.line, span.col, span.len)),
    ])
}

fn describe_target(doc: &Document, index: &Index, target: &Target) -> Option<String> {
    match target {
        Target::Def(at) => {
            let def = &index.defs[*at];
            let mut shown = describe_def(index, def);
            let proof = doc.proved.iter().find(|proof| proof.name == def.name);
            if let Some(proof) = proof.filter(|_| def.top && matches!(def.kind, DefKind::Function { .. })) {
                let given = crate::check::given_words(proof.lists);
                shown.push_str(&format!("\n\nIt keeps its promises, whatever {given} it's given."));
            }
            Some(shown)
        }
        Target::Builtin(b) => Some(describe_builtin(b)),
        Target::Module(name) => {
            let library = doc.libraries.get(name);
            match library.and_then(|l| l.builtin) {
                Some(module) => Some(describe_builtin_module(module)),
                None => {
                    let mut out = format!("```rove\nuse {name}\n```\n");
                    match library {
                        Some(library) => {
                            if let Some(about) = library.index.as_ref().map(|i| i.file_comment()) {
                                out.push_str(&about);
                                out.push_str("\n\n");
                            }
                            if let Some(path) = &library.path {
                                out.push_str(&format!("From `{}`", shown_path(path, &doc.path)));
                            }
                        }
                        None => out.push_str("A library that isn't found yet."),
                    }
                    Some(out)
                }
            }
        }
        Target::Member { module, name } => {
            let library = doc.libraries.get(module)?;
            if let Some(builtin) = library.builtin {
                if let Some(function) = builtin.function(name) {
                    return Some(describe_builtin(function));
                }
                let (_, value, about) = builtin.constants.iter().find(|c| c.0 == name)?;
                return Some(format!("```rove\n{module}.{name} = {value}\n```\n{about}"));
            }
            let (lib_index, def) = library.top_def(name)?;
            Some(describe_def(lib_index, def).replacen(&format!(" {name}"), &format!(" {module}.{name}"), 1))
        }
        Target::Setting { owner, name } => describe_setting(doc, index, owner, name),
        Target::Method(name) => {
            method_about(name).map(|(on, about)| format!("```rove\n.{name}\n```\n{about} ({on})"))
        }
    }
}

fn describe_def(index: &Index, def: &Def) -> String {
    let code = match &def.kind {
        DefKind::Function { params, settings, server } => {
            let word = if *server { "server fn" } else { "fn" };
            let mut sig = format!("{word} {}({})", def.name, params.join(", "));
            if !settings.is_empty() {
                let shown: Vec<String> = settings.iter().map(setting_decl_shown).collect();
                sig.push_str(&format!(" <{}>", shown.join(", ")));
            }
            for line in index.promises(def.span.line) {
                sig.push_str(&format!("\n    {line}"));
            }
            sig
        }
        DefKind::Type { dict, fields } => {
            let mut out = format!("{} {}:", if *dict { "dict" } else { "type" }, def.name);
            for field in fields {
                out.push_str(&format!("\n    {}", field.said()));
            }
            out
        }
        DefKind::CFunction { params, returns } => {
            let shown: Vec<String> = params.iter().map(|(n, t)| format!("{n}: {t}")).collect();
            let back = returns.as_ref().map(|r| format!(" -> {r}")).unwrap_or_default();
            format!("c fn {}({}){back}", def.name, shown.join(", "))
        }
        DefKind::Section => format!("<{}>:", def.name),
        DefKind::Value { .. } | DefKind::LoopValue | DefKind::MatchValue | DefKind::Test => {
            index.line(def.span.line).trim_end_matches(':').to_string()
        }
        DefKind::Param { function } => def.name.clone() + &format!("    # a value given to {function}"),
    };
    let what = match &def.kind {
        DefKind::Value { can_change: false } => "A value that stays the same (made with `let`).",
        DefKind::Value { can_change: true } => "A value that can change (made with `var`).",
        DefKind::LoopValue => "Each item in turn, in this `for` loop.",
        DefKind::MatchValue => "The value this `match` case holds.",
        DefKind::Section => "A named part of the program.",
        _ => "",
    };
    let mut out = format!("```rove\n{code}\n```");
    let doc = index.doc_comment(def.span.line);
    for part in [what, doc.as_str()] {
        if !part.is_empty() {
            out.push('\n');
            out.push_str(part);
        }
    }
    if !def.top && !matches!(def.kind, DefKind::Param { .. }) {
        out.push_str(&format!("\n\n*line {}*", def.span.line));
    }
    out
}

pub fn builtin_signature(b: &Builtin) -> String {
    let name = match rove_library::catalog::module_of(b) {
        Some(module) => format!("{}.{}", module.name, b.name),
        None => b.name.to_string(),
    };
    let mut sig = format!("{name}({})", b.param_names());
    if !b.settings.is_empty() {
        let shown: Vec<String> =
            b.settings.iter().map(|s| format!("{}: {}", s.name, s.default_shown())).collect();
        sig.push_str(&format!(" <{}>", shown.join(", ")));
    }
    sig
}

fn describe_builtin(b: &Builtin) -> String {
    let mut out = format!("```rove\n{}\n```\n{}", builtin_signature(b), capital(b.about));
    if !b.settings.is_empty() {
        out.push_str("\n\n**Settings** (change one with a tag, like `<");
        out.push_str(&format!("{}: ...>`):", b.settings[0].name));
        for s in b.settings {
            out.push_str(&format!(
                "\n- `{}`: {}, now **{}**. {}",
                s.name,
                s.options_shown(),
                s.default_shown(),
                capital(s.about)
            ));
        }
    }
    if let Some(tip) = b.tip {
        out.push_str(&format!("\n\nTip: {tip}"));
    }
    out
}

fn describe_builtin_module(module: &BuiltinModule) -> String {
    let mut out = format!("```rove\nuse {}\n```\n{}, built into Rove.\n", module.name, capital(module.about));
    for f in module.functions {
        out.push_str(&format!("\n- `{}.{}({})`: {}", module.name, f.name, f.param_names(), f.about));
    }
    for (name, _, about) in module.constants {
        out.push_str(&format!("\n- `{}.{name}`: {about}", module.name));
    }
    out
}

fn describe_setting(doc: &Document, index: &Index, owner: &Owner, name: &str) -> Option<String> {
    let (whose, specs) = owner_settings(doc, index, owner)?;
    match specs.into_iter().find(|s| s.name() == name)? {
        AnySetting::Builtin(spec) => Some(format!(
            "```rove\n<{name}: {}>\n```\nA setting of `{whose}`: {}. Without a tag it's **{}**.",
            spec.options_shown(),
            spec.about,
            spec.default_shown()
        )),
        AnySetting::Declared(decl) => {
            let (options, default) = index::declared_setting_shown(&decl);
            Some(format!("```rove\n<{name}: {options}>\n```\nA setting of `{whose}`. Without a tag it's **{default}**."))
        }
    }
}

/// A setting from the catalog of built-ins, or declared by a Rove function.
pub enum AnySetting {
    Builtin(&'static SettingSpec),
    Declared(SettingDecl),
}

impl AnySetting {
    pub fn name(&self) -> &str {
        match self {
            AnySetting::Builtin(s) => s.name,
            AnySetting::Declared(d) => &d.name.text,
        }
    }

    pub fn choices(&self) -> Vec<String> {
        match self {
            AnySetting::Builtin(s) => s.choices().iter().map(|c| c.to_string()).collect(),
            AnySetting::Declared(d) => match &d.kind {
                rove_reader::ast::DeclaredKind::Choice { choices, .. } => {
                    choices.iter().map(|c| c.text.clone()).collect()
                }
                _ => Vec::new(),
            },
        }
    }

    pub fn summary(&self) -> String {
        match self {
            AnySetting::Builtin(s) => format!("{}, now {}", s.options_shown(), s.default_shown()),
            AnySetting::Declared(d) => {
                let (options, default) = index::declared_setting_shown(d);
                format!("{options}, now {default}")
            }
        }
    }

    pub fn about(&self) -> String {
        match self {
            AnySetting::Builtin(s) => capital(s.about),
            AnySetting::Declared(_) => String::new(),
        }
    }
}

/// The settings of whatever `owner` is, and how to name it.
fn owner_settings(doc: &Document, index: &Index, owner: &Owner) -> Option<(String, Vec<AnySetting>)> {
    let found = match owner {
        Owner::Builtin(b) => (b.name.to_string(), b.settings.iter().map(AnySetting::Builtin).collect()),
        Owner::Format => (
            "a value in text".to_string(),
            rove_library::FORMAT_SETTINGS.iter().map(AnySetting::Builtin).collect(),
        ),
        Owner::Def(at) => match &index.defs[*at].kind {
            DefKind::Function { settings, .. } => {
                (index.defs[*at].name.clone(), settings.iter().cloned().map(AnySetting::Declared).collect())
            }
            _ => return None,
        },
        Owner::Member { module, name } => {
            let (_, def) = doc.libraries.get(module)?.top_def(name)?;
            match &def.kind {
                DefKind::Function { settings, .. } => {
                    (format!("{module}.{name}"), settings.iter().cloned().map(AnySetting::Declared).collect())
                }
                _ => return None,
            }
        }
    };
    Some(found)
}

/// Settings for the owner named in a tag's text: `sort`, `math.round`,
/// `greet`, `robot.clamp`, or `text`.
pub fn settings_named(doc: &Document, name: &str) -> Option<(String, Vec<AnySetting>)> {
    let index = doc.index.as_ref();
    let owner = if name == "text" {
        Owner::Format
    } else if let Some((module, member)) = name.split_once('.') {
        match rove_library::builtin_module(module).and_then(|m| m.function(member)) {
            Some(b) => Owner::Builtin(b),
            None => Owner::Member { module: module.into(), name: member.into() },
        }
    } else if let Some(at) = index.and_then(|i| i.defs.iter().position(|d| d.top && d.name == name)) {
        Owner::Def(at)
    } else {
        Owner::Builtin(rove_library::builtin(name)?)
    };
    let empty = Index::default();
    owner_settings(doc, index.unwrap_or(&empty), &owner)
}

fn setting_decl_shown(decl: &SettingDecl) -> String {
    let (options, default) = index::declared_setting_shown(decl);
    match &decl.kind {
        rove_reader::ast::DeclaredKind::Choice { .. } => format!("{}: {options} = {default}", decl.name.text),
        _ => format!(
            "{}: {} = {default}",
            decl.name.text,
            options.trim_start_matches("a ").trim_start_matches("some ")
        ),
    }
}

fn capital(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn shown_path(path: &Path, from: &Path) -> String {
    let base = from.parent().and_then(|p| p.canonicalize().ok());
    let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    match base.as_deref().and_then(|b| full.strip_prefix(b).ok()) {
        Some(rel) => rel.display().to_string(),
        None if path.starts_with(std::env::temp_dir()) => {
            format!("{} (standard library)", path.file_name().unwrap_or_default().to_string_lossy())
        }
        None => full.display().to_string(),
    }
}

/// What each keyword does, in a sentence, for hover.
pub fn keyword_about(word: &str) -> Option<&'static str> {
    Some(match word {
        "let" => "Makes a value that stays the same: `let name = \"Zed\"`. Use `var` for one that changes.",
        "var" => "Makes a value that can change later: `var score = 0`, then `score += 1`.",
        "fn" => "Makes a function: `fn add(a, b) = a + b`, or with `:` and an indented block. `fn(x) = x * 2` makes one with no name.",
        "return" => "Gives a value back from a function, and leaves it.",
        "if" => "Runs the indented block under it only when the condition is true.",
        "else" => "Runs when the `if` above wasn't true. `else if` tries another condition.",
        "for" => "Runs the block once for each item: `for name in names:`. `for i in 1...10:` counts.",
        "in" => "Used in `for item in items:`, and after `using` to name a section.",
        "while" => "Runs the block again and again, as long as the condition is true.",
        "and" => "True when both sides are true.",
        "or" => "True when either side is true.",
        "not" => "Turns true into false, and false into true.",
        "true" | "false" => "A yes-or-no value (a bool).",
        "nothing" => "No value at all. A function without `return` gives back nothing.",
        "break" => "Leaves the loop it's in, straight away.",
        "continue" => "Skips the rest of this turn of the loop, and goes on with the next.",
        "using" => "Changes a function's settings for the rest of the file, or for the indented block under it: `using sort <order: high_first>`.",
        "use" => "Brings in a library: `use math`, then `math.sqrt(2)`.",
        "match" => "Compares a value with each case below it, from the top, and runs the first that fits.",
        "type" => "Makes a new kind of value with named fields: `type Player:`, then one field on each line.",
        "test" => "A test: `test \"adding works\":` and code under it. It runs only under `rove test`.",
        "expect" => "In a test: checks that something is true, like `expect add(2, 3) == 5`.",
        "pretend" => "In a test: does something else in place of a function, until the test ends. `pretend time.now() = 0`, or `pretend files.read(path):` and code under it.",
        "spawn" => "Starts a call as a task, and goes on without waiting for its answer: `let page = spawn fetch(url)`, then `await page`.",
        "await" => "Waits for a task and gives what it gave back. With a list of tasks it gives a list; `await first(tasks)` gives the first one that's done, and cancels the others.",
        "needs" => "At the top of a function: what has to be true when it's called, like `needs marks.length > 0`. A call that gets it wrong stops there.",
        "promises" => "At the top of a function: what's true of the value it gives back, called `result`, like `promises result >= 0`. `rove test` looks for values that break it.",
        _ => return None,
    })
}

/// Which kind of value a method works on, and what it does.
pub fn method_about(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "add" => ("lists", "Puts an item on the end of the list."),
        "pop" => ("lists", "Takes the last item off the list and gives it back."),
        "remove" => {
            ("lists and dictionaries", "Takes the first equal item off a list, or a key out of a dictionary.")
        }
        "contains" => ("lists, dictionaries and text", "True if the item, key or piece of text is in it."),
        "find" => (
            "lists and text",
            "Where the first equal item (or piece of text) is, counting from 0, or nothing.",
        ),
        "slice" => ("lists and text", "The part from one position up to (not including) another."),
        "get" => ("dictionaries", "The value for a key, or the second value when the key isn't there."),
        "keys" => ("dictionaries", "All the keys, as a list."),
        "values" => ("dictionaries", "All the values, as a list."),
        "items" => ("dictionaries", "Each key and its value, as [key, value] lists."),
        "upper" => ("text", "The text in capital letters."),
        "lower" => ("text", "The text in small letters."),
        "starts_with" => ("text", "True if the text starts with this."),
        "ends_with" => ("text", "True if the text ends with this."),
        "replace" => ("text", "The text with every copy of the first value changed to the second."),
        "trim" => ("text", "The text without spaces, tabs and new lines at either end."),
        "split" => ("text", "Cuts the text into a list at each place the separator appears."),
        "words" => ("text", "The words, split wherever there are spaces, tabs or new lines."),
        "lines" => ("text", "The lines, as a list."),
        "repeat" => ("text", "The text this many times over: \"ab\".repeat(3) is \"ababab\"."),
        "matches" => ("text", "True if all of the text fits a pattern (a regular expression)."),
        "find_all" => ("text", "Every piece of the text that fits a pattern, as a list."),
        "code" => ("text", "A one-character text's number: \"A\".code() is 65."),
        "slice_bytes" => ("text", "Like slice, with positions that count bytes, for files that aren't text."),
        "bytes" => ("text", "Each byte of the text as a number from 0 to 255."),
        "is_text" => (
            "text",
            "True if it's text people can read, and false for the bytes of a picture or another file.",
        ),
        "length" => ("lists, dictionaries and text", "How many items, keys or characters there are."),
        _ => return None,
    })
}

// ------------------------------------------------------ go to definition

pub fn definition(doc: &Document, uri: &str, line: usize, col: usize) -> Json {
    let Some(index) = doc.index.as_ref() else {
        return Json::Null;
    };
    let Some(mention) = index.mention_at(line, col) else {
        return Json::Null;
    };
    let lines = doc.lines();
    let here = |def: &Def| {
        obj([("uri", uri.into()), ("range", text::range(&lines, def.span.line, def.span.col, def.span.len))])
    };
    match &mention.target {
        Target::Def(at) => here(&index.defs[*at]),
        Target::Setting { owner: Owner::Def(at), name } => match &index.defs[*at].kind {
            DefKind::Function { settings, .. } => match settings.iter().find(|s| s.name.text == *name) {
                Some(s) => obj([
                    ("uri", uri.into()),
                    (
                        "range",
                        text::range(&lines, s.name.span.line, s.name.span.col, s.name.text.chars().count()),
                    ),
                ]),
                None => here(&index.defs[*at]),
            },
            _ => Json::Null,
        },
        Target::Module(name) => match doc.libraries.get(name).and_then(|l| l.path.as_ref()) {
            Some(path) => obj([("uri", file_uri(path).into()), ("range", text::range(&[], 1, 1, 0))]),
            None => Json::Null,
        },
        Target::Member { module, name } | Target::Setting { owner: Owner::Member { module, name }, .. } => {
            let Some(library) = doc.libraries.get(module) else {
                return Json::Null;
            };
            let (Some(path), Some((lib_index, def))) = (&library.path, library.top_def(name)) else {
                return Json::Null;
            };
            let lib_lines: Vec<&str> = lib_index.lines.iter().map(String::as_str).collect();
            obj([
                ("uri", file_uri(path).into()),
                ("range", text::range(&lib_lines, def.span.line, def.span.col, def.span.len)),
            ])
        }
        _ => Json::Null,
    }
}

// ----------------------------------------------------------- completion

/// LSP's numbers for kinds of completion.
mod kind {
    pub const METHOD: usize = 2;
    pub const FUNCTION: usize = 3;
    pub const FIELD: usize = 5;
    pub const VARIABLE: usize = 6;
    pub const MODULE: usize = 9;
    pub const PROPERTY: usize = 10;
    pub const KEYWORD: usize = 14;
    pub const ENUM_MEMBER: usize = 20;
    pub const CONSTANT: usize = 21;
    pub const STRUCT: usize = 22;
}

fn item(label: &str, kind: usize, detail: &str, doc: &str) -> Json {
    let mut pairs = vec![("label".to_string(), Json::from(label)), ("kind".to_string(), kind.into())];
    if !detail.is_empty() {
        pairs.push(("detail".to_string(), detail.into()));
    }
    if !doc.is_empty() {
        pairs.push(("documentation".to_string(), obj([("kind", "markdown".into()), ("value", doc.into())])));
    }
    Json::Object(pairs)
}

pub fn completion(doc: &Document, line: usize, col: usize) -> Json {
    let lines = doc.lines();
    let current = lines.get(line - 1).copied().unwrap_or("");
    let before: String = current.chars().take(col - 1).collect();
    let mut items = Vec::new();

    // Inside a settings tag: the settings, or a setting's choices.
    if let Some(tag) = text::tag_context(&before) {
        if let Some((whose, settings)) = settings_named(doc, &tag.owner) {
            match &tag.value_of {
                Some(setting) => {
                    if let Some(s) = settings.iter().find(|s| s.name() == setting) {
                        for choice in s.choices() {
                            items.push(item(
                                &choice,
                                kind::ENUM_MEMBER,
                                &format!("{whose} <{setting}>"),
                                &s.about(),
                            ));
                        }
                    }
                }
                None => {
                    for s in settings.iter().filter(|s| !tag.given.iter().any(|g| g == s.name())) {
                        let mut entry = item(s.name(), kind::PROPERTY, &s.summary(), &s.about());
                        if let Json::Object(pairs) = &mut entry {
                            pairs.push(("insertText".into(), format!("{}: ", s.name()).into()));
                            pairs.push((
                                "command".into(),
                                obj([
                                    ("title", "".into()),
                                    ("command", "editor.action.triggerSuggest".into()),
                                ]),
                            ));
                        }
                        items.push(entry);
                    }
                }
            }
        }
        return Json::List(items);
    }
    // `:`, `,` and `<` only ask for help inside a tag; `if x:` wants none.
    if text::in_text_or_comment(&before) || before.ends_with([':', ',', '<']) {
        return Json::List(items);
    }

    // After `use `: the libraries there are.
    if before.trim_start().starts_with("use ") && !before.contains('"') {
        for module in rove_library::MODULES {
            items.push(item(module.name, kind::MODULE, module.about, ""));
        }
        for (name, _) in rove_library::STANDARD_LIBRARY {
            items.push(item(name, kind::MODULE, "standard library", ""));
        }
        for name in nearby_libraries(&doc.path) {
            items.push(item(&name, kind::MODULE, "library", ""));
        }
        return Json::List(items);
    }

    // After a dot: what's in a library, or methods.
    if let Some(target) = text::before_dot(&before) {
        let is_module = doc.libraries.contains_key(&target)
            && !doc.index.as_ref().is_some_and(|i| i.visible_at(line).iter().any(|d| d.name == target));
        if is_module {
            let library = &doc.libraries[&target];
            if let Some(module) = library.builtin {
                for f in module.functions {
                    items.push(item(f.name, kind::FUNCTION, &builtin_signature(f), &capital(f.about)));
                }
                for (name, value, about) in module.constants {
                    items.push(item(name, kind::CONSTANT, &value.to_string(), &capital(about)));
                }
            } else if let Some(index) = &library.index {
                for def in index.defs.iter().filter(|d| d.top) {
                    let (k, detail) = def_kind(def);
                    items.push(item(&def.name, k, &detail, &index.doc_comment(def.span.line)));
                }
            }
            return Json::List(items);
        }
        // The name of a `type` or a `dict`: what it can check.
        let library =
            target.split_once('.').and_then(|(library, _)| doc.libraries.get(library)?.index.as_ref());
        let is_type = |index: &Index| {
            let name = target.rsplit('.').next();
            index
                .defs
                .iter()
                .any(|d| d.top && Some(d.name.as_str()) == name && matches!(d.kind, DefKind::Type { .. }))
        };
        if library.or(doc.index.as_ref()).is_some_and(is_type) {
            let about = format!("{target}.from(value)");
            items.push(item(
                "from",
                kind::FUNCTION,
                &about,
                "ok(...) when a value from outside holds what it should, or err(why)",
            ));
            let about = format!("{target}.list_from(value)");
            items.push(item("list_from", kind::FUNCTION, &about, "the same for a whole list of them"));
            return Json::List(items);
        }
        // A value made from a type: its fields.
        if let Some(fields) = doc.index.as_ref().and_then(|i| type_fields_of(i, &target, line)) {
            for (name, kind_name) in fields {
                items.push(item(&name, kind::FIELD, &kind_name, ""));
            }
        }
        let mut seen = std::collections::HashSet::new();
        let methods: [&[Method]; 3] = [
            rove_library::catalog::LIST_METHODS,
            rove_library::catalog::TEXT_METHODS,
            rove_library::catalog::DICT_METHODS,
        ];
        for method in methods.iter().flat_map(|m| m.iter()) {
            if seen.insert(method.name) {
                let (on, about) = method_about(method.name).unwrap_or(("", ""));
                items.push(item(method.name, kind::METHOD, on, about));
            }
        }
        let (on, about) = method_about("length").unwrap();
        items.push(item("length", kind::PROPERTY, on, about));
        return Json::List(items);
    }

    // Anywhere else: names in reach, built-ins and keywords.
    if let Some(index) = &doc.index {
        for def in index.visible_at(line) {
            let (k, detail) = def_kind(def);
            items.push(item(&def.name, k, &detail, &index.doc_comment(def.span.line)));
        }
        for name in &index.uses {
            let about = doc.libraries.get(name).and_then(|l| l.builtin).map_or("library", |m| m.about);
            items.push(item(name, kind::MODULE, about, ""));
        }
    }
    // `spawn` and `await` are below, with the other words of the language.
    for b in rove_library::BUILTINS.iter().filter(|b| !["spawn", "await", "await first"].contains(&b.name)) {
        items.push(item(b.name, kind::FUNCTION, &builtin_signature(b), &describe_builtin(b)));
    }
    for word in rove_reader::token::KEYWORDS.iter().chain(&["test", "expect", "pretend", "needs", "promises", "spawn", "await"]) {
        items.push(item(word, kind::KEYWORD, "", keyword_about(word).unwrap_or("")));
    }
    Json::List(items)
}

fn def_kind(def: &Def) -> (usize, String) {
    match &def.kind {
        DefKind::Function { params, server, .. } => {
            let word = if *server { "server fn" } else { "fn" };
            (kind::FUNCTION, format!("{word} {}({})", def.name, params.join(", ")))
        }
        DefKind::CFunction { .. } => (kind::FUNCTION, "c fn".into()),
        DefKind::Type { dict: true, .. } => (kind::STRUCT, "dict".into()),
        DefKind::Type { .. } => (kind::STRUCT, "type".into()),
        DefKind::Value { can_change: true } => (kind::VARIABLE, "var".into()),
        DefKind::Value { can_change: false } => (kind::VARIABLE, "let".into()),
        DefKind::Param { function } => (kind::VARIABLE, format!("given to {function}")),
        DefKind::LoopValue => (kind::VARIABLE, "for".into()),
        DefKind::MatchValue => (kind::VARIABLE, "match".into()),
        DefKind::Section => (kind::FUNCTION, "section".into()),
        DefKind::Test => (kind::FUNCTION, "test".into()),
    }
}

/// The fields of `Player` when `name` was made like `let name = Player(...)`
/// or says it's one, like `name: Player`.
fn type_fields_of(index: &Index, name: &str, line: usize) -> Option<Vec<(String, String)>> {
    let def = index.visible_at(line).into_iter().find(|d| d.name == name)?;
    let type_name = match index.says.get(&def.span) {
        Some(kind) => kind.clone(),
        None => {
            let source = index.line(def.span.line);
            let (_, value) = source.split_once('=')?;
            value.trim().chars().take_while(|c| text::is_name_char(*c)).collect()
        }
    };
    let type_def = index.defs.iter().find(|d| d.top && d.name == type_name)?;
    match &type_def.kind {
        DefKind::Type { fields, .. } => Some(
            fields
                .iter()
                .map(|f| (f.name.text.clone(), f.kind.as_ref().map(|k| k.text.clone()).unwrap_or_default()))
                .collect(),
        ),
        _ => None,
    }
}

/// Libraries next to a file, or added to its project with `rove add`.
fn nearby_libraries(file: &Path) -> Vec<String> {
    let mut names = Vec::new();
    let folder = file.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if crate::compile::is_rove_file(&path) && path != file {
            names.push(crate::compile::stem(&path));
        }
    }
    for dir in folder.ancestors() {
        for entry in std::fs::read_dir(dir.join("rove_packages")).into_iter().flatten().flatten() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    names.dedup();
    names
}

// ------------------------------------------------------- signature help

pub fn signature_help(doc: &Document, line: usize, col: usize) -> Json {
    let lines = doc.lines();
    let current = lines.get(line - 1).copied().unwrap_or("");
    let before: String = current.chars().take(col - 1).collect();
    let Some((name, active)) = text::call_context(&before) else {
        return Json::Null;
    };
    let found: Option<(String, Vec<String>, String)> = match name.split_once('.') {
        Some((module, member)) => match doc.libraries.get(module) {
            Some(library) => match library.builtin {
                Some(m) => m.function(member).map(builtin_parts),
                None => {
                    library.top_def(member).and_then(|(i, d)| def_parts(i, d, &format!("{module}.{member}")))
                }
            },
            None => None,
        },
        None => {
            let local = doc
                .index
                .as_ref()
                .and_then(|i| i.visible_at(line).into_iter().find(|d| d.name == name).map(|d| (i, d)))
                .and_then(|(i, d)| def_parts(i, d, &name));
            local.or_else(|| rove_library::builtin(&name).map(builtin_parts))
        }
    };
    let Some((label, params, about)) = found else {
        return Json::Null;
    };
    let any_number = params.first().is_some_and(|p| p.starts_with('*'));
    let active = if any_number { 0 } else { active.min(params.len().saturating_sub(1)) };
    let parameters: Vec<Json> =
        params.iter().map(|p| obj([("label", p.trim_start_matches('*').into())])).collect();
    let signature = obj([
        ("label", label.into()),
        ("documentation", obj([("kind", "markdown".into()), ("value", about.into())])),
        ("parameters", parameters.into()),
    ]);
    obj([
        ("signatures", vec![signature].into()),
        ("activeSignature", 0.into()),
        ("activeParameter", active.into()),
    ])
}

fn builtin_parts(b: &'static Builtin) -> (String, Vec<String>, String) {
    let params: Vec<String> = b.params.iter().map(|p| p.trim_end_matches('?').to_string()).collect();
    (builtin_signature(b), params, capital(b.about))
}

fn def_parts(index: &Index, def: &Def, shown: &str) -> Option<(String, Vec<String>, String)> {
    let doc = index.doc_comment(def.span.line);
    match &def.kind {
        DefKind::Function { params, settings, .. } => {
            let mut label = format!("{shown}({})", params.join(", "));
            if !settings.is_empty() {
                let shown: Vec<String> = settings.iter().map(setting_decl_shown).collect();
                label.push_str(&format!(" <{}>", shown.join(", ")));
            }
            Some((label, params.clone(), doc))
        }
        DefKind::Type { dict: false, fields } => {
            let names: Vec<String> = fields.iter().map(|f| f.name.text.clone()).collect();
            Some((format!("{shown}({})", names.join(", ")), names, doc))
        }
        DefKind::CFunction { params, .. } => {
            let names: Vec<String> = params.iter().map(|(n, t)| format!("{n}: {t}")).collect();
            Some((format!("{shown}({})", names.join(", ")), names, doc))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------- outline

pub fn symbols(doc: &Document) -> Json {
    let Some(index) = &doc.index else {
        return Json::List(Vec::new());
    };
    let lines = doc.lines();
    let mut out = Vec::new();
    for def in &index.defs {
        // LSP's numbers: 12 function, 23 struct, 13 variable, 5 class...
        let kind: usize = match &def.kind {
            DefKind::Function { .. } | DefKind::CFunction { .. } => 12,
            DefKind::Type { .. } => 23,
            DefKind::Section => 3,
            DefKind::Test => 24,
            DefKind::Value { .. } if def.top => 13,
            _ => continue,
        };
        if !def.top && !matches!(def.kind, DefKind::Test) {
            continue;
        }
        let name = match def.kind {
            DefKind::Test => format!("test \"{}\"", def.name),
            DefKind::Section => format!("<{}>", def.name),
            _ => def.name.clone(),
        };
        let end_len = lines.get(def.end_line.wrapping_sub(1)).map_or(0, |l| l.chars().count());
        let whole = obj([
            ("start", text::position(&lines, def.span.line, 1)),
            ("end", text::position(&lines, def.end_line, end_len + 1)),
        ]);
        out.push(obj([
            ("name", name.into()),
            ("kind", kind.into()),
            ("range", whole),
            ("selectionRange", text::range(&lines, def.span.line, def.span.col, def.span.len)),
        ]));
    }
    Json::List(out)
}

// ------------------------------------------------------------------ files

/// `file:///home/me/hello.rv` for a path.
pub fn file_uri(path: &Path) -> String {
    let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let mut out = String::from("file://");
    let text = full.to_string_lossy().replace('\\', "/");
    if !text.starts_with('/') {
        out.push('/'); // C:/... on Windows
    }
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            b':' if out.len() <= 10 => out.push(':'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The path in a `file://` URI.
pub fn uri_path(uri: &str) -> PathBuf {
    let rest = uri.strip_prefix("file://").unwrap_or(uri);
    let bytes = rest.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(&rest[i + 1..i + 3], 16) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let text = String::from_utf8_lossy(&out).into_owned();
    // `/c:/Users/...` on Windows
    let text = match text.as_bytes() {
        [b'/', drive, b':', ..] if drive.is_ascii_alphabetic() && cfg!(windows) => text[1..].to_string(),
        _ => text,
    };
    PathBuf::from(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_report() {
        let report = "Error: a single = stores a value. To compare two values, use ==.\n  --> test.rv, line 2\n   |\n 2 | if age = 12:\n   |        ^ did you mean ==?\n\n  Fix: use ==\n       like this: if age == 12:";
        let p = read_report(report);
        assert_eq!(p.message, "a single = stores a value. To compare two values, use ==.");
        assert_eq!(p.file.as_deref(), Some("test.rv"));
        assert_eq!((p.line, p.col, p.len), (2, 8, 1));
        assert_eq!(p.pointer.as_deref(), Some("did you mean ==?"));
        assert_eq!(p.fix.as_deref(), Some("use ==\nlike this: if age == 12:"));
    }

    #[test]
    fn reads_a_report_without_a_place() {
        let p = read_report("Error: I can't find a file called \"x.rv\".");
        assert_eq!(p.message, "I can't find a file called \"x.rv\".");
        assert_eq!((p.file, p.line), (None, 1));
    }

    #[test]
    fn uris_and_paths() {
        assert_eq!(uri_path("file:///home/me/my%20code/a.rv"), PathBuf::from("/home/me/my code/a.rv"));
        assert_eq!(library_of("rove_packages/robot/robot.rv"), "robot");
        assert_eq!(library_of("cli.rv (standard library)"), "cli");
    }
}
