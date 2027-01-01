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
