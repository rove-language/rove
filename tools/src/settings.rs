//! `rove settings`: every built-in and its settings, without a manual.

use std::process::ExitCode;

use rove_library::{SettingSpec, BUILTINS, FORMAT_SETTINGS};
use rove_reader::error::did_you_mean;

pub fn show(name: Option<&str>) -> ExitCode {
    let Some(name) = name else {
        println!("Built-in functions (try: rove settings sort)\n");
        for b in BUILTINS {
            let names: Vec<&str> = b.settings.iter().map(|s| s.name).collect();
            let extra = if names.is_empty() { String::new() } else { format!("  <{}>", names.join(", ")) };
            println!("  {:<9} {}{extra}", b.name, b.about);
        }
        let names: Vec<&str> = FORMAT_SETTINGS.iter().map(|s| s.name).collect();
        println!("\n  {:<9} formatting inside {{ }} in text  <{}>", "text", names.join(", "));
        return ExitCode::SUCCESS;
    };

    let (title, settings, tip): (String, &[SettingSpec], Option<&str>) = if name == "text" {
        (
            "Settings for values inside { } in text".into(),
            FORMAT_SETTINGS,
            Some("print(\"Average: {avg <digits: 1>}\") shows one digit after the point."),
        )
    } else if let Some(b) = rove_library::builtin(name) {
        (format!("Settings for {name}()"), b.settings, b.tip)
    } else {
        let options = BUILTINS.iter().map(|b| b.name).chain(["text"]);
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
