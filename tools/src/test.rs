//! `rove test`: check that programs do what they should.
//!
//! Three kinds of test, and a file can have them all:
//!
//! - `name.rv` with a `name.out` next to it: what the program prints (then
//!   any error report) must match the .out file exactly.
//! - `test "..."` blocks inside a .rv file, each with `expect` lines. The
//!   program runs with ROVE_TESTING set; see the runtime for what that does.
//! - Functions that promise something, with a `promises` line. The program
//!   calls each with made-up values and looks for one that breaks a promise.
//!
//! A Markdown file (.md) named on the command line, or found in a folder
//! named on it, has each of its Rove examples run and checked: see
//! examples.rs. `--fix` rewrites the output blocks that differ.
//!
//! `rove test FILE '<section>'` runs only the tests inside that section, and
//! `rove test FILE adding` only the tests whose names have "adding" in them.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{fs, io};

use crate::compile;

pub fn run_tests(args: &[String]) -> ExitCode {
    let fix = args.iter().any(|a| a == "--fix");
    let args: Vec<String> = args.iter().filter(|a| *a != "--fix").cloned().collect();
    let args = &args[..];
    let (paths, filters): (Vec<&String>, Vec<&String>) =
        args.iter().partition(|a| Path::new(a.as_str()).exists());
    // A missing file is a mistake to report, not a name to look for.
    if let Some(missing) = filters.iter().find(|f| f.ends_with(".rv") || f.contains('/')) {
        eprintln!("Error: I can't find {missing}");
        return ExitCode::FAILURE;
    }
    let only = filters.first().map(|f| f.as_str());
    let roots: Vec<PathBuf> =
        if paths.is_empty() { vec![PathBuf::from(".")] } else { paths.iter().map(PathBuf::from).collect() };
    let mut files = Vec::new();
    // Files named on the command line are always checked, even with no
    // tests, so a mistake in one is reported instead of skipped.
    let mut named = Vec::new();
    let mut pages = Vec::new();
    for root in &roots {
        if root.is_file() && is_page(root) {
            pages.push(root.clone());
        } else if root.is_file() {
            named.push(root.clone());
        } else if let Err(e) = collect(root, &mut files) {
            eprintln!("Error: couldn't look through {}: {e}", root.display());
            return ExitCode::FAILURE;
        }
    }
    // Pages in a folder are checked only when the folder was named, so a
    // plain `rove test` doesn't run the examples in a README.
    if !paths.is_empty() {
        for root in roots.iter().filter(|r| r.is_dir()) {
            let mut found = Vec::new();
            let _ = collect_pages(root, &mut found);
            pages.extend(found.into_iter().filter(|p| crate::examples::has_examples(p)));
        }
    }
    pages.sort();
    pages.dedup();
    files.retain(|f| (only.is_none() && f.with_extension("out").exists()) || has_test_blocks(f) || has_promises(f));
    files.extend(named.iter().cloned());
    files.sort();
    files.dedup();
    let (mut passed, mut failed) = (0, 0);
    if !pages.is_empty() {
        let mut skipped = 0;
        for page in &pages {
            let (p, f, s) = crate::examples::check_page(page, fix);
            if f == 0 {
                println!("ok      {} ({p} examples)", page.display());
            }
            passed += p;
            failed += f;
            skipped += s;
        }
        if skipped > 0 {
            println!("({skipped} examples marked ignore weren't run)");
        }
    }
    if files.is_empty() && pages.is_empty() {
        println!(
            "No tests found. A test is a .rv file with a .out file next to it, or a block like:\n\n    \
             test \"adding works\":\n        expect add(2, 3) == 5"
        );
        return ExitCode::SUCCESS;
    }

    for (i, file) in files.iter().enumerate() {
        if i % AT_A_TIME == 0 {
            build_side_by_side(&files[i..files.len().min(i + AT_A_TIME)]);
        }
        if only.is_none() && file.with_extension("out").exists() {
            let expected = fs::read_to_string(file.with_extension("out")).unwrap_or_default();
            let (got, _) = output_of(file, None);
            if got == expected {
                passed += 1;
                println!("ok      {}", file.display());
            } else {
                failed += 1;
                println!("FAILED  {}\n--- expected ---\n{expected}--- got ---\n{got}", file.display());
            }
        }
        let has_out = only.is_none() && file.with_extension("out").exists();
        if has_test_blocks(file) || has_promises(file) || (!has_out && named.contains(file)) {
            let (p, f) = test_blocks(file, only, has_out);
            passed += p;
            failed += f;
        }
    }
    println!("\n{passed} passed, {failed} failed");
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// So few that the kept programs still have room for them all.
const AT_A_TIME: usize = 32;

/// Build the programs of these files at the same time, one for each part of
/// the processor, so they are ready when their turn comes. They still run
/// one after another: two tests may use the same file or the same port.
/// A mistake in one is told when its turn comes.
fn build_side_by_side(files: &[PathBuf]) {
    const STACK: usize = 64 * 1024 * 1024;
    let workers = std::thread::available_parallelism().map_or(1, usize::from).min(files.len());
    if workers < 2 || std::env::var_os("ROVE_JS").is_some() {
        return;
    }
    let next = AtomicUsize::new(0);
    let work = || {
        while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
            let _ = compile::load(file).and_then(|source| compile::cached_program(&source));
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..workers {
            // Without another thread, each is built when its turn comes.
            let _ = std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, work);
        }
    });
}

