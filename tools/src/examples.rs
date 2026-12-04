//! `rove test` on Markdown: run every Rove example in a book or docs page
//! and check what it prints.
//!
//! A ```rove block runs as main.rv. If the next fenced block is ```output,
//! what the program prints must match it. Words after `rove` in the fence
//! change what is checked:
//!
//!     ignore        not run (code for features that are coming later)
//!     check         only `rove check` must pass (servers, programs that wait)
//!     error         `rove check` must fail; the report must match the output block
//!     stops         `rove run` must stop with a "Stopped:" report
//!     test          run `rove test main.rv` instead of `rove run`
//!     exit=N        the command must end with exit code N (like a failing test)
//!     file=NAME     write this block to NAME next to main.rv instead of running it
//!     name=NAME     run the block as NAME instead of main.rv
//!     stdin=TEXT    type TEXT in (\n for a new line)
//!     args=WORDS    words after the program's name
//!     needs=PKG     run `rove add PKG` first
//!
//! A ```console tested block runs each `$ command` line in the page's
//! folder (with `rove` on the PATH) and checks what it prints against the
//! lines under it.
//!
//! Each page runs in a folder of its own, so a file= block is seen by the
//! blocks after it on the same page. `--fix` rewrites output blocks that
//! differ with what the program printed.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// One fenced block: its language, the words after it, its lines, and the
/// line (counting from 0) its code starts on.
struct Block {
    lang: String,
    info: String,
    code: String,
    start: usize,
}

fn blocks(md: &str) -> Vec<Block> {
    let lines: Vec<&str> = md.split('\n').collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let fence = lines[i].strip_prefix("```").filter(|rest| !rest.is_empty() && !rest.starts_with(' '));
        if let Some(rest) = fence {
            let lang = rest.split_whitespace().next().unwrap_or("").to_string();
            let info = rest[lang.len()..].trim().to_string();
            let start = i + 1;
            let mut j = start;
            while j < lines.len() && !lines[j].starts_with("```") {
                j += 1;
            }
            out.push(Block { lang, info, code: lines[start..j.min(lines.len())].join("\n"), start });
            i = j + 1;
        } else {
            i += 1;
        }
    }
    out
}

/// The words after the language: `stdin="a b"` and `test` become
/// {"stdin": "a b", "test": ""}.
fn options(info: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut rest = info.trim();
    while !rest.is_empty() {
        let end = rest.find(|c: char| c == ' ' || c == '=').unwrap_or(rest.len());
        let key = rest[..end].to_string();
        rest = &rest[end..];
        if let Some(after) = rest.strip_prefix('=') {
            let (value, left) = if let Some(quoted) = after.strip_prefix('"') {
                let close = quoted.find('"').unwrap_or(quoted.len());
                (&quoted[..close], quoted.get(close + 1..).unwrap_or(""))
            } else {
                let close = after.find(' ').unwrap_or(after.len());
                (&after[..close], &after[close..])
            };
            out.insert(key, value.to_string());
            rest = left;
        } else {
            out.insert(key, String::new());
        }
        rest = rest.trim_start();
    }
    out
}

/// Lines without spaces at their ends, and no empty lines at either end.
fn tidy(text: &str) -> String {
    text.trim_matches('\n')
        .split('\n')
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim_matches('\n')
        .to_string()
}

/// Run a command for at most a minute; what it printed (both streams) and
/// its exit code, or None if it ran out of time.
fn run_for(mut command: Command, input: &str) -> (String, Option<i32>) {
    let out_path = std::env::temp_dir().join(format!("rove-example-{}.out", std::process::id()));
    let Ok(out_file) = fs::File::create(&out_path) else {
        return ("couldn't make a file for the output".into(), Some(1));
    };
    let err_file = out_file.try_clone().expect("a file can be shared");
    command.stdin(Stdio::piped()).stdout(out_file).stderr(err_file);
    let Ok(mut child) = command.spawn() else { return ("couldn't start it".into(), Some(1)) };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    let began = Instant::now();
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status.code().unwrap_or(-1)),
            Ok(None) if began.elapsed() > Duration::from_secs(60) => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            _ => std::thread::sleep(Duration::from_millis(5)),
        }
    };
    let bytes = fs::read(&out_path).unwrap_or_default();
    let _ = fs::remove_file(&out_path);
    let mut got = String::from_utf8_lossy(&bytes[..bytes.len().min(200_000)]).into_owned();
    if code.is_none() {
        got.push_str("\n(timed out)");
    }
    (got, code)
}

