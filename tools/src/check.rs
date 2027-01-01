//! `rove check`: look for mistakes without running anything, in one file or
//! in every Rove file of a project.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use crate::compile::{self, Failure, Mistake, Source};
use crate::fix;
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
    others: Vec<(PathBuf, String)>,
    /// The lines that --fix changed: their file, number and new code.
    fixed: Vec<(String, usize, String)>,
    /// Could --fix change something?
    fixable: bool,
}

pub fn check(args: &[String]) -> Result<ExitCode, Failure> {
    let json = args.iter().any(|a| a == "--json");
    let fix = args.iter().any(|a| a == "--fix");
    if let Some(other) = args.iter().find(|a| a.starts_with("--") && *a != "--json" && *a != "--fix") {
        return Err(Failure::Other(format!("Error: rove check has no option called {other}. It has --fix and --json.")));
    }
    let paths: Vec<PathBuf> =
        args.iter().filter(|a| *a != "--json" && *a != "--fix").map(PathBuf::from).collect();
    let one = if let [path] = &paths[..] { !path.is_dir() } else { false };
    let files = if one { paths } else { files_in(&paths)? };
    let mut found = Found::default();
    if fix {
        found.fixed = fix_all(&files, one)?;
    }
    for (file, looked) in files.iter().zip(look_at_all(&files, one)) {
        found.keep(file, looked);
    }
    // One line is as quickly put right by whoever reads it.
    if !fix && !json && !found.mistakes.is_empty() {
        let lines =
            files.iter().filter(|file| found.has_mistakes(file, one)).filter_map(|file| fixed(file, one));
        found.fixable = lines.map(|(source, text)| new_lines(&source.text, &text).len()).sum::<usize>() > 1;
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

/// Is this a link to one of the folders it's in? Following it would never
/// end.
pub fn goes_round(path: &Path) -> bool {
    if !fs::symlink_metadata(path).is_ok_and(|about| about.is_symlink()) {
        return false;
    }
    let real = |p: &Path| fs::canonicalize(if p.as_os_str().is_empty() { Path::new(".") } else { p }).ok();
    let target = real(path);
    path.ancestors().skip(1).any(|outer| real(outer) == target)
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
            if !name.starts_with('.') && name != "target" && name != "rove_packages" && !goes_round(&path) {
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

/// Changes what's clearly a habit from another language in each file, and
/// gives back the new lines: a tool that wrote the file has to know them.
fn fix_all(files: &[PathBuf], one: bool) -> Result<Vec<(String, usize, String)>, Failure> {
    let mut first = BTreeMap::new();
    // A mistake in one file hides those in the files that use it, so look
    // again after a change.
    loop {
        let mut changed = false;
        for file in files {
            let Some((source, fixed)) = fixed(file, one) else { continue };
            fs::write(file, &fixed).map_err(|why| {
                Failure::Other(format!("Error: I couldn't write \"{}\": {why}.", file.display()))
            })?;
            first.entry(file).or_insert(source);
            changed = true;
        }
        if !changed {
            break;
        }
    }
    let mut out = Vec::new();
    for (file, source) in first {
        let name = source.filename;
        let new = new_lines(&source.text, &compile::load(file)?.text);
        out.extend(new.into_iter().map(|(line, code)| (name.clone(), line, code)));
    }
    Ok(out)
}

/// The lines of `new` that `old` doesn't have, with their numbers.
fn new_lines(old: &str, new: &str) -> Vec<(usize, String)> {
    let mut old: Vec<&str> = old.split('\n').collect();
    let mut out = Vec::new();
    for (i, line) in new.split('\n').enumerate() {
        match old.iter().position(|o| *o == line) {
            Some(at) => drop(old.remove(at)),
            None => out.push((i + 1, line.trim_end().to_string())),
        }
    }
    out
}

/// A file, and its text with the clear mistakes put right, if it has any.
fn fixed(file: &Path, one: bool) -> Option<(Source, String)> {
    let mut source = compile::load(file).ok()?;
    if !one {
        source.filename = file.display().to_string();
    }
    let text =
        fix::fix(&source.text, |text| mistakes_in(&Source { text: text.to_string(), ..source.clone() }))?;
    Some((source, text))
}

/// The mistakes in this file itself, not in the ones it uses.
fn mistakes_in(source: &Source) -> Vec<rove_reader::RoveError> {
    match compile::notes(source) {
        Err(Failure::Rove(report)) => report
            .0
            .into_iter()
            .filter(|m| m.filename == source.filename && m.text == source.text)
            .map(|m| m.error)
            .collect(),
        _ => Vec::new(),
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
    fn keep(&mut self, file: &Path, looked: Looked) {
        match looked {
            Ok(found) => {
                found.mistakes.into_iter().for_each(|mistake| add(&mut self.mistakes, mistake));
                found.notes.into_iter().for_each(|note| add(&mut self.notes, note));
                self.proved.extend(found.proved);
            }
            Err(Failure::Rove(report)) => {
                report.0.into_iter().for_each(|mistake| add(&mut self.mistakes, mistake))
            }
            Err(Failure::Other(message)) => self.others.push((file.to_path_buf(), message)),
        }
    }

    fn has_mistakes(&self, file: &Path, one: bool) -> bool {
        one || self.mistakes.iter().any(|m| Path::new(&m.filename) == file)
    }

    fn is_fine(&self) -> bool {
        self.mistakes.is_empty() && self.others.is_empty()
    }

    fn print(&self, files: &[PathBuf], one: bool) {
        let mut file = "";
        for (name, line, code) in &self.fixed {
            if name != file {
                println!("Fixed in {name}:");
                file = name;
            }
            println!("{line:>4} | {code}");
        }
        if !self.fixed.is_empty() {
            println!();
        }
        for note in &self.notes {
            println!("{}\n", note.shown());
        }
        let mut problems: Vec<String> =
            compile::together(&self.mistakes).iter().map(compile::Repeated::shown).collect();
        problems.extend(self.others.iter().map(|(_, message)| message.clone()));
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
        if self.fixable {
            eprintln!("\nrove check --fix writes what was meant, where that's clear.");
        }
    }

    /// {"ok": ..., "mistakes": [...], "notes": [...], "proved": [...], "fixed": [...]}, on
    /// one line of its own, whatever was found.
    fn print_json(&self) {
        let mut mistakes: Vec<Json> =
            compile::together(&self.mistakes).iter().map(|m| mistake_json(m.first, &m.also)).collect();
        mistakes.extend(self.others.iter().map(|(file, message)| {
            obj([("file", file.display().to_string().as_str().into()), ("message", message.as_str().into())])
        }));
        let notes = self.notes.iter().map(|note| mistake_json(note, &[])).collect();
        let proved = self.proved.iter().map(|proof| proof.name.as_str().into()).collect();
        let fixed = self
            .fixed
            .iter()
            .map(|(file, line, code)| {
                obj([
                    ("file", file.as_str().into()),
                    ("line", Json::Number(*line as f64)),
                    ("code", code.as_str().into()),
                ])
            })
            .collect();
        println!(
            "{}",
            obj([
                ("ok", Json::Bool(self.is_fine())),
                ("mistakes", Json::List(mistakes)),
                ("notes", Json::List(notes)),
                ("proved", Json::List(proved)),
                ("fixed", Json::List(fixed))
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
