//! The Rove compiler, for web pages such as the playground: built as
//! WebAssembly, it turns a Rove program into JavaScript right in the
//! browser, with the same checks and reports as the `rove` command.
//!
//! ```text
//! cargo build --release -p rove-wasm --target wasm32-unknown-unknown
//! ```
//!
//! The page writes the program into memory from `rove_input(len)`, calls
//! `rove_compile(len)`, and reads the answer at `rove_output()`: its
//! length, or minus its length for a report of what's wrong. A program can
//! use the libraries that come with Rove (math, json, cli, ...), but not
//! files of its own.

use std::collections::HashMap;

use rove_checker::{interface, Import, Imports};
use rove_reader::ast::StmtKind;
use rove_reader::{Program, RoveError};
use rove_translator::Unit;

/// One file, read, checked and with its settings resolved.
struct Loaded {
    filename: String,
    text: String,
    module: String,
    program: Program,
    checked: rove_checker::Checked,
    resolved: rove_settings::Resolved,
    uses: HashMap<String, usize>,
}

/// Rove to JavaScript: the program's JavaScript, or the report that says
/// what's wrong.
pub fn compile(filename: &str, source: &str) -> Result<String, String> {
    let mut done = Vec::new();
    load(&mut done, filename, source, "")?;
    let units: Vec<Unit> = done
        .iter()
        .map(|l| Unit {
            program: &l.program,
            checked: &l.checked,
            resolved: &l.resolved,
            filename: l.filename.clone(),
            source: &l.text,
            module: l.module.clone(),
            uses: l.uses.clone(),
        })
        .collect();
    rove_translator::translate_all_js(&units).map_err(|p| {
        let file = &done[p.file];
        RoveError::new(p.message, p.span).with_fix(p.fix).report(&file.filename, &file.text)
    })
}

fn load(done: &mut Vec<Loaded>, filename: &str, text: &str, module: &str) -> Result<usize, String> {
    let report = |err: RoveError| err.report(filename, text);
    let mut program = rove_reader::read(text).map_err(report)?;
    rove_reader::lower::lower(&mut program).map_err(report)?;
    let mut imports = Imports::new();
    let mut uses = HashMap::new();
    for statement in &program.statements {
        let StmtKind::Use { module: name } = &statement.kind else { continue };
        if imports.contains_key(&name.text) {
            continue;
        }
        if let Some(builtin) = rove_library::builtin_module(&name.text) {
            imports.insert(name.text.clone(), Import::Builtin(builtin));
            continue;
        }
        let Some(standard) = rove_library::standard_library(&name.text) else {
            return Err(report(
                RoveError::new(format!("I can't find a library called \"{}\".", name.text), name.span).with_fix(
                    "here a program can use the libraries that come with Rove, like math, json and cli; \
                     for your own libraries and packages, use the rove command.",
                ),
            ));
        };
        let unit = match done.iter().position(|l| l.module == name.text) {
            Some(unit) => unit,
            None => load(done, &format!("{}.rv (standard library)", name.text), standard, &name.text)?,
        };
        imports.insert(name.text.clone(), Import::Rove(interface(&done[unit].program, unit, &name.text)));
        uses.insert(name.text.clone(), unit);
    }
    let checked = rove_checker::check_with(&program, &imports).map_err(report)?;
    let resolved = rove_settings::resolve(&program, &checked);
    done.push(Loaded {
        filename: filename.to_string(),
        text: text.to_string(),
        module: module.to_string(),
        program,
        checked,
        resolved,
        uses,
    });
    Ok(done.len() - 1)
}

// ---- What the page calls ----

static mut INPUT: Vec<u8> = Vec::new();
static mut OUTPUT: Vec<u8> = Vec::new();

/// Room for `len` bytes of input: "filename\n" then the program.
#[no_mangle]
pub extern "C" fn rove_input(len: usize) -> *mut u8 {
    // SAFETY: the page calls one function at a time, on one thread.
    unsafe {
        let input = &mut *std::ptr::addr_of_mut!(INPUT);
        *input = vec![0; len];
        input.as_mut_ptr()
    }
}

/// Compile the input; gives back the answer's length (minus it for a report).
#[no_mangle]
pub extern "C" fn rove_compile(len: usize) -> isize {
    // SAFETY: as above.
    let (input, output) = unsafe { (&*std::ptr::addr_of!(INPUT), &mut *std::ptr::addr_of_mut!(OUTPUT)) };
    let text = String::from_utf8_lossy(&input[..len.min(input.len())]).into_owned();
    let (filename, source) = text.split_once('\n').unwrap_or(("main.rv", &text));
    let answer = std::panic::catch_unwind(|| compile(filename, source)).unwrap_or_else(|_| {
        Err("Error: the Rove compiler itself went wrong on this program. This is a bug in Rove, not in your program."
            .to_string())
    });
    let (failed, text) = match answer {
        Ok(js) => (false, js),
        Err(report) => (true, report),
    };
    *output = text.into_bytes();
    if failed {
        -(output.len() as isize)
    } else {
        output.len() as isize
    }
}

#[no_mangle]
pub extern "C" fn rove_output() -> *const u8 {
    // SAFETY: as above.
    unsafe { (*std::ptr::addr_of!(OUTPUT)).as_ptr() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_and_reports() {
        let js = compile("main.rv", "print(\"hi\")\n").unwrap();
        assert!(js.contains("rv_print"));
        let report = compile("main.rv", "print(nme)\n").unwrap_err();
        assert!(report.contains("Error:"), "{report}");
        let with_std = compile("main.rv", "use cli\nprint(cli.success(\"ok\"))\n");
        assert!(with_std.is_ok(), "{with_std:?}");
    }
}
