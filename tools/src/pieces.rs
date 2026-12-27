//! Rove's own C, compiled once and kept, so `rove run` after an edit only
//! compiles the program.
//!
//! Every program starts with the runtime (`library/runtime/rove.c`), and
//! compiling it again was most of the wait. So the first `rove run` splits
//! it in two:
//!
//! - `runtime.c`, the whole runtime, compiled to `runtime.o`;
//! - `runtime.h`, what a program needs to use it: the types, the macros,
//!   the short `inline` functions, and a line for each other function and
//!   variable. The C compiler reads it ahead of time (`runtime.h.gch`).
//!
//! `rove build` still compiles everything together: that's a little faster
//! when it runs, and leaves out what the program doesn't use.
//!
//! None of this can stop a program from running: if any part fails, the
//! program is compiled whole, as before.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::fs;

use rove_library::RUNTIME_C;

// The pieces are for every program, so they allow operators on types.
const FLAGS: [&str; 5] = ["-O1", "-w", "-std=gnu11", "-ffp-contract=off", "-DRV_OPERATORS"];
/// Every folder of pieces starts with this.
pub const PREFIX: &str = "runtime-";
/// In place of the pieces, when this C compiler can't use them.
const WHOLE: &str = "compile-whole";

/// Compile the program in `c_code` to `output` with the kept pieces. False
/// means it didn't work, and the program should be compiled whole.
pub fn compile(cc: &str, c_code: &str, output: &Path, cache: &Path, folders: &[String], links: &[String]) -> bool {
    // Marks for `use c` headers can come before the runtime.
    let marks = c_code.lines().take_while(|l| l.starts_with("/* rove-include: ")).map(|l| l.len() + 1).sum();
    let code = &c_code[marks..];
    let code = code.strip_prefix(rove_translator::OPERATORS_MARK).unwrap_or(code);
    let Some(program) = code.strip_prefix(RUNTIME_C) else { return false };
    let Some(pieces) = ready(cc, cache) else { return false };
    let c_path = output.with_extension("c");
    fs::write(&c_path, program).is_ok()
        && quietly(
            Command::new(cc)
                .args(FLAGS)
                .args(folders)
                .arg("-include")
                .arg(pieces.join("runtime.h"))
                .arg("-o")
                .arg(output)
                .arg(&c_path)
                .arg(pieces.join("runtime.o"))
                .args(links)
                .args(["-lm", "-lpthread"]),
        )
}

/// The program compiled whole but not with the pieces, so this C compiler
/// can't use them: don't try again for every edit.
pub fn give_up(cc: &str, cache: &Path) {
    let folder = folder(cc, cache);
    let _ = fs::create_dir_all(&folder).and_then(|()| fs::write(folder.join(WHOLE), ""));
}

fn folder(cc: &str, cache: &Path) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    RUNTIME_C.hash(&mut hasher);
    env!("CARGO_PKG_VERSION").hash(&mut hasher);
    FLAGS.hash(&mut hasher);
    cc.hash(&mut hasher);
    cache.join(format!("{PREFIX}{:016x}", hasher.finish()))
}

/// The folder with the pieces, made now if this is the first time.
fn ready(cc: &str, cache: &Path) -> Option<PathBuf> {
    let folder = folder(cc, cache);
    if folder.join(WHOLE).exists() {
        return None;
    }
    if !(folder.join("runtime.o").exists() && folder.join("runtime.h.gch").exists()) {
        make(cc, &folder)?;
    }
    // Mark it as used, so cleaning keeps it.
    let _ = fs::File::open(&folder).and_then(|f| f.set_modified(std::time::SystemTime::now()));
    Some(folder)
}

/// Every file is made under a temporary name and then given its own, so
/// another `rove run` at the same moment never sees half of one. (clang
/// remembers where the header was, so the folder itself can't move.)
fn make(cc: &str, folder: &Path) -> Option<()> {
    fs::create_dir_all(folder).ok()?;
    let id = std::process::id();
    let partial = |name: &str| folder.join(format!("partial-{id}-{name}"));
    let (header, body) = split(RUNTIME_C);
    for (name, text) in [("runtime.h", header), ("runtime.c", body)] {
        if !folder.join(name).exists() {
            fs::write(partial(name), text).ok()?;
            fs::rename(partial(name), folder.join(name)).ok()?;
        }
    }
    let mut compiling = Command::new(cc)
        .args(FLAGS)
        .arg("-c")
        .arg(folder.join("runtime.c"))
        .arg("-o")
        .arg(partial("runtime.o"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let read_ahead = quietly(
        Command::new(cc)
            .args(FLAGS)
            .args(["-x", "c-header"])
            .arg(folder.join("runtime.h"))
            .arg("-o")
            .arg(partial("runtime.h.gch")),
    );
    let compiled = compiling.wait().is_ok_and(|s| s.success());
    if !(read_ahead && compiled) {
        return None;
    }
    for name in ["runtime.o", "runtime.h.gch"] {
        fs::rename(partial(name), folder.join(name)).ok()?;
    }
    Some(())
}

fn quietly(command: &mut Command) -> bool {
    command.stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// The runtime as a header for programs, and as a file of its own.
///
/// This leans on how rove.c is laid out: everything at the top level starts
/// at the edge of the line, and a function or a struct ends with a `}` there.
fn split(runtime: &str) -> (String, String) {
    let lines: Vec<&str> = runtime.lines().collect();
    let (mut header, mut body) = (Vec::<String>::new(), Vec::<String>::new());
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let is_static = line.starts_with("static ") && !line.starts_with("static inline ");
        if !is_static && !starts_function(line) {
            // Types, macros, inline functions: the same in both.
            header.push(line.into());
            body.push(line.into());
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
            header.push(format!("{};", shared.split('{').next().unwrap_or("").trim_end().trim_end_matches(';')));
            body.push(shared);
            if opens {
                let last = close(end + 1);
                body.extend(lines[end + 1..=last].iter().map(|l| l.to_string()));
                end = last;
            }
        } else if is_constant(line) {
            // A table that never changes: each side has its own.
            while !without_comment(lines[end]).ends_with(';') {
                end += 1;
            }
            for l in &lines[i..=end] {
                header.push(l.to_string());
                body.push(l.to_string());
            }
        } else {
            let whole = if opens {
                end = close(end + 1);
                lines[i..=end].join("\n")["static ".len()..].to_string()
            } else {
                shared
            };
            header.push(format!("extern {}", if opens { whole.clone() } else { without_values(&whole) }));
            body.push(whole);
        }
        i = end + 1;
    }
    (header.join("\n") + "\n", body.join("\n") + "\n")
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
        assert!(compile(cc, &program, &output, &cache, &[], &[]), "the pieces in {} don't work", cache.display());
        assert_eq!(Command::new(&output).status().unwrap().code(), Some(3));
        fs::remove_dir_all(&cache).unwrap();
    }
}
