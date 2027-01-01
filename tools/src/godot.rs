//! `rove build --godot`: a Rove program as part of a game made in Godot.
//!
//! Godot loads code written in other languages as a library, through a
//! `.gdextension` file that says which library is for which computer. This
//! builds the program (one that uses the package `godot`) into the
//! project's `rove/` folder and writes that file, so the node kinds it
//! makes are in Godot's list of nodes. The editor loads a new build by
//! itself.

use std::env::consts;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::compile::{self, BuildFor, Failure, Speed};

/// A kind of computer, in Godot's words: the system, the processor, and how
/// its libraries' names end.
struct Computer {
    system: &'static str,
    processor: &'static str,
    ending: &'static str,
}

/// This computer, or the one a `--target` like `x86_64-windows-gnu` names.
fn computer(target: Option<&str>) -> Result<Computer, Failure> {
    let name = target.map_or_else(|| format!("{}-{}", consts::ARCH, consts::OS), str::to_string);
    let (system, ending) = if name.contains("windows") {
        ("windows", "dll")
    } else if name.contains("macos") || name.contains("darwin") {
        ("macos", "dylib")
    } else if name.contains("linux") {
        ("linux", "so")
    } else {
        return Err(Failure::Other(format!(
            "Error: rove build --godot can't build for {name}.\n\n  Fix: use one of x86_64-linux-gnu, aarch64-linux-gnu, x86_64-windows-gnu, aarch64-macos and x86_64-macos."
        )));
    };
    let processor = if name.starts_with("aarch64") || name.starts_with("arm64") {
        "arm64"
    } else if name.starts_with("x86_64") {
        "x86_64"
    } else {
        return Err(Failure::Other(format!("Error: rove build --godot needs an x86_64 or aarch64 processor, not {name}.")));
    };
    Ok(Computer { system, processor, ending })
}

/// The Godot project: the folder `-o` names, or the closest one around the
/// program with a `project.godot` in it.
fn project(file: &Path, output: Option<PathBuf>) -> Result<PathBuf, Failure> {
    if let Some(folder) = output {
        if folder.join("project.godot").is_file() {
            return Ok(folder);
        }
        return Err(Failure::Other(format!(
            "Error: there's no project.godot in {}.\n\n  Fix: after -o, name the folder of your Godot project.",
            folder.display()
        )));
    }
    let whole = fs::canonicalize(file)
        .map_err(|e| Failure::Other(format!("Error: couldn't read {}: {e}", file.display())))?;
    whole.ancestors().skip(1).find(|f| f.join("project.godot").is_file()).map(Path::to_path_buf).ok_or_else(|| {
        Failure::Other(format!(
            "Error: {0} isn't in a Godot project: there's no project.godot next to it or above it.\n\n  \
             Fix: put it in your project's folder, or name that folder, like: rove build {0} --godot -o my-game",
            file.display()
        ))
    })
}

/// The `.gdextension` file, for every computer there's a build for.
fn extension_file(stem: &str, libraries: &[String]) -> String {
    let mut out = String::from(
        "; Made by rove build --godot.\n\n[configuration]\n\nentry_symbol = \"rove_godot_start\"\ncompatibility_minimum = \"4.4\"\nreloadable = true\n\n[libraries]\n\n",
    );
    for name in libraries {
        let parts: Vec<&str> = name[stem.len() + 1..].split('.').collect();
        if let [system, processor, _] = parts[..] {
            out.push_str(&format!("{system}.{processor} = \"res://rove/{name}\"\n"));
        }
    }
    out
}

