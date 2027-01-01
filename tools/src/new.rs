//! `rove new NAME`: a folder to start a project in, with a small program,
//! a test for it, and the guide that AI tools read before writing Rove.
//!
//! ```text
//! my_app/
//!   main.rv      the program
//!   AGENTS.md    how to work on it, and Rove's rules, for AI tools
//!   CLAUDE.md    the same, under the name Claude Code looks for
//! ```

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use crate::compile::Failure;

const MAIN: &str = r#"# Run me with:  rove run main.rv
# Test me with: rove test main.rv

fn greet(name):
    if name.trim() == "":
        return err("I need a name to greet")
    return ok("Hello, {name.trim()}!")

match greet("world"):
    ok(words) => print(words)
    err(why) => print("Sorry: {why}.")

test "greeting somebody":
    expect greet(" Ada ") == ok("Hello, Ada!")

test "a missing name is a failure":
    expect greet("  ") == err("I need a name to greet")
"#;

const HOW_TO_WORK: &str = "# Working on this project

This project is written in Rove: it reads like Python, is checked before it
runs, and differs in the ways below. The program is `main.rv`.

1. Write a function with what it `needs` and what it `promises` about `result`
   in its first lines, wherever there is something to say: a price that's never
   below 0, as many lines as it was given, shares that add up to the bill.
2. Give it a test with a real example, and a `test \"...\" for any` about what is
   true for every value. Rove then looks for values that break them.
3. Run `rove check --fix`. It puts right what has only one meaning, and lists
   every other mistake in the project at once, each with how to fix it.
4. Run `rove test`, then `rove run main.rv`, and read what they print.

- Everything you need for a plain program is in this file. For more, ask for
  several things at once: `rove settings round find_all files`.
- Don't silence a failure to get past the checker. `let _ = ...` is only
  for a failure that really doesn't matter; say why in a comment.
- `rove add` lists the packages there are, and `rove add NAME` also puts that
  package's guide, or where it is, at the end of this file.

";

/// Rove in one page, for AI tools. The docs site serves the same file.
const GUIDE: &str = include_str!("../../docs/llms.txt");

/// The guide's parts, each from its `## ` line on. What comes before the
/// first is a part too.
fn parts() -> impl Iterator<Item = &'static str> {
    let mut rest = GUIDE;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest[1..].find("\n## ").map_or(rest.len(), |at| at + 2);
        let (part, after) = rest.split_at(end);
        rest = after;
        Some(part)
    })
}

/// The package a part is about, in its `## Web servers: the `harbor` package`.
/// Without one, it's about the language.
fn is_about(part: &str, package: &str) -> bool {
    let title = part.lines().next().unwrap_or_default();
    title.contains(&format!("`{package}`")) || package == "page" && title.contains("the `js` library")
}

fn is_language(part: &str) -> bool {
    let title = part.lines().next().unwrap_or_default();
    !(title.ends_with("package") || title.ends_with("packages") || is_about(part, "page"))
}

/// An agent reads AGENTS.md again in every conversation, so it starts with
/// the language alone, and `rove add` brings what's about a package. Gives
/// back whether there was something to add.
pub fn add_to_guide(package: &str) -> bool {
    let path = Path::new("AGENTS.md");
    let Ok(mut text) = fs::read_to_string(path) else { return false };
    // Only to a file that `rove new` wrote.
    if !text.starts_with(HOW_TO_WORK.lines().next().unwrap_or_default()) {
        return false;
    }
    let parts: Vec<String> = parts()
        .filter(|part| !is_language(part) && is_about(part, package))
        .map(String::from)
        .collect();
    let parts = if parts.is_empty() { where_to_read(package).into_iter().collect() } else { parts };
    let new: Vec<&String> =
        parts.iter().filter(|part| !text.contains(part.lines().next().unwrap_or_default())).collect();
    for part in &new {
        text = format!("{}\n\n{}", text.trim_end(), part.trim_end()) + "\n";
    }
    !new.is_empty() && fs::write(path, text).is_ok()
}

/// For a package without a part: which of its pages to read.
fn where_to_read(package: &str) -> Option<String> {
    let folder = format!("rove_packages/{package}");
    let page = ["AI-GUIDE.md", "README.md"].into_iter().find(|page| Path::new(&folder).join(page).is_file())?;
    Some(format!("## The `{package}` package\n\nRead `{folder}/{page}` before using it.\n"))
}

const CLAUDE: &str = "@AGENTS.md\n";

pub fn new(args: &[String]) -> Result<ExitCode, Failure> {
    let Some(name) = args.first() else {
        return Err(Failure::Other("Error: tell me what to call it, like: rove new my_app".into()));
    };
    if name.trim().is_empty() {
        return Err(Failure::Other("Error: tell me what to call it, like: rove new my_app".into()));
    }
    if name.starts_with('-') {
        return Err(Failure::Other(format!("Error: I don't know {name}. Use it like: rove new my_app")));
    }
    let folder = Path::new(name);
    let couldnt = |what: &Path, e: std::io::Error| {
        Failure::Other(format!("Error: couldn't make {}: {e}", what.display()))
    };
    // An empty folder, or one with only hidden files (a new git
    // repository), is fine: nothing in it can be overwritten.
    if folder.exists() {
        let in_the_way = !folder.is_dir()
            || fs::read_dir(folder)
                .map_err(|e| couldnt(folder, e))?
                .flatten()
                .any(|entry| !entry.file_name().to_string_lossy().starts_with('.'));
        if in_the_way {
            return Err(Failure::Other(format!(
                "Error: {name} is already there, with things in it.\n\n  Fix: pick another name, or an empty folder."
            )));
        }
    }
    fs::create_dir_all(folder).map_err(|e| couldnt(folder, e))?;
    let guide: String = parts().filter(|part| part.starts_with("## ") && is_language(part)).collect();
    let agents = format!("{HOW_TO_WORK}{guide}");
    for (file, content) in [("main.rv", MAIN), ("AGENTS.md", &agents), ("CLAUDE.md", CLAUDE)] {
        let path = folder.join(file);
        // create_new: never write over a file, even one that just appeared.
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .and_then(|mut f| f.write_all(content.as_bytes()))
            .map_err(|e| couldnt(&path, e))?;
    }
    println!("Made {name}:");
    println!("  main.rv      a small program, with tests");
    println!("  AGENTS.md    Rove in one page, for AI tools (CLAUDE.md points to it)");
    println!();
    println!("Next:");
    if name != "." {
        println!("  cd {name}");
    }
    println!("  rove run main.rv");
    println!("  rove test");
    Ok(ExitCode::SUCCESS)
}
