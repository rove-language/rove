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
//! use the libraries that come with Rove (math, json, cli, ...), and the
//! packages the page hands over first with `rove_add_package` (like
//! `page`, so the playground can run apps), but not files of its own.
//! `rove_check(len)` says what `rove check` says about a program that
//! compiles: promises it can break, and what's proved.

use std::cell::RefCell;
use std::collections::HashMap;

use rove_checker::{interface, Import, Imports};
use rove_reader::ast::StmtKind;
use rove_reader::{Program, RoveError};
use rove_translator::Unit;

thread_local! {
    /// Packages the page has handed over: name to source, like "page" to page.rv.
    static PACKAGES: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

/// Make a package's source known, so `use NAME` finds it.
pub fn add_package(name: &str, source: &str) {
    PACKAGES.with(|p| p.borrow_mut().insert(name.to_string(), source.to_string()));
}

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
            web: Vec::new(),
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

/// What `rove check` finds in a program without mistakes: reports of lines
/// sure to go wrong and promises that can be broken, or else what's proved.
pub fn check(filename: &str, source: &str) -> Result<String, String> {
    let mut done = Vec::new();
    load(&mut done, filename, source, "")?;
    let main = done.pop().expect("the program itself is last");
    let found = rove_checker::find_proofs(&main.program.statements, &main.checked);
    let mut notes: Vec<RoveError> = main.checked.notes.into_iter().chain(found.notes).collect();
    notes.sort_by_key(|n| n.span.map_or((0, 0), rove_checker::key));
    // One place, one note: the first is the more certain one.
    notes.dedup_by_key(|n| n.span.map(rove_checker::key));
    if !notes.is_empty() {
        let shown: Vec<String> = notes.iter().map(|n| n.report(filename, source)).collect();
        return Err(shown.join("\n\n"));
    }
    Ok(rove_checker::proved_lines(&found.proved).join("\n"))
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
        let package = PACKAGES.with(|p| p.borrow().get(&name.text).cloned());
        let (source, kind) = match (rove_library::standard_library(&name.text), package) {
            (Some(standard), _) => (standard.to_string(), "standard library"),
            (None, Some(package)) => (package, "package"),
            (None, None) => {
                let known = PACKAGES.with(|p| {
                    let mut names: Vec<String> = p.borrow().keys().cloned().collect();
                    names.sort();
                    names
                });
                let fix = if known.is_empty() {
                    "here a program can use the libraries that come with Rove, like math, json and cli; \
                     for your own libraries and packages, use the rove command."
                        .to_string()
                } else {
                    format!(
                        "here a program can use the libraries that come with Rove, like math, json and cli, \
                         and these packages: {}. For others, use the rove command.",
                        known.join(", ")
                    )
                };
                return Err(report(
                    RoveError::new(format!("I can't find a library called \"{}\".", name.text), name.span)
                        .with_fix(fix),
                ));
            }
        };
        let unit = match done.iter().position(|l| l.module == name.text) {
            Some(unit) => unit,
            None => load(done, &format!("{}.rv ({kind})", name.text), &source, &name.text)?,
        };
        imports.insert(name.text.clone(), Import::Rove(interface(&done[unit].program, &done[unit].checked, unit, &name.text)));
        uses.insert(name.text.clone(), unit);
    }
    let checked = rove_checker::check_all(&program, &imports, !module.is_empty())
        .map_err(|mistakes| mistakes.into_iter().map(report).collect::<Vec<_>>().join("\n\n"))?;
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
    answer(len, compile)
}

/// Check the input, a program that compiles; gives back the length of what's
/// proved (minus it for a report of what goes wrong).
#[no_mangle]
pub extern "C" fn rove_check(len: usize) -> isize {
    answer(len, check)
}

fn answer(len: usize, of: fn(&str, &str) -> Result<String, String>) -> isize {
    // SAFETY: as above.
    let (input, output) = unsafe { (&*std::ptr::addr_of!(INPUT), &mut *std::ptr::addr_of_mut!(OUTPUT)) };
    let text = String::from_utf8_lossy(&input[..len.min(input.len())]).into_owned();
    let (filename, source) = text.split_once('\n').unwrap_or(("main.rv", &text));
    let answer = std::panic::catch_unwind(|| of(filename, source)).unwrap_or_else(|_| {
        Err("Error: the Rove compiler itself went wrong on this program. This is a bug in Rove, not in your program."
            .to_string())
    });
    let (failed, text) = match answer {
        Ok(text) => (false, text),
        Err(report) => (true, report),
    };
    *output = text.into_bytes();
    if failed {
        -(output.len() as isize)
    } else {
        output.len() as isize
    }
}

/// Hand over a package: the input is "name\n" then its source. Gives back
/// 0, or -1 when the input has no name.
#[no_mangle]
pub extern "C" fn rove_add_package(len: usize) -> isize {
    // SAFETY: as above.
    let input = unsafe { &*std::ptr::addr_of!(INPUT) };
    let text = String::from_utf8_lossy(&input[..len.min(input.len())]).into_owned();
    match text.split_once('\n') {
        Some((name, source)) if !name.trim().is_empty() => {
            add_package(name.trim(), source);
            0
        }
        _ => -1,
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

    #[test]
    fn checks_promises() {
        let pages = |round| {
            format!("use math\n\nfn pages(items):\n    needs items >= 0\n    promises result * 20 >= items\n    return math.{round}(items / 20)\n")
        };
        let broken = check("main.rv", &pages("floor")).unwrap_err();
        assert!(broken.contains("when items is 1: it gives back 0") && broken.contains("main.rv, line 5"), "{broken}");
        assert_eq!(check("main.rv", &pages("ceil")).unwrap(), "pages keeps its promises, whatever whole numbers it's given.");
        assert_eq!(check("main.rv", "print(1)\n").unwrap(), "");
    }

    #[test]
    fn packages_handed_over() {
        let program = "use greet\nprint(greet.hello(\"Ada\"))\n";
        let missing = compile("main.rv", program).unwrap_err();
        assert!(missing.contains("can't find a library called \"greet\""), "{missing}");
        add_package("greet", "fn hello(name):\n    return \"Hello, {name}!\"\n");
        let js = compile("main.rv", program).unwrap();
        assert!(js.contains("Hello, "), "{js}");
        let other = compile("main.rv", "use nope\n").unwrap_err();
        assert!(other.contains("these packages: greet"), "{other}");
    }
}
