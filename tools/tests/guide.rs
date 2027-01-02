//! AGENTS.md starts with the language, and grows with the packages in use.

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn a_package_brings_its_part_of_the_guide() {
    let dir = std::env::temp_dir().join(format!("rove-guide-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packages").canonicalize().unwrap();
    let rove = |args: &[&str], folder: &Path| {
        let out = Command::new(env!("CARGO_BIN_EXE_rove")).args(args).current_dir(folder).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap()
    };
    rove(&["new", "app"], &dir);
    let app = dir.join("app");
    let guide = || fs::read_to_string(app.join("AGENTS.md")).unwrap();
    let start = guide();
    assert!(start.contains("## Rove on a page") && start.len() < 6000, "{start}");
    assert!(!start.contains("`page` package") && !start.contains("`js` library"), "{start}");

    let page = packages.join("page");
    assert!(rove(&["add", page.to_str().unwrap()], &app).contains("AGENTS.md now has its guide"));
    let with_page = guide();
    assert!(with_page.starts_with(start.trim_end()));
    assert!(with_page.contains("the `page` package") && with_page.contains("the `js` library"));
    assert!(!with_page.contains("`harbor` package"));
    // Once is enough, and a package without a part says which page to read.
    rove(&["add", page.to_str().unwrap(), "--update"], &app);
    assert_eq!(guide(), with_page);
    let shape = packages.join("shape");
    assert!(rove(&["add", shape.to_str().unwrap()], &app).contains("AGENTS.md now has its guide"));
    rove(&["add", shape.to_str().unwrap(), "--update"], &app);
    assert_eq!(guide().matches("Read `rove_packages/shape/README.md` before using it.").count(), 1);
    // Somebody's own AGENTS.md is theirs.
    fs::write(app.join("AGENTS.md"), "Be kind.\n").unwrap();
    rove(&["add", packages.join("harbor").to_str().unwrap()], &app);
    assert_eq!(guide(), "Be kind.\n");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn guide_shows_the_parts_that_are_asked_for() {
    let said = |words: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_rove")).arg("guide").args(words).output().unwrap();
        (out.status.success(), String::from_utf8(out.stdout).unwrap())
    };
    let (fine, list) = said(&[]);
    assert!(fine && list.contains("Tasks: spawn and await") && !list.contains("```"), "{list}");
    let (fine, tasks) = said(&["tasks", "promises"]);
    assert!(fine && tasks.contains("await first(tasks)") && tasks.contains("## Promises"), "{tasks}");
    assert!(!tasks.contains("## Calling C"), "{tasks}");
    assert!(!said(&["nonsense"]).0);
}

#[test]
fn settings_explains_several_things_at_once() {
    let said = |names: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_rove")).arg("settings").args(names).output().unwrap();
        (out.status.success(), String::from_utf8(out.stdout).unwrap())
    };
    let (fine, text) = said(&["number", "find", "math.floor", "take", "await"]);
    assert!(fine, "{text}");
    for part in ["number(t)\n  The number written", "t.find(s): ", "xs.find(v): ", "math.floor(x): ", "default: start", "wait for a task"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    // A name that isn't there doesn't hide the others.
    let (fine, text) = said(&["nope", "round"]);
    assert!(!fine && text.contains("round(x) <digits>"), "{text}");
}

#[test]
fn settings_explain_a_package() {
    let dir = std::env::temp_dir().join(format!("rove-settings-{}", std::process::id()));
    let package = dir.join("rove_packages/boat");
    fs::create_dir_all(&package).unwrap();
    fs::write(
        package.join("boat.rv"),
        "# ---- Going ----\n\n# Sails a boat to a place. Call it once.\nfn sail(to, far = \") <\") <speed: number = 3, flag: yes | no = no>:\n    return to\n\nfn helper(x) = x\n\ntype Boat:\n    name: text\n    size: number = 1\n\n# How deep the water is.\nfn depth() = 4\n",
    )
    .unwrap();
    let ask = |name: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_rove")).args(["settings", name]).current_dir(&dir).output().unwrap();
        (out.status.success(), String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap())
    };
    let (_, all) = ask("boat");
    assert!(all.contains("boat.depth()   How deep the water is") && all.contains("boat.Boat") && !all.contains("helper"), "{all}");
    let (_, one) = ask("boat.sail");
    assert_eq!(one, "boat.sail(to, far = \") <\") <speed: number = 3, flag: yes | no = no>\n  Sails a boat to a place. Call it once.\n");
    assert_eq!(ask("boat.helper").1, "boat.helper(x)\n");
    assert!(ask("boat.Boat").1.contains("    size: number = 1"));
    assert!(ask("boat.water").1.contains("boat.depth()   How deep the water is"));
    let (fine, wrong) = ask("boat.zork");
    assert!(!fine && wrong.contains("rove settings boat lists what it has"), "{wrong}");

    // One that isn't added yet is read from the packages the installer brought.
    let kept = dir.join("packages/kite");
    fs::create_dir_all(&kept).unwrap();
    fs::write(kept.join("kite.rv"), "# Lets it fly.\nfn fly() = 1\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rove"))
        .args(["settings", "kite.fly"])
        .env("ROVE_HOME", &dir)
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "kite.fly()\n  Lets it fly.\n\nkite isn't in this project yet: rove add kite\n");
    fs::remove_dir_all(&dir).ok();
}
