//! `rove add`: put a package into this project's rove_packages folder.
//!
//! ```text
//! rove add robot            a package that comes with Rove
//! rove add ../my_lib        a package folder (or one .rv file) on this computer
//! rove add robot --update   replace it with a fresh copy
//! rove add                  list the packages that come with Rove
//! ```

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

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
    let (name, from) = locate(what)?;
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
            copy_folder(&from, &partial)
        } else {
            // A single file keeps its own ending, .rv or .rove.
            let file = from.file_name().map(|f| f.to_os_string()).unwrap_or_default();
            fs::copy(&from, partial.join(file)).map(|_| ())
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
    // Packages that come with Rove and that this one uses come along too.
    for needed in rove_file_in(&to, &name).map(|f| packages_used(&f)).unwrap_or_default() {
        if !Path::new("rove_packages").join(&needed).exists() && available().iter().any(|(n, _)| *n == needed)
        {
            println!("{name} uses {needed}, so:");
            add(&[needed])?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The package's name and where to copy it from.
fn locate(what: &str) -> Result<(String, PathBuf), Failure> {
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
        return Ok((name, full));
    }
    if path.is_file() {
        if !crate::compile::is_rove_file(path) {
            return Err(Failure::Other(format!(
                "Error: {what} isn't a Rove file: they end in .rv or .rove."
            )));
        }
        let name = crate::compile::stem(path);
        return Ok((name, path.to_path_buf()));
    }
    if what.contains(['/', '\\']) || what.ends_with(".rv") || what.ends_with(".rove") {
        return Err(Failure::Other(format!("Error: I can't find {what}.")));
    }
    let available = available();
    if let Some((_, folder)) = available.iter().find(|(n, _)| n == what) {
        return Ok((what.to_string(), folder.clone()));
    }
    let hint = did_you_mean(what, available.iter().map(|(n, _)| n.as_str()))
        .map(|g| format!(" Did you mean \"{g}\"?"))
        .unwrap_or_default();
    let names: Vec<&str> = available.iter().map(|(n, _)| n.as_str()).collect();
    let list = if names.is_empty() { "none were found".to_string() } else { names.join(", ") };
    Err(Failure::Other(format!(
        "Error: there's no package called \"{what}\".{hint}\n\n  Packages that come with Rove: {list}"
    )))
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

/// The packages that come with Rove, by name.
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
    let packages = available();
    if packages.is_empty() {
        println!("No packages came with this copy of Rove. Add one from a folder with: rove add ../my_lib");
        return;
    }
    println!("Packages that come with Rove (add one with: rove add NAME)\n");
    for (name, folder) in packages {
        let file = rove_file_in(&folder, &name).unwrap_or_else(|| folder.join(format!("{name}.rv")));
        println!("  {name:<10} {}", about(&file));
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
