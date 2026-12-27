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
