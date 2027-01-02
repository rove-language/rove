//! From a .rv file to a program the computer can run.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs};

use rove_reader::error::When;
use rove_reader::RoveError;
use rove_translator::Tests;

use crate::pieces;

/// How hard the C compiler works. `run` wants a quick start, `build` a
/// fast program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speed {
    Quick,
    Full,
}

/// Something went wrong before the program could start.
pub enum Failure {
    /// Mistakes in the Rove program, already explained.
    Rove(Report),
    /// Anything else: a missing file, no C compiler, and so on.
    Other(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Rove(report) => report.fmt(f),
            Failure::Other(message) => f.write_str(message),
        }
    }
}

/// Every mistake found in a program, in the order they are in its file.
pub struct Report(pub Vec<Mistake>);

/// One mistake (or note), with the file it's in.
pub struct Mistake {
    pub filename: String,
    pub text: String,
    pub error: RoveError,
}

impl Mistake {
    pub fn new(error: RoveError, source: &Source) -> Mistake {
        Mistake { filename: source.filename.clone(), text: source.text.clone(), error }
    }

    pub fn shown(&self) -> String {
        self.error.report(&self.filename, &self.text)
    }
}

/// A mistake that's made in more than one place of a file, like a field
/// that's called something else, and the lines of the other places.
pub struct Repeated<'a> {
    pub first: &'a Mistake,
    pub also: Vec<usize>,
}

/// The mistakes, each said once: whoever reads them, often an AI tool that
/// pays for each word, needs the lines of the rest and not the same words.
pub fn together(mistakes: &[Mistake]) -> Vec<Repeated<'_>> {
    let mut all: Vec<Repeated> = Vec::new();
    for mistake in mistakes {
        let (new, error) = (mistake, &mistake.error);
        let same = |old: &&mut Repeated| {
            let first = old.first;
            (&first.error.message, &first.error.pointer, &first.error.fix, &first.filename, &first.text)
                == (&error.message, &error.pointer, &error.fix, &new.filename, &new.text)
        };
        let Some(old) = all.iter_mut().find(same) else {
            all.push(Repeated { first: mistake, also: Vec::new() });
            continue;
        };
        if let Some(line) = error.span.map(|s| s.line) {
            if old.first.error.span.map(|s| s.line) != Some(line) && !old.also.contains(&line) {
                old.also.push(line);
            }
        }
    }
    all
}

impl Repeated<'_> {
    pub fn shown(&self) -> String {
        let report = self.first.shown();
        let lines: Vec<String> = self.also.iter().map(usize::to_string).collect();
        match lines.split_last() {
            None => report,
            Some((only, [])) => format!("{report}\n\n  The same on line {only}."),
            Some((last, rest)) => format!("{report}\n\n  The same on lines {} and {last}.", rest.join(", ")),
        }
    }
}

impl Report {
    pub fn one(error: RoveError, source: &Source) -> Report {
        Report(vec![Mistake::new(error, source)])
    }
}

impl std::fmt::Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let shown: Vec<String> = together(&self.0).iter().map(Repeated::shown).collect();
        f.write_str(&shown.join("\n\n"))?;
        if shown.len() > 1 {
            write!(f, "\n\nThat's {} mistakes.", shown.len())?;
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct Source {
    pub path: PathBuf,
    pub filename: String,
    pub text: String,
}

/// The endings a Rove file can have: `hello.rv` or `hello.rove`.
pub const ROVE_EXTENSIONS: [&str; 2] = ["rv", "rove"];

/// Does this path end in .rv or .rove?
pub fn is_rove_file(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ROVE_EXTENSIONS.iter().any(|e| ext == *e))
}

/// The Rove file called `name` in `folder`: name.rv, or name.rove.
pub fn rove_file_in(folder: &Path, name: &str) -> Option<PathBuf> {
    ROVE_EXTENSIONS.iter().map(|ext| folder.join(format!("{name}.{ext}"))).find(|p| p.is_file())
}

