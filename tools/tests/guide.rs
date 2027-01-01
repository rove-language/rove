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
    assert!(start.contains("## Types, match and errors") && start.contains("## Commands"), "{start}");
    assert!(!start.contains("`page` package") && !start.contains("`js` library"), "{start}");

    let page = packages.join("page");
    assert!(rove(&["add", page.to_str().unwrap()], &app).contains("AGENTS.md now has its guide"));
    let with_page = guide();
    assert!(with_page.starts_with(start.trim_end()));
    assert!(with_page.contains("the `page` package") && with_page.contains("the `js` library"));
    assert!(!with_page.contains("`harbor` package"));
    // Once is enough, and a package without a part changes nothing.
    rove(&["add", page.to_str().unwrap(), "--update"], &app);
    rove(&["add", packages.join("shape").to_str().unwrap()], &app);
    assert_eq!(guide(), with_page);
    // Somebody's own AGENTS.md is theirs.
    fs::write(app.join("AGENTS.md"), "Be kind.\n").unwrap();
    rove(&["add", packages.join("harbor").to_str().unwrap()], &app);
    assert_eq!(guide(), "Be kind.\n");
    fs::remove_dir_all(&dir).unwrap();
}
