//! Finding, reading and checking the libraries a program uses.
//!
//! `use robot` looks for, in this order:
//!
//! 1. `robot.rv` in the program's own folder,
//! 2. `rove_packages/robot/robot.rv` in that folder or any folder above it
//!    (this is where `rove add robot` puts it). A package also finds the
//!    packages next to its own folder, after the ones inside it,
//! 3. the package itself, for a program inside a package's own folder (so a
//!    package's examples can use it),
//! 4. each folder in $ROVE_PATH, as `robot.rv` or `robot/robot.rv`.
//!
//! `math` and the other built-in libraries need no file.

use std::collections::{BTreeMap, HashMap};
use std::env;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use rove_checker::{interface, Checked, Import, Imports};
use rove_reader::ast::Name;
use rove_reader::ast::StmtKind;
use rove_reader::error::did_you_mean;
use rove_reader::{Program, RoveError};
use rove_settings::Resolved;

use crate::compile::{is_rove_file, rove_file_in, Failure, Mistake, Report, Source};

/// One file, read, checked and with its settings resolved.
pub struct Loaded {
    pub source: Source,
    /// The library's name, or "" for the program itself.
    pub module: String,
    pub program: Arc<Program>,
    pub checked: Checked,
    pub resolved: Resolved,
    /// The Rove libraries this file uses, and where they are in the list.
    pub uses: HashMap<String, usize>,
}

/// The program and every library it needs: libraries first, each after the
/// libraries it uses, and the program itself last.
pub fn load_all(main: Source) -> Result<Vec<Loaded>, Failure> {
    load_with(main, HashMap::new())
}

/// The same, reading `texts` in place of the files at those paths.
pub fn load_with(main: Source, texts: HashMap<PathBuf, String>) -> Result<Vec<Loaded>, Failure> {
    let mut loader = Loader { done: Vec::new(), by_path: HashMap::new(), stack: Vec::new(), texts };
    loader.load(main, String::new())?;
    Ok(loader.done)
}

/// A file's text, read and lowered. One command often needs the same file
/// many times, like a package that every file of a project uses, so what a
/// text became is kept. An editor's helper runs all day and reads a file
/// again for every change, so it starts over when there are many.
pub fn read(text: &str) -> Result<Arc<Program>, RoveError> {
    static KEPT: Mutex<BTreeMap<String, Arc<Program>>> = Mutex::new(BTreeMap::new());
    let kept = || KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(program) = kept().get(text) {
        return Ok(program.clone());
    }
    let mut program = rove_reader::read(text)?;
    rove_reader::lower::lower(&mut program)?;
    let program = Arc::new(program);
    let mut all = kept();
    if all.len() >= 1000 {
        all.clear();
    }
    all.insert(text.to_string(), program.clone());
    Ok(program)
}

/// Every mistake that keeps a text from being read. Reading stops at the
/// first one, so the part of the file it's in is left out, from a line that
/// starts at the left to the next one, and the rest is read again.
fn reading_mistakes(text: &str, first: RoveError) -> Vec<RoveError> {
    const MOST: usize = 20;
    let mut lines: Vec<&str> = text.split('\n').collect();
    let starts = |line: &str| {
        !line.is_empty()
            && !line.starts_with([' ', '\t', '\r', ')', ']', '}', '#'])
            && !line.starts_with("|>")
            && !line.starts_with("else")
    };
    let mut found = vec![first];
    while found.len() < MOST {
        let Some(at) = found.last().and_then(|e| e.span).map(|s| s.line - 1).filter(|at| *at < lines.len()) else { break };
        let from = (0..=at).rev().find(|i| starts(lines[*i])).unwrap_or(0);
        let to = (at + 1..lines.len()).find(|i| starts(lines[*i])).unwrap_or(lines.len());
        if lines[from..to].iter().all(|line| line.trim().is_empty()) {
            break;
        }
        lines[from..to].fill("");
        match read(&lines.join("\n")) {
            // A mistake in what's left out is about the hole, not the text.
            Err(next) if next.span.is_some_and(|s| s.line <= lines.len() && !lines[s.line - 1].trim().is_empty()) => found.push(next),
            _ => break,
        }
    }
    found.sort_by_key(|e| e.span.map_or(0, |s| s.line));
    found
}

struct Loader {
    done: Vec<Loaded>,
    /// Libraries already loaded, by their full path: two libraries can
    /// share a name if they are in different folders.
    by_path: HashMap<PathBuf, usize>,
    /// Files being loaded right now (name and full path), to notice a
    /// library that uses itself by a roundabout way.
    stack: Vec<(String, PathBuf)>,
    /// See [`load_with`].
    texts: HashMap<PathBuf, String>,
}