/// Why a file couldn't be read, in plain words.
fn cannot_read(path: &Path, why: &std::io::Error) -> String {
    let path = path.display();
    match why.kind() {
        std::io::ErrorKind::NotFound => format!("Error: I can't find a file called \"{path}\"."),
        std::io::ErrorKind::InvalidData => format!(
            "Error: \"{path}\" isn't saved as UTF-8 text, so I can't read it.\n\n  \
             Fix: open it in your editor and save it again with the encoding UTF-8."
        ),
        std::io::ErrorKind::PermissionDenied => format!("Error: I'm not allowed to read \"{path}\"."),
        _ => format!("Error: I couldn't read \"{path}\": {why}."),
    }
}

pub fn load(path: &Path) -> Result<Source, Failure> {
    // Every Rove file ends in .rv or .rove, so it's always clear which
    // files are Rove.
    if path.is_dir() {
        return Err(Failure::Other(format!(
            "Error: \"{0}\" is a folder, and this needs a Rove file.\n\n  Fix: give a file in it, like: {1}",
            path.display(),
            path.join("main.rv").display()
        )));
    }
    if path.to_string_lossy().starts_with("--") {
        return Err(Failure::Other(format!(
            "Error: I don't know the option {}.\n\n  Fix: rove help lists every command and its options.",
            path.display()
        )));
    }
    if !is_rove_file(path) {
        let existing = ROVE_EXTENSIONS.iter().map(|ext| path.with_extension(ext)).find(|p| p.is_file());
        let fix = match existing {
            Some(file) => format!("did you mean {}?", file.display()),
            None => format!("rename it to {}", path.with_extension("rv").display()),
        };
        return Err(Failure::Other(format!(
            "Error: Rove files end in .rv or .rove, but this is \"{}\".\n\n  Fix: {fix}",
            path.display()
        )));
    }
    let mut text = fs::read_to_string(path)
        .map_err(|why| Failure::Other(cannot_read(path, &why)))?;
    // Some editors start a file with an invisible byte-order mark.
    if text.starts_with('\u{feff}') {
        text.remove(0);
    }
    let filename =
        path.file_name().map_or_else(|| path.display().to_string(), |f| f.to_string_lossy().into_owned());
    Ok(Source { path: path.to_path_buf(), filename, text })
}

/// Read, check, resolve settings and translate: the C for a Rove program
/// and every library it uses.
pub fn to_c(source: &Source) -> Result<String, Failure> {
    to_c_with(source, Tests::Keep)
}

/// What `rove check` has to say about a file that can be built.
pub struct Looked {
    /// Lines sure to stop the program, and promises sure to be broken. The
    /// program can still run, because it may never get there.
    pub mistakes: Vec<Mistake>,
    pub notes: Vec<Mistake>,
    /// Functions sure to keep their promises for every whole number and list.
    pub proved: Vec<rove_checker::Proof>,
    /// Functions with promises that can't be proved or shown to break.
    pub unproved: Vec<String>,
}

/// Everything `rove check` does, giving back what it says about the program's
/// own file. (A library's notes are for the people who write it.)
pub fn notes(source: &Source) -> Result<Looked, Failure> {
    let mut loaded = crate::load::load_all(source.clone())?;
    let found = crate::project::notes(&loaded);
    let main = loaded.pop().expect("the program itself is last");
    let rove_checker::Found { notes: broken, proved, unproved, .. } = rove_checker::find_proofs(&main.program.statements, &main.checked);
    let mut all: Vec<RoveError> = main.checked.notes.into_iter().chain(broken).chain(found).collect();
    all.sort_by_key(|n| n.span.map_or((0, 0), rove_checker::key));
    // One place, one note: the first is the more certain one.
    all.dedup_by_key(|n| n.span.map(rove_checker::key));
    let (notes, mistakes) =
        all.into_iter().map(|n| Mistake::new(n, &main.source)).partition(|m| m.error.when == When::Note);
    Ok(Looked { mistakes, notes, proved, unproved })
}