fn rove_command(work: &Path) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap_or_else(|_| PathBuf::from("rove")));
    command.current_dir(work);
    command
}

fn show_difference(where_: &str, problems: &str, expected: &str, got: &str) {
    println!("FAILED  {where_} ({problems})");
    println!("  --- expected");
    for line in expected.split('\n') {
        println!("  {line}");
    }
    println!("  --- got");
    for line in got.split('\n') {
        println!("  {line}");
    }
}

/// For a page inside a package's own folder (a folder holding a .rv file
/// named like the folder, as `web/web.rv`), $ROVE_PATH with the folder
/// around the package added, so the page's examples can `use` the package
/// they describe. The examples run in a folder of their own, where the
/// package couldn't be found otherwise.
fn own_package_path(page: &Path) -> Option<std::ffi::OsString> {
    let page = page.canonicalize().ok()?;
    let package = page.ancestors().skip(1).find(|dir| {
        dir.file_name().is_some_and(|name| {
            let name = name.to_string_lossy();
            ["rv", "rove"].iter().any(|ext| dir.join(format!("{name}.{ext}")).is_file())
        })
    })?;
    let mut paths = vec![package.parent()?.to_path_buf()];
    paths.extend(std::env::var_os("ROVE_PATH").iter().flat_map(std::env::split_paths));
    std::env::join_paths(paths).ok()
}

/// Check every example on one page. How many passed, failed and weren't run.
pub fn check_page(page: &Path, fix: bool) -> (usize, usize, usize) {
    let Ok(text) = fs::read_to_string(page) else {
        println!("FAILED  {}: couldn't read it", page.display());
        return (0, 1, 0);
    };
    let work = std::env::temp_dir().join(format!("rove-page-{}-{}", std::process::id(), page_tag(page)));
    let _ = fs::remove_dir_all(&work);
    if fs::create_dir_all(&work).is_err() {
        println!("FAILED  {}: couldn't make a folder to run it in", page.display());
        return (0, 1, 0);
    }
    let package_path = own_package_path(page);
    let all = blocks(&text);
    let (mut passed, mut failed, mut skipped) = (0, 0, 0);
    let mut fixes: Vec<(usize, usize, String)> = Vec::new();
    for (n, block) in all.iter().enumerate() {
        let where_ = format!("{}:{}", page.display(), block.start);
        if block.lang == "console" && block.info.split_whitespace().any(|w| w == "tested") {
            let (p, f) = console(&work, &block.code, &where_);
            passed += p;
            failed += f;
            continue;
        }
        if block.lang != "rove" {
            continue;
        }
        let o = options(&block.info);
        if o.contains_key("ignore") {
            skipped += 1;
            continue;
        }
        if let Some(name) = o.get("file") {
            let path = work.join(name);
            if let Some(folder) = path.parent() {
                let _ = fs::create_dir_all(folder);
            }
            let _ = fs::write(path, format!("{}\n", block.code));
            continue;
        }
        if let Some(packages) = o.get("needs") {
            for package in packages.split(',') {
                if !work.join("rove_packages").join(package).is_dir() {
                    let mut add = rove_command(&work);
                    add.args(["add", package]);
                    let _ = run_for(add, "");
                }
            }
        }
        let expected = all.get(n + 1).filter(|b| b.lang == "output");
        let name = o.get("name").cloned().unwrap_or_else(|| "main.rv".to_string());
        let _ = fs::write(work.join(&name), format!("{}\n", block.code));
        let mut command = rove_command(&work);
        if let Some(path) = &package_path {
            command.env("ROVE_PATH", path);
        }
        if o.contains_key("error") || o.contains_key("check") {
            command.args(["check", &name]);
        } else if o.contains_key("test") {
            command.args(["test", &name]);
        } else {
            command.args(["run", &name]);
            if let Some(words) = o.get("args") {
                command.args(words.split_whitespace());
            }
        }
        let input = o.get("stdin").map(|s| s.replace("\\n", "\n")).unwrap_or_default();
        let (got, code) = run_for(command, &input);
        let code = code.unwrap_or(-1);
        let mut problems = Vec::new();
        if o.contains_key("error") {
            if code == 0 || !got.starts_with("Error:") {
                problems.push("expected an Error: before running".to_string());
            }
        } else if o.contains_key("stops") {
            if code == 0 || !got.contains("Stopped:") {
                problems.push("expected the program to stop with Stopped:".to_string());
            }
        } else if let Some(want) = o.get("exit") {
            if want.parse::<i32>().ok() != Some(code) {
                problems.push(format!("expected exit code {want}, got {code}"));
            }
        } else if code != 0 {
            problems.push(format!("exit code {code}"));
        }
        if let Some(expected) = expected {
            if !o.contains_key("check") && tidy(&got) != tidy(&expected.code) {
                problems.push("output differs".to_string());
            }
        }
        if problems.is_empty() {
            passed += 1;
            continue;
        }
        failed += 1;
        let want = expected.map(|b| b.code.as_str()).unwrap_or("");
        show_difference(&where_, &problems.join(", "), want, &got);
        if let (true, Some(expected), true) = (fix, expected, problems == ["output differs"]) {
            fixes.push((expected.start, expected.code.split('\n').count(), tidy(&got)));
        }
    }
    if !fixes.is_empty() {
        let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
        fixes.sort_by(|a, b| b.0.cmp(&a.0));
        for (start, count, new) in &fixes {
            lines.splice(*start..*start + *count, new.split('\n').map(String::from));
        }
        if fs::write(page, lines.join("\n")).is_ok() {
            println!("  (--fix: rewrote {} output block(s) in {})", fixes.len(), page.display());
        }
    }
    let _ = fs::remove_dir_all(&work);
    (passed, failed, skipped)
}