impl Loader {
    fn load(&mut self, mut source: Source, module: String) -> Result<usize, Failure> {
        if let Some(text) = self.texts.get(&source.path) {
            source.text = text.clone();
        }
        let report = |err: RoveError| Failure::Rove(Report::one(err, &source));
        let program = read(&source.text).map_err(|first| {
            let all = reading_mistakes(&source.text, first);
            Failure::Rove(Report(all.into_iter().map(|error| Mistake::new(error, &source)).collect()))
        })?;
        self.stack.push((module.clone(), full_path(&source.path)));

        let mut imports = Imports::new();
        let mut uses = HashMap::new();
        for name in uses_of(&program) {
            if imports.contains_key(&name.text) {
                continue;
            }
            let builtin = rove_library::builtin_module(&name.text);
            let standard = rove_library::standard_library(&name.text);
            if builtin.is_some() || standard.is_some() {
                let clash = rove_file_in(&folder_of(&source.path), &name.text);
                if let Some(clash) = clash.filter(|c| !same_file(c, &source.path)) {
                    let shown =
                        clash.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                    return Err(report(
                        RoveError::new(
                            format!(
                                "{0} is a library that comes with Rove, and there's also a file {shown} here, \
                                 so I can't tell which one you mean.",
                                name.text
                            ),
                            name.span,
                        )
                        .with_fix(format!(
                            "rename {shown}, like my_{shown}, and use it with: use my_{0}",
                            name.text
                        )),
                    ));
                }
                if let Some(builtin) = builtin {
                    imports.insert(name.text.clone(), Import::Builtin(builtin));
                    continue;
                }
            }
            let unit = match standard {
                Some(text) => self.standard(&name.text, text),
                None => self.library(&name, &source).map_err(|e| match e {
                    Problem::Rove(err) => report(err),
                    Problem::Failure(f) => f,
                }),
            }?;
            let lib = &self.done[unit];
            let offers = interface(&lib.program, &lib.checked, unit, &name.text);
            imports.insert(name.text.clone(), Import::Rove(offers));
            uses.insert(name.text.clone(), unit);
        }

        let checked = rove_checker::check_all(&program, &imports, !module.is_empty()).map_err(|mistakes| {
            Failure::Rove(Report(mistakes.into_iter().map(|m| Mistake::new(m, &source)).collect()))
        })?;
        let resolved = rove_settings::resolve(&program, &checked);
        self.stack.pop();
        self.done.push(Loaded { source, module: module.clone(), program, checked, resolved, uses });
        let unit = self.done.len() - 1;
        let path = full_path(&self.done[unit].source.path);
        self.by_path.insert(path, unit);
        Ok(unit)
    }

    /// A standard library written in Rove, built into the rove command.
    /// Its errors name it like "cli.rv (standard library)".
    fn standard(&mut self, name: &str, text: &str) -> Result<usize, Failure> {
        let path = PathBuf::from(format!("<standard library>/{name}.rv"));
        if let Some(&unit) = self.by_path.get(&path) {
            return Ok(unit);
        }
        let source =
            Source { path, filename: format!("{name}.rv (standard library)"), text: text.to_string() };
        self.load(source, name.to_string())
    }

    /// The place in the list of the library `name`, loading it if needed.
    fn library(&mut self, name: &Name, user: &Source) -> Result<usize, Problem> {
        let Some(path) = find(&name.text, &user.path) else {
            let fix = if crate::add::is_known(&name.text) {
                format!("it's one of Rove's packages; add it to this project with: rove add {}", name.text)
            } else {
                format!("put {0}.rv next to your program, or add a package with: rove add {0}", name.text)
            };
            let mut err =
                RoveError::new(format!("I can't find a library called \"{}\".", name.text), name.span);
            let nearby = nearby_names(&user.path);
            if let Some(guess) = did_you_mean(&name.text, nearby.iter().map(String::as_str)) {
                err = err.with_pointer(format!("did you mean \"{guess}\"?"));
            }
            return Err(Problem::Rove(err.with_fix(fix)));
        };
        let full = full_path(&path);
        if let Some(&unit) = self.by_path.get(&full) {
            return Ok(unit);
        }
        if let Some(at) = self.stack.iter().position(|(_, p)| *p == full) {
            let mut chain: Vec<&str> = self.stack[at..].iter().map(|(m, _)| m.as_str()).collect();
            chain.push(&name.text);
            let chain = if chain[0].is_empty() {
                format!("{} uses your program", chain[1..chain.len() - 1].join(" uses "))
            } else {
                chain.join(" uses ")
            };
            return Err(Problem::Rove(
                RoveError::new(format!("these libraries use each other in a circle: {chain}."), name.span)
                    .with_fix("move what both need into a third library that both can use."),
            ));
        }
        let mut source = crate::compile::load(&path).map_err(Problem::Failure)?;
        source.filename = shown_path(&path, &user.path);
        self.load(source, name.text.clone()).map_err(Problem::Failure)
    }
}

enum Problem {
    Rove(RoveError),
    Failure(Failure),
}

