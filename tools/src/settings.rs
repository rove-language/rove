//! `rove settings`: every built-in and its settings, without a manual.

use std::process::ExitCode;

use rove_library::catalog::MODULES;
use rove_library::{SettingSpec, BUILTINS, FORMAT_SETTINGS};
use rove_reader::error::did_you_mean;

pub fn show(name: Option<&str>) -> ExitCode {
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

    let (title, settings, tip): (String, &[SettingSpec], Option<&str>) = if name == "text" {
        (
            "Settings for values inside { } in text".into(),
            FORMAT_SETTINGS,
            Some("print(\"Average: {avg <digits: 1>}\") shows one digit after the point."),
        )
    } else if let Some(b) = rove_library::builtin(name) {
        (format!("Settings for {name}()"), b.settings, b.tip)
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

    println!("{title}");
    if settings.is_empty() {
        println!("  (none: it always works the same way)");
    }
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
