//! Rove's own C, compiled once and kept, so `rove run` after an edit only
//! compiles the program.
//!
//! Every program starts with the runtime (`library/runtime/rove.c`), and
//! compiling it again was most of the wait. So the first `rove run` splits
//! it in two:
//!
//! - `runtime-1.c` to `runtime-4.c`, which hold all of the runtime between
//!   them, compiled at the same time;
//! - `runtime.h`, what a program needs to use it: the types, the macros,
//!   the short `inline` functions, and a line for each other function and
//!   variable. The C compiler reads it ahead of time (`runtime.h.gch`).
//!
//! The files and packages a program is made of are kept too: see files.rs.
//!
//! `rove build` still compiles everything together: that's a little faster
//! when it runs, and leaves out what the program doesn't use. Only a big
//! program is taken apart there too, as it would take half a minute.
//!
//! None of this can stop a program from running: if any part fails, the
//! program is compiled whole, as before.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::fs;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use rove_library::RUNTIME_C;

use crate::files::Files;

// The pieces are for every program, so they allow operators on types.
pub const QUICK: [&str; 5] = ["-O1", "-w", "-std=gnu11", "-ffp-contract=off", "-DRV_OPERATORS"];
pub const FULL: [&str; 5] = ["-O2", "-w", "-std=gnu11", "-ffp-contract=off", "-DRV_OPERATORS"];
/// Every folder of pieces starts with this.
pub const PREFIX: &str = "runtime-";
/// In place of the pieces, when this C compiler can't use them.
const WHOLE: &str = "compile-whole";
/// The runtime itself, in parts that are compiled at the same time.
const OBJECTS: [&str; 4] = ["runtime-1.o", "runtime-2.o", "runtime-3.o", "runtime-4.o"];

pub fn runtime_objects(pieces: &Path) -> Vec<PathBuf> {
    OBJECTS.iter().map(|o| pieces.join(o)).collect()
}

/// How to compile everything: the C compiler, its flags, the folders to look
/// for headers in and the libraries to link.
pub struct With<'a> {
    pub cc: &'a str,
    pub flags: &'a [&'a str],
    pub cache: &'a Path,
    pub folders: &'a [String],
    pub links: &'a [String],
}

/// The program's own part of the C, without the runtime, and the marks for
/// `use c` headers that can come before the runtime.
fn program_in(c_code: &str) -> Option<(&str, &str)> {
    let marks = c_code.lines().take_while(|l| l.starts_with("/* rove-include: ")).map(|l| l.len() + 1).sum();
    let (marks, code) = c_code.split_at(marks);
    let code = code.strip_prefix(rove_translator::OPERATORS_MARK).unwrap_or(code);
    Some((marks, code.strip_prefix(RUNTIME_C)?))
}

/// Compile the program in `c_code` to `output` for `rove run`, with the kept
/// pieces. False means it didn't work, and the program should be compiled
/// whole.
pub fn compile(c_code: &str, output: &Path, with: &With) -> bool {
    let Some((marks, program)) = program_in(c_code) else { return false };
    let Some(pieces) = ready(with) else { return false };
    if let Some(files) = Files::of(marks, program) {
        let whole = with.cache.join(format!("apart-{:016x}.whole", files.hash(&pieces, with)));
        if !whole.exists() {
            if files.compile(output, &pieces, with) {
                return true;
            }
            // Something about these files needs them to be compiled together.
            // If that works, don't try again for every edit.
            let worked = one_file(program, output, &pieces, with, &[]);
            if worked {
                let _ = fs::write(whole, "");
            }
            return worked;
        }
    }
    one_file(program, output, &pieces, with, &[])
}

/// The same for `rove build`, when a program is so big that compiling it
/// whole takes long. A smaller one is better off whole: it runs a little
/// faster.
pub fn compile_big(c_code: &str, output: &Path, with: &With) -> bool {
    let Some((marks, program)) = program_in(c_code) else { return false };
    if program.lines().count() < BIG {
        return false;
    }
    let Some(files) = Files::of(marks, program) else { return false };
    let Some(pieces) = ready(with) else { return false };
    files.compile(output, &pieces, with)
}

/// Lines of C, without the runtime.
const BIG: usize = 10_000;

