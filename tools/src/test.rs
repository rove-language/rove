//! `rove test`: run programs and compare what they print with .out files.
//!
//! Every `name.rv` with a `name.out` next to it is a test. The program's
//! output (what it prints, then any error report) must match the .out file
//! exactly.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{fs, io};

use crate::compile::{self, Failure};

pub fn run_tests(args: &[String]) -> ExitCode {
    let roots: Vec<PathBuf> =
        if args.is_empty() { vec![PathBuf::from(".")] } else { args.iter().map(PathBuf::from).collect() };
    let mut files = Vec::new();
    for root in &roots {
        if root.is_file() {
            files.push(root.clone());
        } else if let Err(e) = collect(root, &mut files) {
            eprintln!("Error: couldn't look through {}: {e}", root.display());
            return ExitCode::FAILURE;
        }
    }
    files.retain(|f| f.with_extension("out").exists());
    files.sort();
    if files.is_empty() {
        println!("No tests found: a test is a .rv file with a .out file next to it.");
        return ExitCode::SUCCESS;
    }

    let mut failed = 0;
    for file in &files {
        let expected = fs::read_to_string(file.with_extension("out")).unwrap_or_default();
        let got = output_of(file);
        if got == expected {
            println!("ok      {}", file.display());
        } else {
            failed += 1;
            println!("FAILED  {}\n--- expected ---\n{expected}--- got ---\n{got}", file.display());
        }
    }
    println!("\n{} passed, {failed} failed", files.len() - failed);
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if !path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.') || n == "target") {
                collect(&path, files)?;
            }
        } else if path.extension().is_some_and(|e| e == "rv") {
            files.push(path);
        }
    }
    Ok(())
}

/// What the program prints, then what it reports, as one text.
fn output_of(file: &Path) -> String {
    let source = match compile::load(file) {
        Ok(source) => source,
        Err(Failure::Rove(text)) | Err(Failure::Other(text)) => return text + "\n",
    };
    let program = match compile::cached_program(&source) {
        Ok(program) => program,
        Err(Failure::Rove(text)) | Err(Failure::Other(text)) => return text + "\n",
    };
    let dir = file.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    match Command::new(&program).current_dir(dir).stdin(Stdio::null()).output() {
        Ok(out) => {
            let mut text =
                String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
            if let Some(report) = crate::crash_report(out.status) {
                text.push_str(&report);
                text.push('\n');
            }
            text
        }
        Err(e) => format!("Error: couldn't start the program: {e}\n"),
    }
}
