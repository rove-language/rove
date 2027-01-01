//! `rove add`: put a package into this project's rove_packages folder.
//!
//! ```text
//! rove add harbor           one of Rove's packages
//! rove add ../my_lib        a package folder (or one .rv file) on this computer
//! rove add harbor --update  replace it with a fresh copy
//! rove add                  list Rove's packages
//! ```
//!
//! Rove itself is only the language. Everything for one kind of program
//! (web apps, databases, robots) is a package, each in its own folder in
//! `packages/` of Rove's repository. install.sh puts them all in the
//! `packages` folder of ROVE_HOME, and `rove add NAME` copies from there,
//! without a network. When the package isn't there, it's downloaded with
//! git. ROVE_PACKAGES_URL sets where from, for a mirror with a repository
//! for each package.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use rove_reader::error::did_you_mean;

use crate::compile::rove_file_in;
use crate::compile::Failure;
use crate::load::packages_folder;

pub fn add(args: &[String]) -> Result<ExitCode, Failure> {
    let update = args.iter().any(|a| a == "--update");
    let Some(what) = args.iter().find(|a| *a != "--update") else {
        list();
        return Ok(ExitCode::SUCCESS);
    };
    let (name, from, downloaded) = locate(what)?;
    let result = add_from(what, &name, &from, update);
    if downloaded {
        let _ = fs::remove_dir_all(&from);
    }
    result
}