/// What following a program found, for `rove test`: ROVE_PROVED has the
/// names of what's sure to hold, and ROVE_EXAMPLES numbers that should go
/// wrong, like `odd 3 -1`. Each is on a line of its own.
pub fn for_tests(source: &Source) -> [(&'static str, String); 2] {
    let main = crate::load::load_all(source.clone()).ok().and_then(|mut loaded| loaded.pop());
    let found = main.map(|main| rove_checker::find_proofs(&main.program.statements, &main.checked)).unwrap_or_default();
    let proved = found.proved.into_iter().map(|p| p.name + "\n").collect();
    let line = |(name, values): (String, Vec<i64>)| {
        let values: String = values.iter().map(|n| format!(" {n}")).collect();
        format!("{name}{values}\n")
    };
    [("ROVE_PROVED", proved), ("ROVE_EXAMPLES", found.examples.into_iter().map(line).collect())]
}

/// The C for a web page's WebAssembly. A page never runs `test` blocks, so
/// they are left out.
pub fn to_c_for_page(source: &Source) -> Result<String, Failure> {
    to_c_with(source, Tests::LeaveOut)
}

fn to_c_with(source: &Source, tests: Tests) -> Result<String, Failure> {
    let main = source.clone();
    let loaded = match tests {
        Tests::Keep => crate::load::load_all(main)?,
        Tests::LeaveOut => crate::page_part::load(main)?,
    };
    let units: Vec<rove_translator::Unit> = loaded
        .iter()
        .map(|l| rove_translator::Unit {
            program: &l.program,
            checked: &l.checked,
            resolved: &l.resolved,
            filename: l.source.filename.clone(),
            source: &l.source.text,
            module: l.module.clone(),
            uses: l.uses.clone(),
            web: Vec::new(),
        })
        .collect();
    // A `use c "helper.h"` header is looked for next to the file that uses it.
    let mut folders = String::new();
    for l in loaded.iter().filter(|l| !l.checked.c_uses.is_empty()) {
        let folder = l.source.path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let folder = folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf());
        folders.push_str(&format!("/* rove-include: {} */\n", folder.display()));
    }
    Ok(folders + &rove_translator::translate_all_with(&units, tests))
}

/// Read, check, resolve settings and translate to JavaScript: the program
/// and every library it uses, as one file that runs under node or in a page.
pub fn to_js(source: &Source) -> Result<String, Failure> {
    Ok(to_js_with(source, "", Tests::Keep, false)?.0)
}

/// The JavaScript for a web page, and its source map (see the translator's
/// js.rs), which names the JavaScript file as `file`. A page never runs
/// `test` blocks, so they are left out, and so is what only makes the
/// JavaScript easier to read.
pub fn to_js_for_page(source: &Source, file: &str) -> Result<(String, String), Failure> {
    to_js_with(source, file, Tests::LeaveOut, true)
}

fn to_js_with(source: &Source, file: &str, tests: Tests, small: bool) -> Result<(String, String), Failure> {
    let main = source.clone();
    let loaded = match tests {
        Tests::Keep => crate::load::load_all(main)?,
        Tests::LeaveOut => crate::page_part::load(main)?,
    };
    let mut own = Vec::new();
    for l in &loaded {
        own.push(own_js(l)?);
    }
    let units: Vec<rove_translator::Unit> = loaded
        .iter()
        .zip(own)
        .map(|(l, web)| rove_translator::Unit {
            program: &l.program,
            checked: &l.checked,
            resolved: &l.resolved,
            filename: l.source.filename.clone(),
            source: &l.source.text,
            module: l.module.clone(),
            uses: l.uses.clone(),
            web,
        })
        .collect();
    rove_translator::translate_all_js_mapped(&units, file, tests, small).map_err(|p| {
        let file = &loaded[p.file].source;
        let error = rove_reader::RoveError::new(p.message, p.span).with_fix(p.fix);
        Failure::Rove(Report::one(error, file))
    })
}

/// The JavaScript a file's `use c "draw.h" <web: "draw.js">` lines name,
/// read from next to the file.
fn own_js(l: &crate::load::Loaded) -> Result<Vec<(String, String)>, Failure> {
    let mut out = Vec::new();
    for name in l.checked.c_uses.iter().filter_map(|u| u.web.as_ref()) {
        let path = l.source.path.with_file_name(name);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| Failure::Other(format!("Error: couldn't read {}, which {} names with <web: ...>: {e}", path.display(), l.source.filename)))?;
        out.push((name.clone(), text));
    }
    Ok(out)
}