pub fn build(file: &Path, output: Option<PathBuf>, target: Option<String>) -> Result<ExitCode, Failure> {
    let problem = |path: &Path, e: std::io::Error| Failure::Other(format!("Error: couldn't write {}: {e}", path.display()));
    let source = compile::load(file)?;
    let c_code = compile::to_c(&source)?;
    if !c_code.contains("rove_godot_start") && !c_code.contains("godot.h") {
        return Err(Failure::Other(format!(
            "Error: {} doesn't use the package godot, so there's nothing in it for Godot.\n\n  \
             Fix: get it with rove add godot, and start the file with: use godot",
            file.display()
        )));
    }
    let project = project(file, output)?;
    let to = computer(target.as_deref())?;
    let stem = compile::stem(file);
    let folder = project.join("rove");
    fs::create_dir_all(&folder).map_err(|e| problem(&folder, e))?;

    // Where the program is in the project, so Godot can open it at the line
    // of a mistake.
    let whole = fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let root = fs::canonicalize(&project).unwrap_or_else(|_| project.clone());
    let typed = file.parent().map(|p| p.display().to_string()).filter(|p| !p.is_empty());
    let mut flags = vec![format!("-DROVE_TYPED_FOLDER=\"{}\"", typed.map(|t| t + "/").unwrap_or_default())];
    if let Some(place) = whole.parent().and_then(|p| p.strip_prefix(&root).ok()) {
        let place = place.display().to_string().replace('\\', "/");
        let place = if place.is_empty() { place } else { place + "/" };
        flags.push(format!("-DROVE_GAME_FOLDER=\"res://{place}\""));
    }
    let how = BuildFor { single_file: false, target, loaded: Some(flags) };
    let name = format!("{stem}.{}.{}.{}", to.system, to.processor, to.ending);
    let library = folder.join(&name);
    let partial = folder.join(format!(".rove-build-{}", compile::own_id()));
    // A new file each time, put in place at once: the editor may have the
    // old one open.
    let built = compile::compile_c_for(&c_code, &partial, Speed::Full, &how)
        .and_then(|()| fs::rename(&partial, &library).map_err(|e| problem(&library, e)));
    for left in ["c", "c.o", "bridge.cpp", "bridge.o"] {
        let _ = fs::remove_file(partial.with_extension(left));
    }
    let _ = fs::remove_file(&partial);
    built?;

    let mut libraries: Vec<String> = fs::read_dir(&folder)
        .map_err(|e| problem(&folder, e))?
        .filter_map(|f| f.ok()?.file_name().into_string().ok())
        .filter(|f| f.starts_with(&format!("{stem}.")) && f.split('.').count() == stem.split('.').count() + 3)
        .filter(|f| [".so", ".dll", ".dylib"].iter().any(|end| f.ends_with(end)))
        .collect();
    libraries.sort();
    let extension = project.join(format!("{stem}.gdextension"));
    let text = extension_file(&stem, &libraries);
    if fs::read_to_string(&extension).ok().as_deref() != Some(&text) {
        fs::write(&extension, text).map_err(|e| problem(&extension, e))?;
    }
    // Godot's own list of them. The editor makes it too, but without it a
    // new project has to be opened in the editor once before it runs.
    let known = project.join(".godot").join("extension_list.cfg");
    let line = format!("res://{stem}.gdextension");
    let mut list = fs::read_to_string(&known).unwrap_or_default();
    if !list.lines().any(|l| l.trim() == line) {
        if !list.is_empty() && !list.ends_with('\n') {
            list.push('\n');
        }
        list.push_str(&line);
        list.push('\n');
        fs::create_dir_all(project.join(".godot")).map_err(|e| problem(&known, e))?;
        fs::write(&known, list).map_err(|e| problem(&known, e))?;
    }
    println!("Built {}", library.display());
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_build_is_listed_for_its_computer() {
        let text = extension_file("my.game", &["my.game.linux.x86_64.so".into(), "my.game.macos.arm64.dylib".into()]);
        assert!(text.contains("linux.x86_64 = \"res://rove/my.game.linux.x86_64.so\""), "{text}");
        assert!(text.contains("macos.arm64 = \"res://rove/my.game.macos.arm64.dylib\""), "{text}");
    }
}
