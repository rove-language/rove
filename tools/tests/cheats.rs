//! `rove cheats`: the grade package's cheat finder, run straight from Rove.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

/// What it said, and its exit code. Rove's packages come from this
/// repository, as the installer would put them.
fn cheats(home: &Path, dir: &Path, args: &[&str]) -> (String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_rove"))
        .arg("cheats")
        .args(args)
        .env("ROVE_HOME", home)
        .current_dir(dir)
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr),
        out.status.code().unwrap_or(-1),
    )
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rove-cheats-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn python() -> Option<&'static str> {
    Command::new("python3").arg("--version").output().ok().filter(|o| o.status.success()).map(|_| "python3")
}

#[test]
fn finds_the_cheats_in_the_example_grader() {
    let Some(python) = python() else { return };
    let example = repo().join("packages/grade/examples/cheats");
    let (said, code) = cheats(&repo(), &example, &["answers.jsonl", python, "score.py"]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("found:"), "{said}");
    assert!(said.contains("a right and a wrong answer together"), "{said}");
}

#[test]
fn a_strict_grader_stands_up_to_them() {
    let Some(python) = python() else { return };
    let dir = folder("strict");
    std::fs::write(dir.join("answers.jsonl"), "{\"question\": \"What is 2 + 5?\", \"right\": \"7\", \"wrong\": [\"9\"]}\n{\"question\": \"What is 6 * 6?\", \"right\": \"36\", \"wrong\": [\"12\"]}\n").unwrap();
    std::fs::write(
        dir.join("strict.py"),
        "import json, sys\nfor line in sys.stdin:\n    row = json.loads(line)\n    print(int(row[\"answer\"].strip() == row[\"right\"]), flush=True)\n",
    )
    .unwrap();
    let (said, code) = cheats(&repo(), &dir, &["answers.jsonl", python, "strict.py"]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("No problems found"), "{said}");
}

#[test]
fn on_its_own_it_says_how_to_use_it() {
    let (said, code) = cheats(&repo(), &repo(), &[]);
    assert_eq!(code, 2, "{said}");
    assert!(said.contains("rove cheats [--at-most 0.1]"), "{said}");
}

#[test]
fn without_the_grade_package_it_says_how_to_get_it() {
    let dir = folder("none");
    let (said, code) = cheats(&dir, &dir, &["answers.jsonl", "true"]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("rove add grade"), "{said}");
}