/// node, which runs programs built as JavaScript.
pub fn node() -> Result<String, Failure> {
    let node = env::var("ROVE_NODE").unwrap_or_else(|_| "node".into());
    match Command::new(&node).arg("--version").output() {
        Ok(out) if out.status.success() => Ok(node),
        _ => Err(Failure::Other(
            "Error: running a program as JavaScript needs node, and I couldn't find it.\n\n  \
             Fix: install Node.js from https://nodejs.org, or set ROVE_NODE to where it is."
                .into(),
        )),
    }
}

/// What `use c` lines asked for, from the marks the translator leaves in
/// the C: folders to look for headers in, and libraries to link.
fn c_marks(c_code: &str) -> (Vec<String>, Vec<String>) {
    let (mut folders, mut links) = (Vec::new(), Vec::new());
    for line in c_code.lines() {
        if let Some(folder) = line.strip_prefix("/* rove-include: ").and_then(|l| l.strip_suffix(" */")) {
            folders.push(format!("-I{folder}"));
        } else if let Some(library) = line.strip_prefix("/* rove-link: ").and_then(|l| l.strip_suffix(" */"))
        {
            let flag = format!("-l{library}");
            if !links.contains(&flag) {
                links.push(flag);
            }
        }
    }
    (folders, links)
}

/// The C compiler to use: $ROVE_CC, or the first of cc, clang and gcc.
fn c_compiler() -> Result<String, Failure> {
    if let Ok(cc) = env::var("ROVE_CC") {
        return Ok(cc);
    }
    for candidate in ["cc", "clang", "gcc"] {
        if Command::new(candidate).arg("--version").output().is_ok_and(|o| o.status.success()) {
            return Ok(candidate.to_string());
        }
    }
    Err(Failure::Other(
        "Error: Rove needs a C compiler to turn programs into machine code, and I couldn't find one.\n\n  \
         Fix: install clang or gcc (on macOS: xcode-select --install), or set ROVE_CC to its name."
            .into(),
    ))
}

/// How `rove build` should make the program, beyond the usual.
#[derive(Default)]
pub struct BuildFor {
    /// Put everything the program needs inside it, so it runs on a
    /// computer without the same libraries (`--static`).
    pub single_file: bool,
    /// Another kind of computer, like `aarch64-linux-musl` (`--target`).
    pub target: Option<String>,
    /// For another program to load, like Godot (`--godot`), not to start:
    /// with these flags for the C compiler.
    pub loaded: Option<Vec<String>>,
}

/// Compile C into a program at `output`.
pub fn compile_c(c_code: &str, output: &Path, speed: Speed) -> Result<(), Failure> {
    compile_c_for(c_code, output, speed, &BuildFor::default())
}

/// The compiler and its first words for building for another computer:
/// $ROVE_CC if it's set, or `zig cc -target ...`, which can build for
/// most computers from any computer.
fn cross_compiler(target: &str) -> Result<Vec<String>, Failure> {
    if let Ok(cc) = env::var("ROVE_CC") {
        return Ok(vec![cc]);
    }
    if Command::new("zig").arg("version").output().is_ok_and(|o| o.status.success()) {
        return Ok(vec!["zig".into(), "cc".into(), "-target".into(), target.into()]);
    }
    Err(Failure::Other(format!(
        "Error: to build for {target}, Rove needs a C compiler that can make programs for it.\n\n  \
         Fix: install zig (https://ziglang.org), which can build for most computers, or set ROVE_CC\n  \
         to a cross compiler, like ROVE_CC=aarch64-linux-gnu-gcc."
    )))
}

