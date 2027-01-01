//! Every program in examples/ compiles to C, runs, and prints exactly its
//! .out file. Needs a C compiler; without one the test says so and skips.

use std::path::Path;
use std::process::Command;

#[test]
fn examples_run_and_match_their_out_files() {
    let has_cc = ["cc", "clang", "gcc"].iter().any(|cc| Command::new(cc).arg("--version").output().is_ok());
    if !has_cc && std::env::var("ROVE_CC").is_err() {
        eprintln!("skipping: no C compiler found");
        return;
    }
    for folder in ["examples"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(folder);
        let out = Command::new(env!("CARGO_BIN_EXE_rove")).arg("test").arg(&path).output().unwrap();
        let report = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "rove test {folder} failed:\n{report}");
        assert!(report.contains(" passed, 0 failed"), "{report}");
    }
}

#[test]
fn rove_test_finds_what_breaks_a_promise() {
    if std::env::var("ROVE_CC").is_err() && Command::new("cc").arg("--version").output().is_err() {
        eprintln!("skipping: no C compiler found");
        return;
    }
    let dir = std::env::temp_dir().join(format!("rove-promises-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("p.rv"),
        "use files\n\
         fn larger(x, y):\n    promises result >= x and result >= y\n    if x < 10:\n        return y\n    return x\n\
         fn first(items):\n    promises items.contains(result)\n    return items[0]\n\
         fn endless(n):\n    promises result == 0\n    var m = n\n    while m != 0:\n        m -= 1\n    return m\n\
         fn erase(name):\n    promises result == nothing\n    files.delete(name)\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rove")).arg("test").arg(&dir).output().unwrap();
    let report = String::from_utf8_lossy(&out.stdout);
    let _ = std::fs::remove_dir_all(&dir);
    // The smallest values that go wrong are the ones shown.
    assert!(report.contains("larger(0, -1)"), "{report}");
    assert!(report.contains("first([])"), "{report}");
    assert!(report.contains("endless(-1)"), "{report}");
    assert!(report.contains("skipped erase"), "{report}");
    assert!(report.contains("0 passed, 3 failed"), "{report}");
}

/// Promises that only a long list or text breaks, in both kinds of program.
#[test]
fn rove_test_tries_long_values_and_shows_short_ones() {
    if std::env::var("ROVE_CC").is_err() && Command::new("cc").arg("--version").output().is_err() {
        eprintln!("skipping: no C compiler found");
        return;
    }
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/long_values.rv");
    let zeros = |n: usize| format!("[{}]", vec!["0"; n].join(", "));
    let node = Command::new("node").arg("--version").output().is_ok();
    for js in [false, true] {
        if js && !node {
            continue;
        }
        let mut command = Command::new(env!("CARGO_BIN_EXE_rove"));
        command.args(["test", file]).env_remove("ROVE_JS");
        if js {
            command.env("ROVE_JS", "1");
        }
        let out = command.output().unwrap();
        let report = String::from_utf8_lossy(&out.stdout);
        assert!(report.contains(&format!("called as best_ten({})", zeros(11))), "{report}");
        assert!(report.contains("result.length is 21"), "{report}");
        assert!(report.contains(&format!("called as total({0}, {0})", zeros(25))), "{report}");
        assert!(report.contains("ok      ways keeps its promises"), "{report}");
        assert!(report.contains("1 passed, 3 failed"), "{report}");
    }
}

/// Tests for any values: what's proved, what's only tried, and the ways one
/// can fail, in both kinds of program.
#[test]
fn rove_test_tries_tests_for_any_values() {
    if std::env::var("ROVE_CC").is_err() && Command::new("cc").arg("--version").output().is_err() {
        eprintln!("skipping: no C compiler found");
        return;
    }
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/any_values.rv");
    let node = Command::new("node").arg("--version").output().is_ok();
    for js in [false, true] {
        if js && !node {
            continue;
        }
        let mut command = Command::new(env!("CARGO_BIN_EXE_rove"));
        command.args(["test", file]).env_remove("ROVE_JS");
        if js {
            command.env("ROVE_JS", "1");
        }
        let out = command.output().unwrap();
        let report = String::from_utf8_lossy(&out.stdout);
        for part in [
            "ok      either way round (proved for whole numbers)",
            "ok      text (tried 200 times)",
            // Found by the proof: 200 tries would hardly ever meet it.
            "when n is 123456:",
            "when xs is [0, 0, 0]:",
            "when a is -6, it stopped: too low",
            "when s is \"\", it stopped: ",
            "none of the values I made up fit what it needs.",
            "I can only make up numbers,",
            "but it uses files.",
            "2 passed, 7 failed",
        ] {
            assert!(report.contains(part), "no {part} in {report}");
        }
    }
}