/// Does this file have a `test "..."` block?
fn has_test_blocks(file: &Path) -> bool {
    any_line(file, |l| l.strip_prefix("test").is_some_and(|rest| rest.trim_start().starts_with('"')))
}

/// Does it have a function that needs or promises something?
fn has_promises(file: &Path) -> bool {
    any_line(file, |l| l.strip_prefix("needs ").or(l.strip_prefix("promises ")).is_some_and(starts_a_value))
}

fn any_line(file: &Path, check: impl Fn(&str) -> bool) -> bool {
    fs::read_to_string(file).is_ok_and(|text| text.lines().any(|l| check(l.trim_start())))
}

/// `needs marks.length > 0`, not `needs = 3`.
fn starts_a_value(rest: &str) -> bool {
    rest.trim_start().starts_with(|c: char| c.is_alphanumeric() || "_-({[\"'".contains(c))
}

/// Run a file's test blocks, and try its promises: how many passed and
/// failed. `has_out` says its output was checked already.
fn test_blocks(file: &Path, only: Option<&str>, has_out: bool) -> (usize, usize) {
    let (out, compiled) = output_of(file, Some(only.unwrap_or("")));
    let mut counts = None;
    let mut lines = Vec::new();
    for line in out.lines() {
        match line.strip_prefix("#rove-tests ") {
            Some(rest) => {
                let mut n = rest.split(' ').filter_map(|x| x.parse::<usize>().ok());
                counts = Some((n.next().unwrap_or(0), n.next().unwrap_or(0)));
            }
            None => lines.push(line),
        }
    }
    // A program that is meant to stop, as its .out file says, never gets to
    // trying its promises. That's not a failure.
    if counts.is_none() && has_out && !has_test_blocks(file) {
        return (0, 0);
    }
    println!("{}", file.display());
    for line in &lines {
        println!("  {line}");
    }
    match counts {
        Some((p, f)) => {
            if p + f == 0 && !has_test_blocks(file) && !has_promises(file) {
                println!("  (no tests in this file)");
            } else if p + f == 0 {
                println!("  (no tests matched)");
            }
            (p, f)
        }
        // It stopped outside any test, before the tests were done.
        None if !compiled => {
            println!("  FAILED  the program has a mistake, so no tests ran");
            (0, 1)
        }
        None => {
            println!("  FAILED  the program stopped outside a test, so not all its tests ran");
            (0, 1)
        }
    }
}

fn is_page(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "md")
}

fn collect_pages(dir: &Path, pages: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if !path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.') || n == "target" || n == "rove_packages") {
                collect_pages(&path, pages)?;
            }
        } else if is_page(&path) {
            pages.push(path);
        }
    }
    Ok(())
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if !path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.') || n == "target") {
                collect(&path, files)?;
            }
        } else if crate::compile::is_rove_file(&path) {
            files.push(path);
        }
    }
    Ok(())
}

/// What the program prints, then what it reports, as one text.
/// With `testing`, the program runs its test blocks (only those matching
/// the text in it, if any).
/// The second part is false when it couldn't be compiled.
fn output_of(file: &Path, testing: Option<&str>) -> (String, bool) {
    let source = match compile::load(file) {
        Ok(source) => source,
        Err(why) => return (why.to_string() + "\n", false),
    };
    if std::env::var_os("ROVE_JS").is_some() {
        return js_output_of(file, &source, testing);
    }
    let program = match compile::cached_program(&source) {
        Ok(program) => program,
        Err(why) => return (why.to_string() + "\n", false),
    };
    let dir = file.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut command = Command::new(&program.path);
    command.current_dir(dir).stdin(Stdio::null());
    if let Some(only) = testing {
        command.env("ROVE_TESTING", "1").env("ROVE_TEST_ONLY", only).envs(compile::for_tests(&source));
    }
    match command.output() {
        Ok(out) => {
            let mut text =
                String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
            if let Some(report) = crate::crash_report(out.status, program.calls_c) {
                text.push_str(&report);
                text.push('\n');
            }
            (text, true)
        }
        Err(e) => (format!("Error: couldn't start the program: {e}\n"), true),
    }
}

/// The same as output_of, with the program built as JavaScript and run by node.
fn js_output_of(file: &Path, source: &compile::Source, testing: Option<&str>) -> (String, bool) {
    let js = match compile::to_js(source).and_then(|js| compile::node().map(|node| (js, node))) {
        Ok(both) => both,
        Err(why) => return (why.to_string() + "\n", false),
    };
    let (js, node) = js;
    let dir = file.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let temp = std::env::temp_dir().join(format!("rove-js-test-{}-{}.cjs", std::process::id(), compile::stem(file)));
    if let Err(e) = std::fs::write(&temp, js) {
        return (format!("Error: couldn't write {}: {e}\n", temp.display()), false);
    }
    let mut command = Command::new(node);
    command.arg(&temp).current_dir(dir).stdin(Stdio::null());
    if let Some(only) = testing {
        command.env("ROVE_TESTING", "1").env("ROVE_TEST_ONLY", only).envs(compile::for_tests(source));
    }
    let result = match command.output() {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
            (text, true)
        }
        Err(e) => (format!("Error: couldn't start node: {e}\n"), true),
    };
    let _ = std::fs::remove_file(&temp);
    result
}