/// The C++ compiler, for programs with `cpp fn` lines: $ROVE_CXX, or the
/// first of c++, clang++ and g++.
fn cpp_compiler() -> Result<String, Failure> {
    if let Ok(cxx) = env::var("ROVE_CXX") {
        return Ok(cxx);
    }
    for candidate in ["c++", "clang++", "g++"] {
        if Command::new(candidate).arg("--version").output().is_ok_and(|o| o.status.success()) {
            return Ok(candidate.to_string());
        }
    }
    Err(Failure::Other(
        "Error: this program calls C++ (with cpp fn lines), so it needs a C++ compiler, and I couldn't find one.\n\n  \
         Fix: install clang++ or g++ (on macOS: xcode-select --install), or set ROVE_CXX to its name."
            .into(),
    ))
}

/// The C and the C++ bridge of a translated program: the C++ comes after
/// its mark, when the program has `cpp fn` lines. The mark is looked for
/// on a line of its own, so a program whose code mentions it (as text,
/// which the C holds in quotes) isn't cut there.
pub fn split_cpp(code: &str) -> (&str, Option<&str>) {
    let mark = rove_translator::cpp::MARK;
    match code.find(&format!("\n{mark}\n")) {
        Some(at) => (&code[..at + 1], Some(&code[at + 1 + mark.len()..])),
        None => (code, None),
    }
}

/// Compile C into a program at `output`, maybe as a single file or for
/// another computer. A C++ bridge, for `cpp fn` lines, is compiled as C++
/// next to it, and the two are joined by the C++ compiler, which brings
/// the C++ library along.
pub fn compile_c_for(code: &str, output: &Path, speed: Speed, how: &BuildFor) -> Result<(), Failure> {
    let (c_code, bridge) = split_cpp(code);
    let mut words = match &how.target {
        Some(target) => cross_compiler(target)?,
        None => vec![c_compiler()?],
    };
    let cc = words.remove(0);
    let c_path = output.with_extension("c");
    fs::write(&c_path, c_code)
        .map_err(|e| Failure::Other(format!("Error: couldn't write {}: {e}", c_path.display())))?;
    let opt = match speed {
        Speed::Quick => "-O1",
        Speed::Full => "-O2",
    };
    let (folders, links) = c_marks(c_code);
    let mut extra: Vec<&str> = Vec::new();
    let mut objects: Vec<&str> = Vec::new();
    if let Some(flags) = &how.loaded {
        objects.extend(["-DRV_LIBRARY", "-fPIC", "-fvisibility=hidden"]);
        objects.extend(flags.iter().map(String::as_str));
        extra.push("-shared");
        extra.extend(&objects);
    }
    if how.single_file {
        extra.push("-static");
    }
    let Some(bridge) = bridge else {
        // A big program is compiled a file at a time, several at once.
        let here = how.target.is_none() && !how.single_file && how.loaded.is_none() && matches!(speed, Speed::Full);
        let cache = cache_dir();
        let with =
            pieces::With { cc: &cc, flags: &pieces::FULL, cache: &cache, folders: &folders, links: &links };
        if here && fs::create_dir_all(&cache).is_ok() && pieces::compile_big(c_code, output, &with) {
            return Ok(());
        }
        fs::write(&c_path, c_code)
            .map_err(|e| Failure::Other(format!("Error: couldn't write {}: {e}", c_path.display())))?;
        let result = pieces::run_compiler(
            Command::new(&cc)
                .args(&words)
                .args([opt, "-w", "-std=gnu11", "-ffp-contract=off"])
                .args(&extra)
                .args(&folders)
                .arg("-o")
                .arg(output)
                .arg(&c_path)
                .args(&links)
                .args(["-lm", "-lpthread"]),
        )
        .map_err(|e| Failure::Other(format!("Error: couldn't start the C compiler ({cc}): {e}")))?;
        return compiled(&result, c_code, &c_path);
    };

    // With C++: the C and the bridge each to an object file, then joined.
    let (mut cxx_words, cxx) = match &how.target {
        Some(target) if env::var("ROVE_CXX").is_err() && words.first().is_some_and(|w| w == "cc") => {
            (vec!["c++".to_string(), "-target".into(), target.clone()], cc.clone())
            // zig c++
        }
        _ => (Vec::new(), cpp_compiler()?),
    };
    if how.target.is_some() && cxx_words.is_empty() && env::var("ROVE_CXX").is_err() {
        return Err(Failure::Other(
            "Error: to build a program that calls C++ for another computer, set ROVE_CXX to a C++ cross\n  \
             compiler too, like ROVE_CXX=aarch64-linux-gnu-g++."
                .into(),
        ));
    }
    let c_object = output.with_extension("c.o");
    let cpp_path = output.with_extension("bridge.cpp");
    let cpp_object = output.with_extension("bridge.o");
    fs::write(&cpp_path, bridge)
        .map_err(|e| Failure::Other(format!("Error: couldn't write {}: {e}", cpp_path.display())))?;
    let result = pieces::run_compiler(
        Command::new(&cc)
            .args(&words)
            .args([opt, "-w", "-std=gnu11", "-ffp-contract=off", "-c"])
            .args(&objects)
            .args(&folders)
            .arg("-o")
            .arg(&c_object)
            .arg(&c_path),
    )
    .map_err(|e| Failure::Other(format!("Error: couldn't start the C compiler ({cc}): {e}")))?;
    compiled(&result, c_code, &c_path)?;
    let result = Command::new(&cxx)
        .args(&cxx_words)
        .args([opt, "-w", "-std=c++17", "-c"])
        .args(&objects)
        .args(&folders)
        .arg("-o")
        .arg(&cpp_object)
        .arg(&cpp_path)
        .output()
        .map_err(|e| Failure::Other(format!("Error: couldn't start the C++ compiler ({cxx}): {e}")))?;
    compiled(&result, code, &cpp_path)?;
    cxx_words.retain(|w| w != "-c");
    let result = Command::new(&cxx)
        .args(&cxx_words)
        .args(&extra)
        .arg("-o")
        .arg(output)
        .arg(&c_object)
        .arg(&cpp_object)
        .args(&links)
        .args(["-lm", "-lpthread"])
        .output()
        .map_err(|e| Failure::Other(format!("Error: couldn't start the C++ compiler ({cxx}): {e}")))?;
    compiled(&result, code, &c_path)?;
    for leftover in [&c_object, &cpp_object, &cpp_path] {
        let _ = fs::remove_file(leftover);
    }
    Ok(())
}

