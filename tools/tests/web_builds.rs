//! A web build leaves out `test` blocks, and what only they use: a page
//! can never run them.

use std::fs;
use std::path::Path;
use std::process::Command;

fn rove(folder: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_rove")).args(args).current_dir(folder).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "rove {args:?} failed:\n{text}{}", String::from_utf8_lossy(&out.stderr));
    text
}

#[test]
fn a_web_build_has_no_tests_in_it() {
    let folder = std::env::temp_dir().join(format!("rove-web-build-test-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("greet.rv"),
        "fn hello(name):\n    return \"hello \" + name\n\n\
         fn only_tests_call_this():\n    return \"hello test\"\n\n\
         test \"greet's own test\":\n    expect hello(\"test\") == only_tests_call_this()\n",
    )
    .unwrap();
    fs::write(
        folder.join("app.rv"),
        "use greet\n\nprint(greet.hello(\"page\"))\n\n\
         test \"the app's own test\":\n    expect greet.hello(\"x\") == \"hello x\"\n",
    )
    .unwrap();

    rove(&folder, &["build", "app.rv", "--web", "-o", "out"]);
    let built = fs::read_to_string(folder.join("out/app.js")).unwrap();
    assert!(built.contains("fn_greet__hello("));
    assert!(!built.contains("fn_greet__only_tests_call_this"));
    assert!(!built.contains("greet's own test"));
    assert!(!built.contains("rv_test_begin(\"the app's own test\")"));

    // `rove js`, which `rove test --js` runs, has the app's own tests but not
    // the library's: those run when `rove test` is given greet.rv.
    let whole = rove(&folder, &["js", "app.rv"]);
    assert!(!whole.contains("greet's own test\")"));
    assert!(whole.contains("rv_test_begin(\"the app's own test\")"));
    assert!(rove(&folder, &["js", "greet.rv"]).contains("rv_test_begin(\"greet's own test\")"));
    let tested = rove(&folder, &["test", "app.rv"]);
    assert!(tested.contains("1 passed, 0 failed"), "{tested}");
    let tested = rove(&folder, &["test", "greet.rv"]);
    assert!(tested.contains("1 passed, 0 failed"), "{tested}");

    let _ = fs::remove_dir_all(&folder);
}