/// Compile what's left of the program and join it with everything kept.
pub fn one_file(program: &str, output: &Path, pieces: &Path, with: &With, kept: &[PathBuf]) -> bool {
    let c_path = output.with_extension("c");
    fs::write(&c_path, program).is_ok()
        && quietly(
            Command::new(with.cc)
                .args(with.flags)
                .args(with.folders)
                .arg("-include")
                .arg(pieces.join("runtime.h"))
                .arg("-o")
                .arg(output)
                .arg(&c_path)
                .args(kept)
                .args(runtime_objects(pieces))
                .args(with.links)
                .args(["-lm", "-lpthread"]),
        )
}

/// The program compiled whole but not with the pieces, so this C compiler
/// can't use them: don't try again for every edit.
pub fn give_up(with: &With) {
    let folder = folder(with);
    let _ = fs::create_dir_all(&folder).and_then(|()| fs::write(folder.join(WHOLE), ""));
}

fn folder(with: &With) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    RUNTIME_C.hash(&mut hasher);
    env!("CARGO_PKG_VERSION").hash(&mut hasher);
    with.flags.hash(&mut hasher);
    with.cc.hash(&mut hasher);
    with.cache.join(format!("{PREFIX}{:016x}", hasher.finish()))
}

/// The folder with the pieces, made now if this is the first time.
fn ready(with: &With) -> Option<PathBuf> {
    // `rove test` builds side by side: whoever comes first makes them.
    static MAKING: Mutex<()> = Mutex::new(());
    let _one_at_a_time = MAKING.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = folder(with);
    if folder.join(WHOLE).exists() {
        return None;
    }
    if !(folder.join("runtime.h.gch").exists() && runtime_objects(&folder).iter().all(|o| o.exists())) {
        make(with, &folder)?;
    }
    // Mark it as used, so cleaning keeps it.
    let _ = fs::File::open(&folder).and_then(|f| f.set_modified(SystemTime::now()));
    Some(folder)
}

/// Every file is made under a temporary name and then given its own, so
/// another `rove run` at the same moment never sees half of one. (clang
/// remembers where the header was, so the folder itself can't move.)
fn make(with: &With, folder: &Path) -> Option<()> {
    fs::create_dir_all(folder).ok()?;
    let id = std::process::id();
    let partial = |name: &str| folder.join(format!("partial-{id}-{name}"));
    let (header, bodies) = split_into(RUNTIME_C, OBJECTS.len());
    let write = |name: &str, text: String| {
        fs::write(partial(name), text).and_then(|()| fs::rename(partial(name), folder.join(name))).ok()
    };
    if !folder.join("runtime.h").exists() {
        write("runtime.h", header)?;
    }
    let mut jobs = vec![("runtime.h.gch", "runtime.h", vec!["-x", "c-header"])];
    let sources: Vec<String> = OBJECTS.iter().map(|o| o.replace(".o", ".c")).collect();
    for ((source, object), body) in sources.iter().zip(OBJECTS).zip(bodies) {
        write(source, body)?;
        jobs.push((object, source, vec!["-c"]));
    }
    let made = std::thread::scope(|scope| {
        let running: Vec<_> = jobs
            .iter()
            .map(|(made, from, how)| {
                let mut command = Command::new(with.cc);
                command.args(with.flags).args(how).arg(folder.join(from)).arg("-o").arg(partial(made));
                scope.spawn(move || quietly(&mut command))
            })
            .collect();
        running.into_iter().fold(true, |good, job| job.join().unwrap_or(false) && good)
    });
    if !made {
        return None;
    }
    // The header last: once it's there, so is everything else.
    for (name, _, _) in jobs.iter().rev() {
        fs::rename(partial(name), folder.join(name)).ok()?;
    }
    Some(())
}

pub fn quietly(command: &mut Command) -> bool {
    run_compiler(command).is_ok_and(|o| o.status.success())
}

/// Run a C compiler. clang allows only 256 brackets inside each other unless
/// it's asked for more, and a sum of 300 parts has more in C. gcc has no
/// limit and refuses the flag, so it's only added once clang asks for it.
/// A chain in Rove has at most 1000 parts.
pub fn run_compiler(command: &mut Command) -> std::io::Result<Output> {
    command.stdin(Stdio::null());
    let first = command.output()?;
    if first.status.success() || !String::from_utf8_lossy(&first.stderr).contains("-fbracket-depth") {
        return Ok(first);
    }
    command.arg("-fbracket-depth=8192");
    if !cfg!(unix) {
        return command.output();
    }
    // That deep, clang also needs a bigger stack than the usual 8 MB.
    // 65520 KB is the most a Mac gives.
    Command::new("sh")
        .args(["-c", "ulimit -s 65520 2>/dev/null; exec \"$0\" \"$@\""])
        .arg(command.get_program())
        .args(command.get_args())
        .stdin(Stdio::null())
        .output()
}