/// Did the compiler manage? If not, say why, and whose mistake it most
/// likely is.
fn compiled(result: &std::process::Output, code: &str, path: &Path) -> Result<(), Failure> {
    if result.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&result.stderr);
    if calls_c(code) {
        let (language, lines) = if split_cpp(code).1.is_some() {
            ("C or C++", "use c, use cpp, c fn and cpp fn")
        } else {
            ("C", "use c and c fn")
        };
        return Err(Failure::Other(format!(
            "Error: the {language} compiler couldn't build this program. It calls {language} with {lines},\n\
             so check that the header and library names are right and installed, and that each line\n\
             matches the function it describes.{}\n\nThe compiler said:\n\n{said}",
            c_lines_named(code, &said)
        )));
    }
    Err(Failure::Other(format!(
        "Error: the C compiler couldn't build this program. That's a bug in Rove, not in your code.\n\
         Please report it, with the program. The C code is in {}.\n\n{said}",
        path.display()
    )))
}

/// The `c fn` lines whose functions the C compiler's complaint names.
fn c_lines_named(c_code: &str, said: &str) -> String {
    let mut out = String::new();
    for line in c_code.lines() {
        let Some(mark) = line.strip_prefix("/* rove-cfn: ").and_then(|l| l.strip_suffix(" */")) else {
            continue;
        };
        let mut parts = mark.splitn(3, ' ');
        let (Some(name), Some(at), Some(file)) = (parts.next(), parts.next(), parts.next()) else { continue };
        // gcc and clang quote names in different ways; Rove's own name for
        // it, rv_c_fn_<name>, may appear too.
        let quoted = ["'", "`", "\u{2018}", "\u{201c}", "\""];
        let named = quoted.iter().any(|q| said.contains(&format!("{q}{name}")))
            || said.contains(&format!("rv_c_fn_{name}"));
        if named {
            out.push_str(&format!("\n\n  It's about the c fn line for {name}: {file}, line {at}."));
        }
    }
    out
}

