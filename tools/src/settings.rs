//! `rove settings`: every built-in and its settings, without a manual.

use std::process::ExitCode;

/// The pages of the docs that say what each built-in and each action does.
const BUILT_INS: &str = include_str!("../../docs/library/builtins.md");
const ACTIONS: &str = include_str!("../../docs/library/types.md");

use rove_library::catalog::MODULES;
use rove_library::{SettingSpec, BUILTINS, FORMAT_SETTINGS};
use rove_reader::error::did_you_mean;

/// `rove settings`, or about each of these names.
pub fn show(names: &[String]) -> ExitCode {
    let mut code = ExitCode::SUCCESS;
    for (i, name) in names.iter().enumerate() {
        if i > 0 {
            println!();
        }
        // text(...), .split and "sort()" are all fine ways to ask.
        let name = name.trim_start_matches('.').split('(').next().unwrap_or_default();
        if show_one(Some(name)) != ExitCode::SUCCESS {
            code = ExitCode::FAILURE;
        }
    }
    if names.is_empty() { show_one(None) } else { code }
}

/// What the docs say about a built-in, from under its ### `name(...)` title:
/// how to call it, and the words up to the table or the example.
fn about(name: &str) -> Option<(String, String)> {
    let call = format!("`{name}(");
    let at = BUILT_INS.match_indices("\n### ").map(|(at, _)| at + 1).find(|at| {
        BUILT_INS[*at..].lines().next().is_some_and(|title| title.contains(&call))
    })?;
    let mut lines = BUILT_INS[at..].lines();
    let title = lines.next()?.split('`').find(|part| part.starts_with(&call[1..]))?.to_string();
    let words: Vec<String> = lines
        .skip_while(|l| l.is_empty())
        .take_while(|l| !(l.starts_with('#') || l.starts_with('|') || l.starts_with("```")))
        .map(plain)
        .collect();
    Some((title, words.join("\n  ").trim_end().to_string()))
}

/// Words from the docs without their marks.
fn plain(text: &str) -> String {
    // [text](page.md) is only its text.
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        let (Some(open), Some(close)) = (rest[..at].rfind('['), rest[at..].find(')')) else { break };
        out += &rest[..open];
        out += &rest[open + 1..at];
        rest = &rest[at + close + 1..];
    }
    out += rest;
    let mut in_code = false;
    out.chars()
        .filter(|c| {
            in_code ^= *c == '`';
            *c != '`' && (in_code || *c != '*')
        })
        .collect()
}

/// The actions with this name, as text, lists and dictionaries have them.
fn actions(name: &str) -> Vec<String> {
    let call = format!(".{name}(");
    let length = name == "length";
    ACTIONS
        .lines()
        .filter(|l| l.starts_with("| `") && (l.contains(&call) || length && l.contains(".length` |")))
        .filter_map(|l| {
            let (_, row) = l.split_once("| ")?;
            let (calls, about) = row.trim_end_matches([' ', '|']).split_once(" | ")?;
            Some(format!("{}: {}", plain(calls), plain(about)))
        })
        .collect()
}