/// Some C as a header for whatever uses it, and as a file of its own.
pub fn split(code: &str) -> (String, String) {
    let (header, mut bodies) = split_into(code, 1);
    (header, bodies.remove(0))
}

/// Some C as files of about `size` lines each, to compile at the same time.
/// Where one ends depends only on what comes before it, so a change near the
/// end of the program leaves the first files as they were.
pub fn split_by_size(code: &str, size: usize) -> Vec<String> {
    let mut start = 0;
    let (_, bodies) = split_with(code, 1, |line, part, is_function| {
        // Everything is named before the first function, in one place.
        if is_function && start == 0 {
            start = line;
        }
        if is_function && line - start >= size {
            start = line;
            return part + 1;
        }
        part
    });
    bodies
}

/// The same as [`split`], with what the functions do and what the variables
/// start as shared out over `parts` files. Each file has the rest as the
/// header does.
fn split_into(code: &str, parts: usize) -> (String, Vec<String>) {
    let lines = code.lines().count();
    split_with(code, parts, |line, _, _| line * parts / lines)
}

/// `part_of` picks the file for what starts at a line, given the one before
/// it and whether it's a function with its code. It can name one more file
/// than there are.
///
/// This leans on how rove.c is laid out: everything at the top level starts
/// at the edge of the line, and a function or a struct ends with a `}` there.
fn split_with(
    code: &str,
    parts: usize,
    mut part_of: impl FnMut(usize, usize, bool) -> usize,
) -> (String, Vec<String>) {
    let lines: Vec<&str> = code.lines().collect();
    let mut header = Vec::<String>::new();
    let mut bodies = vec![Vec::<String>::new(); parts];
    let mut part = 0;
    let everywhere = |header: &mut Vec<String>, bodies: &mut Vec<Vec<String>>, line: &str| {
        for file in bodies.iter_mut().chain([header]) {
            file.push(line.into());
        }
    };
    // What one part has, the others only hear about.
    let in_one = |header: &mut Vec<String>, bodies: &mut Vec<Vec<String>>, part: usize, said: String, whole: String| {
        if part == bodies.len() {
            bodies.push(header.clone());
        }
        for (at, body) in bodies.iter_mut().enumerate() {
            body.push(if at == part { whole.clone() } else { said.clone() });
        }
        header.push(said);
    };
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let is_static = line.starts_with("static ") && !line.starts_with("static inline ");
        if !is_static && !starts_function(line) {
            // Types, macros, inline functions: the same in both.
            everywhere(&mut header, &mut bodies, line);
            i += 1;
            continue;
        }
        // Up to the end of the first part: a `;` or a bracket.
        let mut end = i;
        while !ends_part(lines[end]) && end + 1 < lines.len() {
            end += 1;
        }
        let first = lines[i..=end].join("\n");
        let shared = first.strip_prefix("static ").unwrap_or(&first).to_string();
        let opens = without_comment(lines[end]).ends_with('{');
        let close = |from: usize| (from..lines.len()).find(|&n| lines[n].starts_with('}')).unwrap_or(lines.len() - 1);
        let name_part = first.split(['=', '{', ';']).next().unwrap_or("");
        // `int f(` is a function; `int (*f)(` is a variable that holds one.
        let before = name_part.split_once('(').map_or("", |(before, _)| before);
        if before.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
            // The header only says that it exists.
            let said = format!("{};", shared.split('{').next().unwrap_or("").trim_end().trim_end_matches(';'));
            let mut whole = shared;
            if opens {
                let last = close(end + 1);
                whole = format!("{whole}\n{}", lines[end + 1..=last].join("\n"));
                end = last;
            }
            part = part_of(i, part, opens);
            in_one(&mut header, &mut bodies, part, said, whole);
        } else if is_constant(line) {
            // A table that never changes: each side has its own.
            while !without_comment(lines[end]).ends_with(';') {
                end += 1;
            }
            for l in &lines[i..=end] {
                everywhere(&mut header, &mut bodies, l);
            }
        } else {
            let whole = if opens {
                end = close(end + 1);
                lines[i..=end].join("\n")["static ".len()..].to_string()
            } else {
                shared
            };
            let said = format!("extern {}", if opens { whole.clone() } else { without_values(&whole) });
            part = part_of(i, part, false);
            in_one(&mut header, &mut bodies, part, said, whole);
        }
        i = end + 1;
    }
    let text = |lines: Vec<String>| lines.join("\n") + "\n";
    (text(header), bodies.into_iter().map(text).collect())
}