/// Does this program call C functions, with `c fn` lines?
pub fn calls_c(c_code: &str) -> bool {
    c_code.contains("\n/* rove-calls-c */\n")
}

/// A built program, ready to run.
pub struct Built {
    pub path: PathBuf,
    /// It calls C, so a crash may be in that C code rather than in Rove.
    pub calls_c: bool,
}

/// Compile for `rove run`, reusing an earlier build of the same program.
pub fn cached_program(source: &Source) -> Result<Built, Failure> {
    let c_code = to_c(source)?;
    let mut hasher = DefaultHasher::new();
    c_code.hash(&mut hasher);
    env!("CARGO_PKG_VERSION").hash(&mut hasher);
    c_compiler()?.hash(&mut hasher);
    for header in own_headers(&c_code) {
        fs::read(header).ok().hash(&mut hasher);
    }
    let dir = cache_dir();
    fs::create_dir_all(&dir)
        .map_err(|e| Failure::Other(format!("Error: couldn't make {}: {e}", dir.display())))?;
    clean_cache(&dir);
    let name = format!("{}-{:016x}{}", stem(&source.path), hasher.finish(), env::consts::EXE_SUFFIX);
    let program = dir.join(name);
    if program.exists() {
        // Mark it as used, so cleaning keeps it.
        let _ = fs::File::options()
            .append(true)
            .open(&program)
            .and_then(|f| f.set_modified(std::time::SystemTime::now()));
    } else {
        // Build under a temporary name, so a half-written file is never run.
        let partial = dir.join(format!("partial-{}-{:016x}", own_id(), hasher.finish()));
        // With C++ there are two compilers, so that's always done whole.
        let cc = c_compiler()?;
        let (folders, links) = c_marks(&c_code);
        let with =
            pieces::With { cc: &cc, flags: &pieces::QUICK, cache: &dir, folders: &folders, links: &links };
        let with_pieces = split_cpp(&c_code).1.is_none() && pieces::compile(&c_code, &partial, &with);
        if !with_pieces {
            compile_c(&c_code, &partial, Speed::Quick)?;
            if !calls_c(&c_code) {
                pieces::give_up(&with);
            }
        }
        fs::rename(&partial, &program)
            .map_err(|e| Failure::Other(format!("Error: couldn't save the program: {e}")))?;
        let _ = fs::remove_file(partial.with_extension("c"));
    }
    Ok(Built { path: program, calls_c: calls_c(&c_code) })
}

/// For the name of a file that's only there while something is built: no
/// other build has the same, in this `rove` or in another.
pub fn own_id() -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

/// The program's own C and C++ headers: the ones its `use c` lines name, and
/// the ones those include in turn. The C code Rove makes has only their
/// names, so a build also depends on what's in these files.
pub fn own_headers(c_code: &str) -> Vec<PathBuf> {
    let folders: Vec<PathBuf> = c_code
        .lines()
        .filter_map(|l| l.strip_prefix("/* rove-include: ")?.strip_suffix(" */"))
        .map(PathBuf::from)
        .collect();
    let wanted = |text: &str, beside: Option<&Path>| -> Vec<PathBuf> {
        text.lines()
            .filter_map(|l| l.trim_start().strip_prefix('#')?.trim_start().strip_prefix("include"))
            .filter_map(|l| l.trim_start().strip_prefix('"')?.split('"').next())
            .filter_map(|name| {
                let mut places = beside.into_iter().chain(folders.iter().map(PathBuf::as_path));
                places.find_map(|folder| folder.join(name).canonicalize().ok().filter(|p| p.is_file()))
            })
            .collect()
    };
    if folders.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut to_read = wanted(c_code, None);
    while let Some(header) = to_read.pop() {
        if found.contains(&header) {
            continue;
        }
        if let Ok(text) = fs::read(&header) {
            to_read.extend(wanted(&String::from_utf8_lossy(&text), header.parent()));
        }
        found.push(header);
    }
    found
}