fn show_one(name: Option<&str>) -> ExitCode {
    let Some(name) = name else {
        println!("Built-in functions (try: rove settings sort)\n");
        for b in BUILTINS.iter().filter(|b| b.name != "await first") {
            let names: Vec<&str> = b.settings.iter().map(|s| s.name).collect();
            let extra = if names.is_empty() { String::new() } else { format!("  <{}>", names.join(", ")) };
            println!("  {:<9} {}{extra}", b.name, b.about);
        }
        let names: Vec<&str> = FORMAT_SETTINGS.iter().map(|s| s.name).collect();
        println!("\n  {:<9} formatting inside {{ }} in text  <{}>", "text", names.join(", "));
        println!("\nBuilt-in libraries, for use (try: rove settings files)\n");
        for m in MODULES {
            println!("  {:<9} {}", m.name, m.about);
        }
        println!("\nThe standard library, written in Rove\n");
        for (lib, about) in [
            ("process", "run other programs, give them input, read what they print"),
            ("cli", "colors, styled text, tables, boxes and progress bars"),
            ("compare", "expected against actual, with the lines that differ"),
        ] {
            println!("  {lib:<9} {about}");
        }
        return ExitCode::SUCCESS;
    };

    // A built-in library: what's in it.
    if let Some(m) = rove_library::builtin_module(name) {
        println!("The {} library: {}\n\n  use {}\n", m.name, m.about, m.name);
        let shown: Vec<String> =
            m.functions.iter().map(|f| format!("{}.{}({})", m.name, f.name, f.param_names())).collect();
        let width = shown.iter().map(|s| s.len()).max().unwrap_or(0);
        for (f, call) in m.functions.iter().zip(&shown) {
            println!("  {call:<width$}   {}", f.about);
        }
        for (constant, _, about) in m.constants {
            println!("  {:<width$}   {about}", format!("{}.{constant}", m.name));
        }
        return ExitCode::SUCCESS;
    }

    // A standard library written in Rove: its functions and the comment
    // above each one.
    if let Some(text) = rove_library::standard_library(name) {
        println!("The {name} library (standard library, written in Rove)\n\n  use {name}\n");
        let lines: Vec<&str> = text.lines().collect();
        if let Ok(program) = rove_reader::read(text) {
            for stmt in &program.statements {
                if let rove_reader::ast::StmtKind::Function(f) = &stmt.kind {
                    let params: Vec<String> = f
                        .params
                        .iter()
                        .map(|p| match &p.default {
                            Some(d) => format!("{} = {}", p.name.text, rove_reader::show::show_expr(d)),
                            None => p.name.text.clone(),
                        })
                        .collect();
                    // The comment lines just above the function.
                    let mut about = Vec::new();
                    let mut at = stmt.span.line.saturating_sub(1);
                    while at > 0 && lines[at - 1].starts_with('#') {
                        about.insert(0, lines[at - 1].trim_start_matches('#').trim());
                        at -= 1;
                    }
                    if about.is_empty() {
                        continue; // a helper, not meant to be called from outside
                    }
                    println!("  {name}.{}({})", f.name.text, params.join(", "));
                    println!("      {}", about.join(" "));
                }
            }
        }
        return ExitCode::SUCCESS;
    }

    // One function of a library, like math.floor.
    if let Some((library, function)) = name.split_once('.') {
        if let Some(f) = rove_library::builtin_module(library).and_then(|m| m.functions.iter().find(|f| f.name == function)) {
            println!("{library}.{}({}): {}  (after: use {library})", f.name, f.param_names(), f.about);
            return show_settings(f.settings, f.tip);
        }
    }

    // A package, or one thing in it, like game.walk: this project's, or else
    // the one the installer brought, which can be read before it's added.
    let (package, part) = name.split_once('.').map_or((name, None), |(package, part)| (package, Some(part)));
    if rove_library::builtin(name).is_none() && actions(name).is_empty() {
        let here = crate::load::find(package, std::path::Path::new("main.rv"));
        let added = here.is_some();
        let kept = || crate::load::packages_folder().map(|folder| folder.join(package).join(format!("{package}.rv")));
        if let Some(source) = here.or_else(kept).and_then(|file| std::fs::read_to_string(file).ok()) {
            let code = show_package(package, part, &source);
            if !added {
                println!("\n{package} isn't in this project yet: rove add {package}");
            }
            return code;
        }
    }

    let found = actions(name);
    for line in &found {
        println!("{line}");
    }
    if let Some((call, words)) = about(name) {
        println!("{call}\n  {words}");
    } else if !found.is_empty() {
        return ExitCode::SUCCESS;
    } else if let Some(b) = rove_library::builtin(name) {
        println!("{name}\n  {}", b.about);
    }

    let (settings, tip): (&[SettingSpec], Option<&str>) = if name == "text" {
        println!("Values inside {{ }} in text");
        (
            FORMAT_SETTINGS,
            Some("print(\"Average: {avg <digits: 1>}\") shows one digit after the point."),
        )
    } else if let Some(b) = rove_library::builtin(name) {
        (b.settings, b.tip)
    } else {
        let options = BUILTINS
            .iter()
            .map(|b| b.name)
            .chain(MODULES.iter().map(|m| m.name))
            .chain(rove_library::STANDARD_LIBRARY.iter().map(|(n, _)| *n))
            .chain(["text"]);
        let hint = did_you_mean(name, options).map(|g| format!(" Did you mean \"{g}\"?")).unwrap_or_default();
        eprintln!("Error: there's no built-in called \"{name}\".{hint}");
        return ExitCode::FAILURE;
    };

    show_settings(settings, tip)
}

/// Something in a package for others to use: how to call it, and the
/// comment above it.
struct Part {
    name: String,
    call: String,
    about: String,
    helper: bool,
}

