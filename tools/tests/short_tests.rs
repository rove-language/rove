//! `rove test` in a project: what it runs, and how little it says.

use std::fs;
use std::process::Command;

#[test]
fn a_project_says_only_what_matters() {
    let dir = std::env::temp_dir().join(format!("rove-short-{}", std::process::id()));
    let write = |name: &str, text: &str| {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write("good.rv", "test \"one\":\n    expect 1 == 1\n\ntest \"two\":\n    expect 2 == 2\n");
    write("mixed.rv", "test \"fine\":\n    expect 1 == 1\n\ntest \"wrong\":\n    expect 1 == 2\n");
    write("rove_packages/tea/tea.rv", "test \"a package\":\n    expect 1 == 1\n");
    let rove = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_rove")).args(args).current_dir(&dir).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    };

    let short = rove(&["test"]);
    assert!(short.contains("ok      ./good.rv (2 tests)\n"), "{short}");
    assert!(short.contains("FAILED  wrong") && !short.contains("fine"), "{short}");
    assert!(short.ends_with("\n3 passed, 1 failed\n") && !short.contains("tea"), "{short}");

    let all = rove(&["test", "--all"]);
    assert!(all.contains("  ok      two\n") && all.contains("  ok      fine\n"), "{all}");
    // A file on its own shows its tests, and a package that's named is tested.
    assert!(rove(&["test", "good.rv"]).contains("  ok      two\n"));
    assert!(rove(&["test", "rove_packages/tea"]).contains("tea.rv (1 test)\n"));
    fs::remove_dir_all(&dir).unwrap();
}

/// A program's ordinary lines run before its tests, so they mustn't change
/// a file for real. Inside a test they may, because the test asked for it.
#[test]
fn the_ordinary_lines_change_nothing_for_real() {
    let dir = std::env::temp_dir().join(format!("rove-for-real-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let test = |name: &str, text: &str| {
        fs::write(dir.join(name), text).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_rove")).args(["test", name]).current_dir(&dir).output().unwrap();
        (out.status.success(), String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned())
    };
    let sums = "test \"sums\":\n    expect 1 + 1 == 2\n";

    let (fine, said) = test("sends.rv", &format!("use files\n\nfiles.append(\"sent.txt\", \"one\")\n\n{sums}"));
    assert!(!fine && said.contains("is outside the tests here"), "{said}");
    assert!(!dir.join("sent.txt").exists());

    let (fine, said) = test(
        "asks.rv",
        &format!("use files\nuse system\n\nif not system.is_testing():\n    files.append(\"sent.txt\", \"one\")\n\n{sums}"),
    );
    assert!(fine, "{said}");
    assert!(!dir.join("sent.txt").exists());

    let (fine, said) = test("inside.rv", "use files\n\ntest \"writes\":\n    files.append(\"kept.txt\", \"one\")\n    expect files.read(\"kept.txt\") == \"one\"\n");
    assert!(fine, "{said}");
    fs::remove_dir_all(&dir).unwrap();
}