/// Where `rove run` keeps built programs: one folder per person, so people
/// sharing a computer don't share builds. $ROVE_CACHE overrides it.
fn cache_dir() -> PathBuf {
    if let Some(dir) = env::var_os("ROVE_CACHE") {
        return PathBuf::from(dir);
    }
    let user = env::var("USER").or_else(|_| env::var("USERNAME")).unwrap_or_else(|_| "user".into());
    env::temp_dir().join(format!("rove-cache-{}", user.replace(|c: char| !c.is_ascii_alphanumeric(), "_")))
}

/// Keep the cache small: builds not used for a week are removed, and only
/// the 100 most recently used are kept. One used a moment ago stays anyway:
/// with many `rove`s at work at once, it may be about to start.
fn clean_cache(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    let moment = std::time::Duration::from_secs(15 * 60);
    let week = std::time::Duration::from_secs(7 * 24 * 60 * 60);
    // Rove's own compiled pieces are folders. The ones in use stay.
    let (folders, files): (Vec<_>, Vec<_>) = files.into_iter().partition(|(_, path)| path.is_dir());
    for (modified, path) in folders {
        let ours = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with(pieces::PREFIX));
        if ours && modified.elapsed().is_ok_and(|age| age > week) {
            let _ = fs::remove_dir_all(path);
        }
    }
    // A big program is many compiled files, so more of those are kept.
    let (compiled, programs): (Vec<_>, Vec<_>) =
        files.into_iter().partition(|(_, path)| path.extension().is_some_and(|e| e == "o"));
    for (files, most) in [(compiled, 1000), (programs, 100)] {
        for (i, (modified, path)) in files.iter().enumerate() {
            // A time that hasn't come yet is as new as can be.
            let age = modified.elapsed().unwrap_or_default();
            if age > week || (i >= most && age > moment) {
                let _ = fs::remove_file(path);
            }
        }
    }
}

pub fn stem(path: &Path) -> String {
    path.file_stem().map_or_else(|| "program".into(), |s| s.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::{own_headers, split_cpp};
    use rove_translator::cpp::MARK;

    #[test]
    fn a_program_about_to_start_is_kept() {
        let dir = std::env::temp_dir().join(format!("rove-cleaned-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        for i in 0..150 {
            let new = std::fs::File::create(dir.join(format!("new-{i}"))).unwrap();
            drop(new);
            std::fs::File::create(dir.join(format!("old-{i}"))).unwrap().set_modified(long_ago).unwrap();
        }
        super::clean_cache(&dir);
        let left = |start: &str| {
            let names = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap());
            names.filter(|n| n.starts_with(start)).count()
        };
        assert_eq!((left("new-"), left("old-")), (150, 0));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_build_depends_on_headers_and_the_headers_they_include() {
        let dir = std::env::temp_dir().join(format!("rove-headers-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("more")).unwrap();
        let dir = dir.canonicalize().unwrap();
        std::fs::write(dir.join("a.h"), "#include <stdio.h>\n#  include \"more/b.h\"\n").unwrap();
        std::fs::write(dir.join("more/b.h"), "#include \"../a.h\"\n#include \"gone.h\"\n").unwrap();
        let code = format!("/* rove-include: {} */\n#include \"a.h\"\n#include <math.h>\n", dir.display());
        assert_eq!(own_headers(&code), [dir.join("a.h"), dir.join("more/b.h")]);
        assert!(own_headers("#include \"a.h\"\n").is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_cpp_mark_counts_only_on_its_own_line() {
        let code = format!("int a;\n    \"say {MARK}\",\nint b;\n{MARK}\nextern \"C\" void f(void) {{}}\n");
        let (c, cpp) = split_cpp(&code);
        assert_eq!(c, format!("int a;\n    \"say {MARK}\",\nint b;\n"));
        assert_eq!(cpp, Some("\nextern \"C\" void f(void) {}\n"));
        let plain = format!("int a;\n    \"say {MARK}\",\n");
        assert_eq!(split_cpp(&plain), (plain.as_str(), None));
    }
}
