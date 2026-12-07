//! From a .rv file to a program the computer can run.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use rove_reader::RoveError;

/// How hard the C compiler works. `run` wants a quick start, `build` a
/// fast program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speed {
    Quick,
    Full,
}

/// Something went wrong before the program could start.
pub enum Failure {
    /// A mistake in the Rove program, already explained.
    Rove(String),
    /// Anything else: a missing file, no C compiler, and so on.
    Other(String),
}

pub struct Source {
    pub path: PathBuf,
    pub filename: String,
    pub text: String,
}

pub fn load(path: &Path) -> Result<Source, Failure> {
    let text = fs::read_to_string(path)
        .map_err(|_| Failure::Other(format!("Error: I can't find a file called \"{}\".", path.display())))?;
    let filename =
        path.file_name().map_or_else(|| path.display().to_string(), |f| f.to_string_lossy().into_owned());
    Ok(Source { path: path.to_path_buf(), filename, text })
}

/// Read, check, resolve settings and translate: the C for a Rove program.
pub fn to_c(source: &Source) -> Result<String, Failure> {
    let report = |err: RoveError| Failure::Rove(err.report(&source.filename, &source.text));
    let program = rove_reader::read(&source.text).map_err(report)?;
    let checked = rove_checker::check(&program).map_err(report)?;
    let resolved = rove_settings::resolve(&program, &checked);
    Ok(rove_translator::translate(&program, &checked, &resolved, &source.filename, &source.text))
}

/// The C compiler to use: $ROVE_CC, or the first of cc, clang and gcc.
fn c_compiler() -> Result<String, Failure> {
    if let Ok(cc) = env::var("ROVE_CC") {
        return Ok(cc);
    }
    for candidate in ["cc", "clang", "gcc"] {
        if Command::new(candidate).arg("--version").output().is_ok_and(|o| o.status.success()) {
            return Ok(candidate.to_string());
        }
    }
    Err(Failure::Other(
        "Error: Rove needs a C compiler to turn programs into machine code, and I couldn't find one.\n\n  \
         Fix: install clang or gcc (on macOS: xcode-select --install), or set ROVE_CC to its name."
            .into(),
    ))
}

/// Compile C into a program at `output`.
pub fn compile_c(c_code: &str, output: &Path, speed: Speed) -> Result<(), Failure> {
    let cc = c_compiler()?;
    let c_path = output.with_extension("c");
    fs::write(&c_path, c_code)
        .map_err(|e| Failure::Other(format!("Error: couldn't write {}: {e}", c_path.display())))?;
    let opt = match speed {
        Speed::Quick => "-O1",
        Speed::Full => "-O2",
    };
    let result = Command::new(&cc)
        .args([opt, "-w", "-std=gnu11", "-o"])
        .arg(output)
        .arg(&c_path)
        .args(["-lm", "-lpthread"])
        .output()
        .map_err(|e| Failure::Other(format!("Error: couldn't start the C compiler ({cc}): {e}")))?;
    if !result.status.success() {
        return Err(Failure::Other(format!(
            "Error: the C compiler couldn't build this program. That's a bug in Rove, not in your code.\n\
             Please report it, with the program. The C code is in {}.\n\n{}",
            c_path.display(),
            String::from_utf8_lossy(&result.stderr)
        )));
    }
    Ok(())
}

/// Compile for `rove run`, reusing an earlier build of the same program.
pub fn cached_program(source: &Source) -> Result<PathBuf, Failure> {
    let c_code = to_c(source)?;
    let mut hasher = DefaultHasher::new();
    c_code.hash(&mut hasher);
    env!("CARGO_PKG_VERSION").hash(&mut hasher);
    let dir = env::temp_dir().join("rove-cache");
    fs::create_dir_all(&dir)
        .map_err(|e| Failure::Other(format!("Error: couldn't make {}: {e}", dir.display())))?;
    let name = format!("{}-{:016x}{}", stem(&source.path), hasher.finish(), env::consts::EXE_SUFFIX);
    let program = dir.join(name);
    if !program.exists() {
        // Build under a temporary name, so a half-written file is never run.
        let partial = dir.join(format!("partial-{}-{:016x}", std::process::id(), hasher.finish()));
        compile_c(&c_code, &partial, Speed::Quick)?;
        fs::rename(&partial, &program)
            .map_err(|e| Failure::Other(format!("Error: couldn't save the program: {e}")))?;
        let _ = fs::remove_file(partial.with_extension("c"));
    }
    Ok(program)
}

pub fn stem(path: &Path) -> String {
    path.file_stem().map_or_else(|| "program".into(), |s| s.to_string_lossy().into_owned())
}
