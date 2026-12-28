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

This project is written in Rove. The program is `main.rv`.

- After every change, run `rove check`. It lists every mistake in the project
  at once, and each says how to fix it. Fix them all before running.
- Then run `rove test`. Give each new function a test with `expect` lines.
- Don't silence a failure to get past the checker. `let _ = ...` is only
  for a failure that really doesn't matter; say why in a comment.
- `rove run main.rv` runs it. `rove add` lists the packages there are.

The rest of this file is Rove in one page: read it before writing Rove.

";

/// Rove in one page, for AI tools. The docs site serves the same file.
const GUIDE: &str = include_str!("../../docs/llms.txt");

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
    let agents = format!("{HOW_TO_WORK}{GUIDE}");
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
