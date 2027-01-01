//! `rove check`: look for mistakes without running anything, in one file or
//! in every Rove file of a project.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use crate::compile::{self, Failure, Mistake};
use crate::lsp::json::{obj, Json};

/// What checking found: mistakes, which stop a program from being built,
/// and notes, which don't.
#[derive(Default)]
struct Found {
    mistakes: Vec<Mistake>,
    notes: Vec<Mistake>,
    /// Functions sure to keep their promises for every whole number and list.
    proved: Vec<rove_checker::Proof>,
    /// What went wrong outside the programs, like a file that isn't there.
    others: Vec<String>,
}

pub fn check(args: &[String]) -> Result<ExitCode, Failure> {
    let json = args.iter().any(|a| a == "--json");
    let paths: Vec<PathBuf> = args.iter().filter(|a| *a != "--json").map(PathBuf::from).collect();
    let one = if let [path] = &paths[..] { !path.is_dir() } else { false };
    let files = if one { paths } else { files_in(&paths)? };
    let mut found = Found::default();
    for looked in look_at_all(&files, one) {
        found.keep(looked);
    }
    if json {
        found.print_json();
    } else {
        found.print(&files, one);
    }
    Ok(if found.is_fine() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// The files that were named, and every Rove file in the folders that
/// were, or in this one.
fn files_in(paths: &[PathBuf]) -> Result<Vec<PathBuf>, Failure> {
    let mut files = Vec::new();
    for path in paths {
        let path = if path == Path::new(".") { Path::new("") } else { path };
        if path.is_dir() || path.as_os_str().is_empty() {
            collect(path, &mut files)
        } else {
            files.push(path.to_path_buf())
        }
    }
    if paths.is_empty() {
        collect(Path::new(""), &mut files);
    }
    if files.is_empty() {
        let folder = paths.first().map_or("this folder".to_string(), |p| p.display().to_string());
        return Err(Failure::Other(format!("Error: there are no Rove files in {folder}.")));
    }
    Ok(files)
}

/// Every Rove file in a folder and the folders inside it, in order. Packages
/// are somebody else's to check.
fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    let here = if folder.as_os_str().is_empty() { Path::new(".") } else { folder };
    let mut names: Vec<_> =
        fs::read_dir(here).into_iter().flatten().filter_map(|e| Some(e.ok()?.file_name())).collect();
    names.sort();
    for name in names {
        let path = folder.join(&name);
        let name = name.to_string_lossy();
        if path.is_dir() {
            if !name.starts_with('.') && name != "target" && name != "rove_packages" {
                collect(&path, files);
            }
        } else if compile::is_rove_file(&path) {
            files.push(path);
        }
    }
}

/// What a proof is about.
pub fn given_words(lists: bool) -> &'static str {
    if lists {
        "whole numbers and lists"
    } else {
        "whole numbers"
    }
}

/// The functions whose promises need no trying out, the first few by name.
fn proved_line(proved: &[rove_checker::Proof]) -> Option<String> {
    const SHOWN: usize = 6;
    let names: Vec<&str> = proved.iter().map(|p| p.name.as_str()).collect();
    let given = given_words(proved.iter().any(|p| p.lists));
    let (last, rest) = names.split_last()?;
    if rest.is_empty() {
        return Some(format!("{last} keeps its promises, whatever {given} it's given."));
    }
    let list = if names.len() > SHOWN {
        format!("{} and {} more", names[..SHOWN - 1].join(", "), names.len() - SHOWN + 1)
    } else {
        format!("{} and {last}", rest.join(", "))
    };
    Some(format!("{list} keep their promises, whatever {given} they're given."))
}

/// The same for tests for any values.
fn passes_line(tests: &[rove_checker::Proof]) -> Option<String> {
    let given = given_words(tests.iter().any(|p| p.lists));
    match tests {
        [] => None,
        [one] => Some(format!("The test {} passes, whatever {given} it's given.", one.name)),
        _ => Some(format!("{} tests pass, whatever {given} they're given.", tests.len())),
    }
}

type Looked = Result<compile::Looked, Failure>;

/// Checks the files side by side, and gives back what was found in order.
fn look_at_all(files: &[PathBuf], one: bool) -> Vec<Looked> {
    const STACK: usize = 64 * 1024 * 1024;
    let workers = std::thread::available_parallelism().map_or(1, usize::from).min(files.len());
    if workers < 2 {
        return files.iter().map(|file| look_at(file, one)).collect();
    }
    let next = AtomicUsize::new(0);
    let done = Mutex::new(BTreeMap::new());
    let work = || loop {
        let at = next.fetch_add(1, Ordering::Relaxed);
        let Some(file) = files.get(at) else { break };
        let looked = look_at(file, one);
        done.lock().unwrap_or_else(PoisonError::into_inner).insert(at, looked);
    };
    std::thread::scope(|scope| {
        for _ in 1..workers {
            // Without another thread, this one does it all.
            let _ = std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, work);
        }
        work();
    });
    done.into_inner().unwrap_or_else(PoisonError::into_inner).into_values().collect()
}