/// The functions and the types, each with its fields. A function without a
/// comment above it is mostly a helper, so it's only shown when asked for.
fn parts_of(source: &str) -> Vec<Part> {
    let lines: Vec<&str> = source.lines().collect();
    let mut parts = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let (kind, rest) = match line.split_once(' ') {
            Some((kind @ ("fn" | "type"), rest)) => (kind, rest),
            _ => continue,
        };
        let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let mut about: Vec<&str> = lines[..i]
            .iter()
            .rev()
            .take_while(|l| l.starts_with('#') && !l.starts_with("# ---"))
            .map(|l| l.trim_start_matches('#').trim())
            .collect();
        about.reverse();
        let call = if kind == "fn" {
            header(rest).to_string()
        } else {
            let fields: Vec<&str> = lines[i + 1..].iter().take_while(|l| l.starts_with("    ") || l.is_empty()).copied().collect();
            format!("{}\n{}", rest.trim_end_matches(':'), fields.join("\n").trim_end())
        };
        parts.push(Part { name, call, helper: kind == "fn" && about.is_empty(), about: about.join(" ") });
    }
    parts
}

/// `walk(thing, dt) <speed: number = 3>` from `walk(thing, dt) <speed: number = 3>:`
/// or from a function that is one line.
fn header(line: &str) -> &str {
    let (mut deep, mut quoted, mut last) = (0i32, false, ' ');
    for (at, c) in line.char_indices() {
        match c {
            '"' if last != '\\' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' | '{' | '<' => deep += 1,
            ')' | ']' | '}' | '>' => {
                deep -= 1;
                if deep == 0 && !line[at + 1..].starts_with(" <") {
                    return &line[..=at];
                }
            }
            _ => {}
        }
        last = c;
    }
    line.trim_end_matches(':')
}

fn show_package(package: &str, part: Option<&str>, source: &str) -> ExitCode {
    let parts = parts_of(source);
    let brief = |p: &Part| {
        let first = p.about.split_once(". ").map_or(p.about.as_str(), |(first, _)| first).trim_end_matches('.');
        let call = p.call.lines().next().unwrap_or_default();
        // Only the names of the settings: one line for each.
        let call = match call.split_once(" <") {
            Some((call, settings)) => format!("{call} <{}>", setting_names(settings).join(", ")),
            None => call.to_string(),
        };
        println!("  {package}.{call}{}", if first.is_empty() { String::new() } else { format!("   {first}") });
    };
    let Some(part) = part else {
        println!("The {package} package. All about one of these: rove settings {package}.NAME\n\n  use {package}\n");
        parts.iter().filter(|p| !p.helper).for_each(brief);
        return ExitCode::SUCCESS;
    };
    if let Some(p) = parts.iter().find(|p| p.name == part) {
        println!("{package}.{}", p.call);
        if !p.about.is_empty() {
            println!("  {}", p.about);
        }
        return ExitCode::SUCCESS;
    }
    let word = part.to_lowercase();
    let near: Vec<&Part> = parts.iter().filter(|p| p.name.contains(&word) && !p.helper || p.about.to_lowercase().contains(&word)).collect();
    if near.is_empty() {
        let hint = did_you_mean(part, parts.iter().map(|p| p.name.as_str())).map(|g| format!(" Did you mean \"{package}.{g}\"?")).unwrap_or_default();
        eprintln!("Error: {package} has nothing called \"{part}\", and nothing about it.{hint}\n\n  Fix: rove settings {package} lists what it has.");
        return ExitCode::FAILURE;
    }
    println!("{package} has nothing called \"{part}\", but these are about it:\n");
    near.into_iter().for_each(brief);
    ExitCode::SUCCESS
}

/// `speed` and `run` from `speed: number = 3, run: yes | no = no>`.
fn setting_names(settings: &str) -> Vec<&str> {
    let (mut names, mut start, mut quoted) = (Vec::new(), 0, false);
    for (at, c) in settings.char_indices() {
        quoted ^= c == '"';
        if !quoted && (c == ',' || c == '>') {
            names.push(settings[start..at].split(':').next().unwrap_or_default().trim());
            start = at + 1;
        }
    }
    names
}

fn show_settings(settings: &[SettingSpec], tip: Option<&str>) -> ExitCode {
    let w1 = settings.iter().map(|s| s.name.len()).max().unwrap_or(0);
    let w2 = settings.iter().map(|s| s.options_shown().len()).max().unwrap_or(0);
    for s in settings {
        println!("  {:<w1$}   {:<w2$}   default: {}", s.name, s.options_shown(), s.default_shown());
        println!("  {:<w1$}   {}", "", s.about);
    }
    if let Some(tip) = tip {
        println!("\n  Tip: {tip}");
    }
    ExitCode::SUCCESS
}
