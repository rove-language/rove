//! Every program in examples/ and packages/ compiles to C, runs, and prints exactly its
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
    for folder in ["examples", "packages"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(folder);
        let out = Command::new(env!("CARGO_BIN_EXE_rove")).arg("test").arg(&path).output().unwrap();
        let report = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "rove test {folder} failed:\n{report}");
        assert!(report.contains(" passed, 0 failed"), "{report}");
    }
}