fn look_at(path: &Path, one: bool) -> Looked {
    let mut source = compile::load(path)?;
    if !one {
        source.filename = path.display().to_string();
    }
    compile::notes(&source)
}

impl Found {
    fn keep(&mut self, looked: Looked) {
        match looked {
            Ok(found) => {
                found.notes.into_iter().for_each(|note| add(&mut self.notes, note));
                self.proved.extend(found.proved);
            }
            Err(Failure::Rove(report)) => {
                report.0.into_iter().for_each(|mistake| add(&mut self.mistakes, mistake))
            }
            Err(Failure::Other(message)) => self.others.push(message),
        }
    }

    fn is_fine(&self) -> bool {
        self.mistakes.is_empty() && self.others.is_empty()
    }

    fn print(&self, files: &[PathBuf], one: bool) {
        for note in &self.notes {
            println!("{}\n", note.shown());
        }
        let mut problems: Vec<String> = compile::together(&self.mistakes).iter().map(compile::Repeated::shown).collect();
        problems.extend(self.others.iter().cloned());
        let checked = match files {
            [file] if one => file.file_name().map_or_else(String::new, |f| f.to_string_lossy().into_owned()),
            [_] => "1 file".to_string(),
            _ => format!("{} files", files.len()),
        };
        if problems.is_empty() {
            println!("No mistakes found in {checked}.");
            let (tests, functions): (Vec<_>, Vec<_>) = self.proved.iter().cloned().partition(|p| p.rule);
            for line in [proved_line(&functions), passes_line(&tests)].into_iter().flatten() {
                println!("{line}");
            }
            return;
        }
        eprintln!("{}", problems.join("\n\n"));
        match problems.len() {
            1 if one => {}
            many if one => eprintln!("\nThat's {many} mistakes."),
            1 => eprintln!("\n1 mistake in {checked}."),
            many => eprintln!("\n{many} mistakes in {checked}."),
        }
    }

    /// {"ok": ..., "mistakes": [...], "notes": [...], "proved": [...]}, on
    /// one line of its own, whatever was found.
    fn print_json(&self) {
        let mut mistakes: Vec<Json> =
            compile::together(&self.mistakes).iter().map(|m| mistake_json(m.first, &m.also)).collect();
        mistakes.extend(self.others.iter().map(|message| obj([("message", message.as_str().into())])));
        let notes = self.notes.iter().map(|note| mistake_json(note, &[])).collect();
        let proved = self.proved.iter().map(|proof| proof.name.as_str().into()).collect();
        println!(
            "{}",
            obj([
                ("ok", Json::Bool(self.is_fine())),
                ("mistakes", Json::List(mistakes)),
                ("notes", Json::List(notes)),
                ("proved", Json::List(proved))
            ])
            .to_string()
        );
    }
}

/// A file that others use is read again for each of them, so the same
/// mistake comes back. It's kept once, under the file's whole path.
fn add(all: &mut Vec<Mistake>, new: Mistake) {
    let place = |m: &Mistake| m.error.span.as_ref().map(|s| (s.line, s.col));
    let same = |old: &&mut Mistake| {
        old.error.message == new.error.message && place(old) == place(&new) && old.text == new.text
    };
    match all.iter_mut().find(same) {
        Some(old) if old.filename.len() < new.filename.len() => *old = new,
        Some(_) => {}
        None => all.push(new),
    }
}

/// `also` has the other lines with the same mistake.
fn mistake_json(mistake: &Mistake, also: &[usize]) -> Json {
    let error = &mistake.error;
    let or_null = |text: &Option<String>| text.as_deref().map_or(Json::Null, Json::from);
    let place = |of: fn(&rove_reader::Span) -> usize| {
        error.span.as_ref().map_or(Json::Null, |span| Json::Number(of(span) as f64))
    };
    let code = error.span.and_then(|span| mistake.text.split('\n').nth(span.line - 1));
    let also = also.iter().map(|&line| Json::Number(line as f64)).collect();
    obj([
        ("file", mistake.filename.as_str().into()),
        ("line", place(|s| s.line)),
        ("also", Json::List(also)),
        ("column", place(|s| s.col)),
        ("length", place(|s| s.len)),
        ("message", error.message.as_str().into()),
        ("hint", or_null(&error.pointer)),
        ("fix", or_null(&error.fix)),
        ("code", code.map_or(Json::Null, |c| c.trim_end().into())),
    ])
}