/// The `use` lines of a file, in order.
fn uses_of(program: &Program) -> Vec<Name> {
    program
        .statements
        .iter()
        .filter_map(|s| match &s.kind {
            StmtKind::Use { module } => Some(module.clone()),
            _ => None,
        })
        .collect()
}

/// Where the library `name` is, for a file at `user`: `name.rv` or
/// `name.rove`.
pub fn find(name: &str, user: &Path) -> Option<PathBuf> {
    let file_in = |dir: &Path| rove_file_in(dir, name);
    let folder = folder_of(user);
    if let Some(next_to) = file_in(&folder).filter(|p| !same_file(p, user)) {
        return Some(next_to);
    }
    let folder = folder.canonicalize().unwrap_or(folder);
    // A program's own rove_packages comes first, so that a copy of a package
    // that happens to be next to its folder never takes its place.
    if let Some(own) = file_in(&folder.join("rove_packages").join(name)) {
        return Some(own);
    }
    // A package (a folder named like its .rv file) can use the packages
    // next to it, as robot_sim uses robot.
    let is_package = folder.file_name().is_some_and(|n| *n == *crate::compile::stem(user));
    if let Some(beside) = folder.parent().filter(|_| is_package).and_then(|p| file_in(&p.join(name))) {
        return Some(beside);
    }
    for dir in folder.ancestors() {
        if let Some(installed) = file_in(&dir.join("rove_packages").join(name)) {
            return Some(installed);
        }
        if dir.file_name().is_some_and(|n| n == name) {
            if let Some(own) = file_in(dir) {
                return Some(own);
            }
        }
    }
    for dir in env::var_os("ROVE_PATH").iter().flat_map(env::split_paths) {
        if let Some(found) = file_in(&dir).or_else(|| file_in(&dir.join(name))) {
            return Some(found);
        }
    }
    None
}

/// Every library name `use` could find from a file at `user`, for
/// "did you mean".
fn nearby_names(user: &Path) -> Vec<String> {
    let mut names: Vec<String> = rove_library::MODULES.iter().map(|m| m.name.to_string()).collect();
    // Entries are taken in name order, not the order the disk lists them,
    // so that when two names are equally close the same one is suggested
    // on every computer.
    let entries = |dir: &Path| {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
        paths.sort();
        paths
    };
    let stems = |dir: &Path, names: &mut Vec<String>| {
        for path in entries(dir) {
            if is_rove_file(&path) && !same_file(&path, user) {
                names.push(crate::compile::stem(&path));
            }
        }
    };
    let folder = full_path(&folder_of(user));
    stems(&folder, &mut names);
    for dir in folder.ancestors() {
        for path in entries(&dir.join("rove_packages")) {
            names.extend(path.file_name().map(|n| n.to_string_lossy().into_owned()));
        }
    }
    for dir in env::var_os("ROVE_PATH").iter().flat_map(env::split_paths) {
        stems(&dir, &mut names);
    }
    names
}

fn full_path(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn folder_of(path: &Path) -> PathBuf {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

/// A short name for a library file in reports: relative to the program's
/// folder when it is inside it.
fn shown_path(path: &Path, user: &Path) -> String {
    let base = folder_of(user).canonicalize().ok();
    let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    match base.as_deref().and_then(|b| full.strip_prefix(b).ok()) {
        Some(rel) => rel.display().to_string(),
        None => full.display().to_string(),
    }
}

/// Packages kept on this computer, for `rove add` without a network:
/// $ROVE_HOME/packages, or a `packages` folder next to the rove command or
/// in a folder above it.
pub fn packages_folder() -> Option<PathBuf> {
    if let Some(home) = env::var_os("ROVE_HOME") {
        return Some(PathBuf::from(home).join("packages"));
    }
    let exe = env::current_exe().ok()?.canonicalize().ok()?;
    exe.ancestors().skip(1).map(|d| d.join("packages")).find(|p| p.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_programs_own_packages_come_before_the_ones_next_to_it() {
        let dir = env::temp_dir().join(format!("rove-find-{}", std::process::id()));
        for file in ["shop/shop.rv", "shop/rove_packages/tea/tea.rv", "shop/rove_packages/cup/cup.rv", "tea/tea.rv", "cup/cup.rv", "jug/jug.rv"] {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let found = |name: &str, user: &str| {
            let path = find(name, &dir.join(user)).unwrap().canonicalize().unwrap();
            path.strip_prefix(dir.canonicalize().unwrap()).unwrap().to_path_buf()
        };
        assert_eq!(found("tea", "shop/shop.rv"), Path::new("shop/rove_packages/tea/tea.rv"));
        assert_eq!(found("tea", "shop/rove_packages/cup/cup.rv"), Path::new("shop/rove_packages/tea/tea.rv"));
        // A package still finds the ones next to its own folder.
        assert_eq!(found("jug", "shop/shop.rv"), Path::new("jug/jug.rv"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
