//! `rove build --godot` puts a program in the Godot project around it, as a
//! library with the one function Godot looks for.

#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn rove(folder: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rove")).args(args).current_dir(folder).output().unwrap()
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().map(Result::unwrap) {
        if entry.path().is_file() {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

#[test]
fn a_game_gets_its_node_kinds() {
    let package = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../packages/godot");
    let game = std::env::temp_dir().join(format!("rove-godot-build-test-{}", std::process::id()));
    copy(&package.join("example"), &game);
    copy(&package, &game.join("rove_packages/godot"));

    for _ in 0..2 {
        let out = rove(&game, &["build", "coins.rv", "--godot"]);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }
    let extension = fs::read_to_string(game.join("coins.gdextension")).unwrap();
    assert!(extension.contains("entry_symbol = \"rove_godot_start\""), "{extension}");
    let library = extension.lines().last().unwrap().split('"').nth(1).unwrap().trim_start_matches("res://");
    let built = fs::read(game.join(library)).unwrap();
    assert!(built.windows(16).any(|w| w == b"rove_godot_start"));
    // Known to Godot once, however often it's built.
    let list = fs::read_to_string(game.join(".godot/extension_list.cfg")).unwrap();
    assert_eq!(list, "res://coins.gdextension\n");
    // Nothing else is left behind.
    assert_eq!(fs::read_dir(game.join("rove")).unwrap().count(), 1);

    // With Godot here, play it: GODOT=/path/to/godot cargo test godot
    if let Ok(godot) = std::env::var("GODOT") {
        let out = Command::new(godot).args(["--headless", "--path", ".", "--quit-after", "60"]).current_dir(&game).output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success() && !said.contains("ERROR"), "{said}");
    }

    fs::write(game.join("plain.rv"), "print(1)\n").unwrap();
    let out = rove(&game, &["build", "plain.rv", "--godot"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("rove add godot"));
    fs::remove_file(game.join("project.godot")).unwrap();
    let out = rove(&game, &["build", "coins.rv", "--godot"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("isn't in a Godot project"));
    let _ = fs::remove_dir_all(&game);
}