/// `void rv_thing(int x) {`: a function that isn't static.
fn starts_function(line: &str) -> bool {
    let plain = line.starts_with(|c: char| c.is_ascii_lowercase())
        && !["typedef", "struct", "enum", "extern", "static"].iter().any(|w| line.starts_with(w));
    let line = without_comment(line);
    plain && line.contains('(') && (line.ends_with('{') || line.ends_with('}'))
}

fn without_comment(line: &str) -> &str {
    line.split("/*").next().unwrap_or(line).trim_end()
}

fn ends_part(line: &str) -> bool {
    without_comment(line).ends_with([';', '{', '}'])
}

/// `static const int days[] = ...` or `static const char *const names[]`,
/// but not `static const char *name`, which can point to something else.
fn is_constant(line: &str) -> bool {
    line.contains("*const ") || (line.starts_with("static const ") && !line.contains('*'))
}

/// `int a = 0, *b = NULL;` without what they start as.
fn without_values(line: &str) -> String {
    let mut out = String::new();
    let (mut depth, mut skipping) = (0, false);
    for c in without_comment(line).chars() {
        match c {
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth -= 1,
            '=' if depth == 0 => skipping = true,
            ',' | ';' if depth == 0 => skipping = false,
            _ => {}
        }
        if !skipping {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_function_and_a_variable() {
        let (header, body) = split(
            "typedef int T;\nstatic T *a = NULL, b[2] = {1, 2}; /* why */\nstatic const T c[] = {1};\n\
             static inline T d(void) { return 1; }\nstatic T e(T (*x)(void),\n           T y) {\n    return x;\n}\nvoid f(void) { }\n",
        );
        assert_eq!(
            header,
            "typedef int T;\nextern T *a , b[2] ;\nstatic const T c[] = {1};\nstatic inline T d(void) { return 1; }\n\
             T e(T (*x)(void),\n           T y);\nvoid f(void);\n"
        );
        assert!(body.contains("\nT e(T (*x)(void),\n           T y) {\n    return x;\n}\nvoid f(void) { }\n"), "{body}");
    }

    #[test]
    fn a_long_file_becomes_several() {
        let code = "static int a = 1;\nint f(void);\nint f(void) {\n    return a;\n}\nint g(void) {\n    return f();\n}\n";
        assert_eq!(split_by_size(code, 100).len(), 1);
        assert_eq!(
            split_by_size(code, 3),
            [
                "int a = 1;\nint f(void);\nint f(void) {\n    return a;\n}\nint g(void);\n",
                "extern int a ;\nint f(void);\nint f(void);\nint g(void) {\n    return f();\n}\n",
            ]
        );
        // A change at the end leaves the first as it was.
        let changed = code.replace("return f()", "return f() + 1");
        assert_eq!(split_by_size(code, 3)[0], split_by_size(&changed, 3)[0]);
    }

    /// Whoever changes rove.c finds out here if the pieces stop working:
    /// `rove run` would only get slower, without a word.
    #[test]
    fn the_runtime_comes_apart_and_goes_together() {
        let Some(cc) = ["cc", "clang", "gcc"].into_iter().find(|c| Command::new(c).arg("--version").output().is_ok())
        else {
            return;
        };
        let cache = std::env::temp_dir().join(format!("rove-pieces-{}", std::process::id()));
        fs::create_dir_all(&cache).unwrap();
        let program = format!("{RUNTIME_C}\nint main(void) {{ return rv_whole(3).as.i; }}\n");
        let output = cache.join("p");
        let with = With { cc, flags: &QUICK, cache: &cache, folders: &[], links: &[] };
        assert!(compile(&program, &output, &with), "the pieces in {} don't work", cache.display());
        assert_eq!(Command::new(&output).status().unwrap().code(), Some(3));
        fs::remove_dir_all(&cache).unwrap();
    }
}