/// A ```console tested block: each `$ command` and the lines it should print.
fn console(work: &Path, code: &str, where_: &str) -> (usize, usize) {
    let mut steps: Vec<(String, Vec<&str>)> = Vec::new();
    for line in code.split('\n') {
        if let Some(command) = line.strip_prefix("$ ") {
            steps.push((command.to_string(), Vec::new()));
        } else if let Some(step) = steps.last_mut() {
            step.1.push(line);
        }
    }
    let rove_folder = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let path = match (rove_folder, std::env::var_os("PATH")) {
        (Some(folder), Some(old)) => {
            std::env::join_paths(std::iter::once(folder).chain(std::env::split_paths(&old))).unwrap_or(old)
        }
        (_, old) => old.unwrap_or_default(),
    };
    let (mut passed, mut failed) = (0, 0);
    for (command, want) in steps {
        let mut shell = Command::new("bash");
        shell.args(["-c", &command]).current_dir(work).env("PATH", &path);
        let (got, _) = run_for(shell, "");
        let want = want.join("\n");
        if tidy(&got) == tidy(&want) {
            passed += 1;
        } else {
            failed += 1;
            show_difference(&format!("{where_} ($ {command})"), "output differs", &want, &got);
        }
    }
    (passed, failed)
}

fn page_tag(page: &Path) -> String {
    page.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect()
}

/// Does this page have any Rove examples to run?
pub fn has_examples(page: &Path) -> bool {
    fs::read_to_string(page).is_ok_and(|text| {
        blocks(&text).iter().any(|b| b.lang == "rove" || (b.lang == "console" && b.info.contains("tested")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_blocks_and_their_options() {
        let page = "Hi\n\n```rove test stdin=\"a b\"\nprint(1)\n```\n\n```output\n1\n```\n";
        let found = blocks(page);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].lang, "rove");
        assert_eq!(found[0].code, "print(1)");
        assert_eq!(found[1].start, 7);
        let o = options(&found[0].info);
        assert_eq!(o.get("stdin").map(String::as_str), Some("a b"));
        assert!(o.contains_key("test"));
    }

    #[test]
    fn tidy_ignores_spaces_at_line_ends() {
        assert_eq!(tidy("\na  \nb\n\n"), "a\nb");
    }
}