fn add_from(what: &str, name: &str, from: &Path, update: bool) -> Result<ExitCode, Failure> {
    let name = name.to_string();
    if !is_name(&name) {
        return Err(Failure::Other(format!(
            "Error: \"{name}\" can't be a library name. Use letters, digits and _, starting with a letter."
        )));
    }
    let to = Path::new("rove_packages").join(&name);
    let exists = to.exists();
    if exists && !update {
        return Err(Failure::Other(format!(
            "Error: {name} is already in {}.\n\n  \
             Fix: to replace it with a fresh copy (losing any changes made there), run: rove add {what} --update",
            to.display()
        )));
    }
    // Copy to a new folder first, so a failed copy leaves the old one alone.
    let partial = Path::new("rove_packages").join(format!(".partial-{name}-{}", std::process::id()));
    let copied = fs::create_dir_all(&partial).and_then(|_| {
        if from.is_dir() {
            copy_folder(from, &partial)
        } else {
            // A single file keeps its own ending, .rv or .rove.
            let file = from.file_name().map(|f| f.to_os_string()).unwrap_or_default();
            fs::copy(from, partial.join(file)).map(|_| ())
        }
    });
    if let Err(e) = copied {
        let _ = fs::remove_dir_all(&partial);
        return Err(io_failure(&to, e));
    }
    if exists {
        fs::remove_dir_all(&to).map_err(|e| io_failure(&to, e))?;
    }
    fs::rename(&partial, &to).map_err(|e| io_failure(&to, e))?;
    let verb = if exists { "Updated" } else { "Added" };
    println!("{verb} {name} in {}.\nUse it in a program with:  use {name}", to.display());
    if crate::new::add_to_guide(&name) {
        println!("AGENTS.md now has its guide, for AI tools.");
    }
    // Rove's packages that this one uses come along too.
    for needed in rove_file_in(&to, &name).map(|f| packages_used(&f)).unwrap_or_default() {
        if !Path::new("rove_packages").join(&needed).exists() && is_known(&needed) {
            println!("{name} uses {needed}, so:");
            let _ = add(&[needed])?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The package's name, where to copy it from, and whether that's a
/// download to throw away afterwards.
fn locate(what: &str) -> Result<(String, PathBuf, bool), Failure> {
    let path = Path::new(what);
    if path.is_dir() {
        let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let name = full.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if rove_file_in(&full, &name).is_none() {
            return Err(Failure::Other(format!(
                "Error: the folder {what} has no {name}.rv (or {name}.rove) in it.\n\n  \
                 Fix: a package folder is named after the package, and holds a .rv file with the same name."
            )));
        }
        return Ok((name, full, false));
    }
    if path.is_file() {
        if !crate::compile::is_rove_file(path) {
            return Err(Failure::Other(format!(
                "Error: {what} isn't a Rove file: they end in .rv or .rove."
            )));
        }
        let name = crate::compile::stem(path);
        return Ok((name, path.to_path_buf(), false));
    }
    if what.contains(['/', '\\']) || what.ends_with(".rv") || what.ends_with(".rove") || !is_name(what) {
        return Err(Failure::Other(format!("Error: I can't find {what}.")));
    }
    if let Some((_, folder)) = available().into_iter().find(|(n, _)| n == what) {
        return Ok((what.to_string(), folder, false));
    }
    if !is_known(what) {
        let names: Vec<&str> = PACKAGES.iter().map(|(n, _)| *n).collect();
        let hint = did_you_mean(what, names.iter().copied())
            .map(|g| format!(" Did you mean \"{g}\"?"))
            .unwrap_or_default();
        return Err(Failure::Other(format!(
            "Error: there's no package called \"{what}\".{hint}\n\n  Rove's packages: {}\n  \
             For a package of your own, give its folder: rove add ../{what}",
            names.join(", ")
        )));
    }
    Ok((what.to_string(), download(what)?, true))
}

/// Rove's packages, with what each is for.
const PACKAGES: &[(&str, &str)] = &[
    ("calendar", "days and dates: due dates, bookings, rotas and ages"),
    ("cellar", "keep data in a database file, with SQLite"),
    ("chart", "bar, line, pie and spark charts, drawn as SVG"),
    ("clockwork", "jobs that run by themselves: on a schedule, when files arrive, or when a service calls"),
    ("data", "numbers and tables: statistics, CSV files, grouping, lines of best fit and grids"),
    ("evals", "ask a model many questions, and get a score only when no answer is missing"),
    ("game", "3D games from one file, for the browser and as an app: physics, cars, people, roads, weather and sound"),
    ("grade", "score an AI's work, with graders that prove themselves first"),
    ("harbor", "web apps and sites: routes, pages, forms, sessions and live pages"),
    ("kit", "tabs, dialogs, toasts and more, for page apps"),
    ("llm", "small language models: train one on your own text, and let it write"),
    ("login", "accounts for harbor apps: sign up, sign in, roles and members-only pages"),
    ("mail", "send email: plain or styled, with files, and a practice box for tests"),
    ("markdown", "turn Markdown into HTML, safely"),
    ("money", "exact amounts of money: prices, tax, discounts and splitting a bill"),
    ("motion", "animation for page apps: tweens, springs, reveals and turning in 3D"),
    ("page", "web apps that run in the browser, built from plain values"),
    ("pay", "take payments in a harbor app, with Stripe or Razorpay"),
    ("photo", "smaller copies of pictures, the right way up and without where they were taken"),
    ("robot", "building blocks for robot programs"),
    ("robot_sim", "a simulated 2D robot to try robot programs on"),
    ("secrets", "keep passwords safely, and sign messages"),
    ("shape", "check that data has the shape you expect, with clear messages"),
    ("talk", "ask AI models: answers word by word, pictures, and functions of yours a model may call"),
    ("tensor", "fast number arrays that can learn: what neural networks are made of"),
    ("web", "websites from folders of Markdown, with a sidebar and search (more of the web joins it next)"),
    ("wire", "ask servers for data from the browser, and WebSockets"),
];

pub fn is_known(name: &str) -> bool {
    PACKAGES.iter().any(|(n, _)| *n == name) || available().iter().any(|(n, _)| n == name)
}

/// Rove's own repository, which has every package in `packages/`.
const ROVE: &str = "https://github.com/rove-language/rove";

/// A mirror to download packages from, with a repository for each.
fn mirror() -> Option<String> {
    env::var("ROVE_PACKAGES_URL").ok().filter(|u| !u.is_empty())
}

/// Download a package into a new folder, with git: its own repository from
/// a mirror, or its folder out of Rove's.
fn download(name: &str) -> Result<PathBuf, Failure> {
    let url = match mirror() {
        Some(mirror) => format!("{}/{name}", mirror.trim_end_matches('/')),
        None => ROVE.to_string(),
    };
    let into = env::temp_dir().join(format!("rove-add-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&into);
    println!("Getting {name} from {url}...");
    let ran = Command::new("git")
        .args(["clone", "--quiet", "--depth", "1", &url])
        .arg(&into)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match ran {
        Ok(status) if status.success() => {}
        Ok(_) => {
            let _ = fs::remove_dir_all(&into);
            return Err(Failure::Other(format!(
                "Error: I couldn't download {name} from {url}.\n\n  \
                 Fix: check that this computer is online. Or, with a copy of the package \
                 folder, add it from there: rove add path/to/{name}"
            )));
        }
        Err(_) => {
            return Err(Failure::Other(format!(
                "Error: downloading {name} needs git, and I can't find it.\n\n  \
                 Fix: install git (git-scm.com), or download {url} yourself and run: rove add path/to/{name}"
            )));
        }
    }
    if mirror().is_none() {
        // Keep only the package's own folder.
        let all = into.with_extension("all");
        let _ = fs::remove_dir_all(&all);
        let moved = fs::rename(&into, &all).and_then(|_| fs::rename(all.join("packages").join(name), &into));
        let _ = fs::remove_dir_all(&all);
        if moved.is_err() {
            return Err(Failure::Other(format!("Error: {url} has no packages/{name} in it.")));
        }
    }
    if rove_file_in(&into, name).is_none() {
        let _ = fs::remove_dir_all(&into);
        return Err(Failure::Other(format!(
            "Error: {url} has no {name}.rv in it, so it isn't a Rove package."
        )));
    }
    Ok(into)
}

/// The libraries a package's main file uses, by name.
fn packages_used(file: &Path) -> Vec<String> {
    let text = fs::read_to_string(file).unwrap_or_default();
    text.lines()
        .filter_map(|l| l.strip_prefix("use "))
        .map(|rest| rest.trim().to_string())
        .filter(|name| is_name(name) && name != "c")
        .collect()
}

/// Packages kept on this computer (in ROVE_HOME/packages), by name.
fn available() -> Vec<(String, PathBuf)> {
    let Some(folder) = packages_folder() else { return Vec::new() };
    let Ok(entries) = fs::read_dir(&folder) else { return Vec::new() };
    let mut out: Vec<(String, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter_map(|p| {
            let name = p.file_name()?.to_string_lossy().into_owned();
            rove_file_in(&p, &name).is_some().then_some((name, p))
        })
        .collect();
    out.sort();
    out
}

fn list() {
    println!("Rove's packages (add one with: rove add NAME)\n");
    for (name, about) in PACKAGES {
        println!("  {name:<10} {about}");
    }
    let mine: Vec<(String, PathBuf)> =
        available().into_iter().filter(|(n, _)| !PACKAGES.iter().any(|(p, _)| p == n)).collect();
    if !mine.is_empty() {
        println!("\nOn this computer:\n");
        for (name, folder) in mine {
            let file = rove_file_in(&folder, &name).unwrap_or_else(|| folder.join(format!("{name}.rv")));
            println!("  {name:<10} {}", about(&file));
        }
    }
    match mirror() {
        Some(mirror) => println!("\nEach is at {mirror}/NAME."),
        None => println!("\nEach is a folder in {ROVE}/tree/main/packages."),
    }
}

/// The first comment line of a package's main file.
fn about(file: &Path) -> String {
    let text = fs::read_to_string(file).unwrap_or_default();
    text.lines()
        .map(str::trim)
        .find_map(|l| l.strip_prefix('#'))
        .map(|l| l.trim().to_string())
        .unwrap_or_default()
}

/// Copy the files and folders inside `from` into `to`. Links are skipped,
/// so a copy never leaves the package or goes round in a loop.
fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') || name == "rove_packages" || name == "target" {
            continue;
        }
        let kind = fs::symlink_metadata(&path)?.file_type();
        if kind.is_symlink() {
            eprintln!("Note: skipped {}, because it's a link.", path.display());
        } else if kind.is_dir() {
            fs::create_dir(to.join(&name))?;
            copy_folder(&path, &to.join(&name))?;
        } else if kind.is_file() {
            fs::copy(&path, to.join(&name))?;
        }
    }
    Ok(())
}

fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn io_failure(path: &Path, e: io::Error) -> Failure {
    Failure::Other(format!("Error: couldn't write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::PACKAGES;

    /// The compiler written in Rove keeps its own list of the names, for
    /// its Fix: lines. A package added to one list must be in the other.
    #[test]
    fn both_compilers_know_the_same_packages() {
        let names: Vec<String> = PACKAGES.iter().map(|(name, _)| format!("\"{name}\"")).collect();
        let line = format!("let PACKAGES = [{}]", names.join(", "));
        let load = include_str!("../../selfhost/load.rv");
        assert!(load.lines().any(|l| l == line), "selfhost/load.rv should have the line:\n{line}");
    }
}
