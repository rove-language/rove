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

/// Everything in a built page, in one text.
fn page(folder: &Path) -> String {
    let mut names: Vec<_> = fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    names.iter().map(|p| String::from_utf8_lossy(&fs::read(p).unwrap()).into_owned()).collect()
}

#[test]
fn a_page_gets_nothing_that_only_the_server_uses() {
    let folder = std::env::temp_dir().join(format!("rove-server-fn-test-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let write = |name: &str, text: &str| fs::write(folder.join(name), text).unwrap();
    // A page can't call C, but only the server's functions do.
    write("store.h", "static int store_add(int a) { return a + 1; }\n");
    write("store.rv", "use c \"store.h\"\nc fn store_add(a: int) -> int\nfn bump(n) = store_add(n)\n");
    write(
        "notes.rv",
        "use store\n\n\
         # The password is SECRET0.\n\
         let password = \"SECRET1\"\n\
         let limit = 5\n\
         var saved = []\n\n\
         fn log_it(what):\n    print(\"SECRET2 {what}\")\n\n\
         # Is it short enough?\n\
         fn title_ok(title) = title.length <= limit\n\n\
         # Saves SECRET3.\n\
         server fn save(title):\n    if not title_ok(title):\n        return err(\"too long\")\n    \
         log_it(password)\n    # SECRET4\n    saved.add(title)\n    return ok(store.bump(saved.length))\n\n\
         test \"SECRET5\":\n    expect save(\"tea\") == ok(2)\n",
    );
    write("app.rv", "use notes\nprint(notes.title_ok(\"Milk\"), notes.title_ok(\"Marmalade\"))\n");
    write("server.rv", "use notes\nprint(notes.save(\"Milk\"))\n");
    rove(&folder, &["build", "app.rv", "--web", "-o", "out"]);
    let built = page(&folder.join("out"));
    assert!(built.contains("fn_notes__title_ok("));
    assert!(!built.contains("SECRET"), "a page holds what only the server uses");
    // Anywhere else it is a function like any other.
    assert_eq!(rove(&folder, &["run", "server.rv"]), "SECRET2 SECRET1\nok(2)\n");
    assert!(rove(&folder, &["test", "notes.rv"]).contains("1 passed, 0 failed"));

    // A page that uses one is told where, also when it's a name for it, or
    // inside a function that the page calls.
    for (program, line) in [
        ("use notes\nprint(notes.save(\"Milk\"))\n", "line 2"),
        ("use notes\nlet keep = notes.save\nprint(keep(\"Milk\"))\n", "line 2"),
        ("use notes\nfn click():\n    print(notes.save(\"Milk\"))\nlet button = {\"on\": click}\nprint(button.length)\n", "line 3"),
        ("server fn save() = 1\nfor i in 1...2:\n    print(save())\n", "line 3"),
    ] {
        write("bad.rv", program);
        let out = Command::new(env!("CARGO_BIN_EXE_rove")).args(["build", "bad.rv", "--web"]).current_dir(&folder).output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{program}");
        assert!(said.contains("save runs on the server, so a page can't call it.") && said.contains(line), "{said}");
    }
    // A function nothing calls doesn't count.
    write("quiet.rv", "use notes\nfn never():\n    return notes.save(\"Milk\")\nprint(\"hi\")\n");
    rove(&folder, &["build", "quiet.rv", "--web", "-o", "quiet"]);
    assert!(!page(&folder.join("quiet")).contains("SECRET"));

    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_page_takes_along_the_files_it_names() {
    let folder = std::env::temp_dir().join(format!("rove-web-assets-test-{}", std::process::id()));
    fs::create_dir_all(folder.join("models")).unwrap();
    fs::write(folder.join("app.rv"), "print(\"models/fox.glb\")\n").unwrap();
    fs::write(folder.join("models/fox.glb"), "a fox").unwrap();
    fs::write(folder.join("models/other.glb"), "not named").unwrap();
    let said = rove(&folder, &["build", "app.rv", "--web", "-o", "out"]);
    assert!(said.contains("With 1 of its files"), "{said}");
    assert_eq!(fs::read_to_string(folder.join("out/models/fox.glb")).unwrap(), "a fox");
    assert!(!folder.join("out/models/other.glb").exists());
    let _ = fs::remove_dir_all(&folder);
}
