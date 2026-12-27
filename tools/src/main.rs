//! `rove`: one command for everything.
//!
//! ```text
//! rove new my_app           a folder to start a project in
//! rove run hello.rv        run a program
//! rove build hello.rv      make a fast program file
//! rove test [folder]       run test blocks, and every .rv with a .out next to it
//! rove check hello.rv      look for mistakes without running
//! rove settings [name]     list the built-ins, or one built-in's settings
//! rove c hello.rv          show the C code Rove makes
//! rove add robot           add a package to this project
//! rove web app.rv          try a program in the browser, reloading on save
//! rove time hello.rv        run, then show how long each named section took
//! rove lsp                  help for code editors (started by the editor)
//! ```

mod add;
mod board;
mod compile;
mod database;
mod load;
mod lsp;
mod new;
mod files;
mod pieces;
mod project;
mod reads;
mod words;
mod settings;
mod examples;
mod test;
mod web;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use compile::{Failure, Speed};
use lsp::json::{obj, Json};

const USAGE: &str = "Rove

  rove new NAME                a folder to start a project in: a program, a test, and a guide for AI tools
  rove run FILE.rv             run a program
  rove build FILE.rv [-o OUT]  make a fast program file you can share
      --static               with everything it needs inside, to run on computers without Rove
      --target KIND          for another kind of computer, like aarch64-linux-musl (needs zig)
      --web                  for web browsers: a folder with the page, to put on any web host
      --wasm                 the same, with the program as WebAssembly instead of JavaScript
      --board NAME           for a microcontroller board, like esp32 or pico: an Arduino sketch
                             (--board list shows them; --upload PORT also puts it on the board)
  rove web FILE.rv             try a program in the browser: serves it, and reloads it when you save
  rove test [FOLDER or FILE]   run every test block, and every .rv/.rove with a .out next to it
  rove test FILE.rv NAME       only the tests with NAME in their name, or in a section like '<setup>'
  rove test docs/              run every Rove example in the .md pages there, and check its output
  rove test PAGE.md --fix      the same, and rewrite output blocks that differ
  rove test --js [...]         the same, with every program run as JavaScript
  rove check FILE.rv           look for mistakes without running anything
      --json                   the same as JSON, for programs and AI tools to read
  rove settings [NAME]         list the built-ins, or the settings of one, like: rove settings sort
  rove c FILE.rv               show the C code Rove turns a program into
  rove js FILE.rv              show the JavaScript Rove turns a program into
  rove run --js FILE.rv        run a program as JavaScript, with node
  rove time FILE.rv            run, then show how long each named section like <setup> took
  rove add NAME or FOLDER      add a package to this project (--update to replace it; rove add on its own lists them)
  rove lsp                     help for code editors, like VS Code: mistakes as you type, hover, completion
  rove version                 which Rove this is, like: rove 0.5.0

  rove FILE.rv                 the same as rove run FILE.rv
";

/// Reading and checking walk the program recursively, so a long program
/// needs a deeper stack than the main thread's. Run everything on a thread
/// with room, or right here if that thread can't start.
fn main() -> ExitCode {
    quiet_when_output_closes();
    const STACK: usize = 64 * 1024 * 1024;
    match std::thread::Builder::new().stack_size(STACK).spawn(rove) {
        Ok(worker) => worker.join().unwrap_or(ExitCode::FAILURE),
        Err(_) => rove(),
    }
}

/// `rove c hello.rv | head` closes our output early. Rust would then
/// panic with "Broken pipe"; like other command-line tools, just stop.
#[cfg(unix)]
fn quiet_when_output_closes() {
    extern "C" {
        fn signal(signal: i32, handler: usize) -> usize;
    }
    const SIGPIPE: i32 = 13; // the same on Linux and macOS
    const SIG_DFL: usize = 0;
    // SAFETY: setting a signal back to its default action, before any
    // other thread starts.
    unsafe {
        signal(SIGPIPE, SIG_DFL);
    }
}

#[cfg(not(unix))]
fn quiet_when_output_closes() {}

/// While the program runs, Ctrl-C and Ctrl-\ are for it: the terminal
/// sends them to both of us, and if rove stopped then, the program would be
/// left running without it. A handler that does nothing (not "ignore",
/// which the program would inherit) lets rove wait and then report how the
/// program ended.
#[cfg(unix)]
pub fn leave_interrupts_to_the_program() {
    extern "C" {
        fn signal(signal: i32, handler: usize) -> usize;
    }
    extern "C" fn nothing(_: i32) {}
    const SIGINT: i32 = 2;
    const SIGQUIT: i32 = 3;
    // SAFETY: the handler does nothing, so it's safe whenever it runs.
    unsafe {
        signal(SIGINT, nothing as *const () as usize);
        signal(SIGQUIT, nothing as *const () as usize);
    }
}

#[cfg(not(unix))]
pub fn leave_interrupts_to_the_program() {}

fn rove() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    };
    let rest = &args[1..];
    let result = match command.as_str() {
        "help" | "-h" | "--help" => {
            print!("{USAGE}");
            Ok(ExitCode::SUCCESS)
        }
        "version" | "--version" | "-V" => {
            println!("rove {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        "run" if rest.first().is_some_and(|a| a == "--js") => {
            need_file(&rest[1..], "run --js").and_then(|file| run_js(&file, &rest[2..]))
        }
        "run" => need_file(rest, "run").and_then(|file| run(&file, &rest[1..])),
        "time" => need_file(rest, "time").and_then(|file| {
            std::env::set_var("ROVE_TIME", "1");
            run(&file, &rest[1..])
        }),
        "build" => build(rest),
        "web" => web::serve(rest),
        "test" if rest.iter().any(|a| a == "--js") => {
            std::env::set_var("ROVE_JS", "1");
            let rest: Vec<String> = rest.iter().filter(|a| *a != "--js").cloned().collect();
            Ok(test::run_tests(&rest))
        }
        "test" => Ok(test::run_tests(rest)),
        "check" => {
            let json = rest.iter().any(|a| a == "--json");
            let rest: Vec<String> = rest.iter().filter(|a| *a != "--json").cloned().collect();
            need_file(&rest, "check").and_then(|file| if json { check_json(&file) } else { check(&file) })
        }
        "c" => need_file(rest, "c").and_then(|file| show_c(&file)),
        "js" => need_file(rest, "js").and_then(|file| show_js(&file)),
        "new" => new::new(rest),
        "add" => add::add(rest),
        "lsp" => lsp::serve(rest),
        "settings" => Ok(settings::show(rest.first().map(String::as_str))),
        file if file.ends_with(".rv") => run(Path::new(file), rest),
        other => Err(Failure::Other(format!("Error: I don't know the command \"{other}\".\n\n{USAGE}"))),
    };
    match result {
        Ok(code) => code,
        Err(report) => {
            eprintln!("{report}");
            ExitCode::FAILURE
        }
    }
}

fn need_file(args: &[String], command: &str) -> Result<PathBuf, Failure> {
    match args.first() {
        Some(file) => Ok(PathBuf::from(file)),
        None => Err(Failure::Other(format!("Error: tell me which file, like: rove {command} hello.rv"))),
    }
}

fn run(path: &Path, program_args: &[String]) -> Result<ExitCode, Failure> {
    // `rove test --js` runs everything as JavaScript, examples in pages too.
    if std::env::var_os("ROVE_JS").is_some() {
        return run_js(path, program_args);
    }
    let source = compile::load(path)?;
    let program = compile::cached_program(&source)?;
    leave_interrupts_to_the_program();
    let status = Command::new(&program.path)
        .args(program_args)
        .status()
        .map_err(|e| Failure::Other(format!("Error: couldn't start the program: {e}")))?;
    Ok(exit_code(status, program.calls_c))
}

/// `rove run --js`: the program as JavaScript, run with node. The output
/// is the same as `rove run`'s; this is how the two are compared.
pub fn run_js(path: &Path, program_args: &[String]) -> Result<ExitCode, Failure> {
    let source = compile::load(path)?;
    let js = compile::to_js(&source)?;
    let node = compile::node()?;
    let dir = std::env::temp_dir().join(format!("rove-js-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| Failure::Other(format!("Error: couldn't make {}: {e}", dir.display())))?;
    let file = dir.join(format!("{}.cjs", compile::stem(path)));
    std::fs::write(&file, js).map_err(|e| Failure::Other(format!("Error: couldn't write {}: {e}", file.display())))?;
    leave_interrupts_to_the_program();
    let status = Command::new(node)
        .arg(&file)
        .args(program_args)
        .status()
        .map_err(|e| Failure::Other(format!("Error: couldn't start node: {e}")));
    let _ = std::fs::remove_dir_all(&dir);
    Ok(exit_code(status?, false))
}

/// What to say when the program was stopped by the system rather than
/// ending by itself, like a crash. `None` if it ended normally.
/// `calls_c`: the program calls C code, which may be where it crashed.
pub fn crash_report(status: std::process::ExitStatus, calls_c: bool) -> Option<String> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        let signal = status.signal()?;
        let what = match signal {
            11 => "it crashed (segmentation fault)".to_string(),
            10 | 7 => "it crashed (bus error)".to_string(),
            6 => "it crashed (abort)".to_string(),
            8 => "it crashed (arithmetic error)".to_string(),
            9 => "it was killed, maybe because it used too much memory".to_string(),
            2 => return Some("\nStopped: you pressed Ctrl+C.".into()),
            n => format!("it was stopped by signal {n}"),
        };
        let fix = if signal == 9 {
            "if the program keeps a text, list or dictionary that grows without end, that's the\n  \
             likely cause: the computer stopped it before it took all the memory. If not, it may be a\n  \
             bug in Rove: please report it, with the program."
        } else if calls_c {
            "this program calls C (with c fn lines), so the crash is most likely in C: a value the\n  \
             C code didn't expect, a c fn line that doesn't match the C function, or memory used\n  \
             after it was freed. If not, it's a bug in Rove: please report it, with the program."
        } else {
            "this is a bug in Rove, not in your program. Please report it, with the program."
        };
        Some(format!("Stopped: the program ended without a message: {what}.\n\n  Fix: {fix}"))
    }
    #[cfg(not(unix))]
    {
        let _ = status;
        None
    }
}

pub fn exit_code(status: std::process::ExitStatus, calls_c: bool) -> ExitCode {
    if let Some(report) = crash_report(status, calls_c) {
        eprintln!("{report}");
        return ExitCode::FAILURE;
    }
    match status.code() {
        Some(0) => ExitCode::SUCCESS,
        Some(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        None => ExitCode::FAILURE,
    }
}

fn build(args: &[String]) -> Result<ExitCode, Failure> {
    let mut file = None;
    let mut output = None;
    let mut how = compile::BuildFor::default();
    let mut for_web = false;
    let mut wasm = false;
    let mut board: Option<String> = None;
    let mut upload: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" => {
                output = args.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--static" => {
                how.single_file = true;
                i += 1;
            }
            "--web" => {
                for_web = true;
                i += 1;
            }
            "--wasm" => {
                for_web = true;
                wasm = true;
                i += 1;
            }
            "--board" => {
                let Some(name) = args.get(i + 1) else {
                    return Err(Failure::Other(
                        "Error: --board needs the board's name, like: rove build robot.rv --board esp32".into(),
                    ));
                };
                if name == "list" {
                    print!("{}", board::list());
                    return Ok(ExitCode::SUCCESS);
                }
                board = Some(name.clone());
                i += 2;
            }
            "--upload" => {
                let Some(port) = args.get(i + 1) else {
                    return Err(Failure::Other(
                        "Error: --upload needs the board's port, like: --upload /dev/ttyUSB0 (or COM3 on Windows)"
                            .into(),
                    ));
                };
                upload = Some(port.clone());
                i += 2;
            }
            "--target" => {
                let Some(target) = args.get(i + 1) else {
                    return Err(Failure::Other(
                        "Error: --target needs the kind of computer, like: rove build app.rv --target aarch64-linux-musl"
                            .into(),
                    ));
                };
                how.target = Some(target.clone());
                // A program for another computer can't count on its libraries.
                how.single_file = true;
                i += 2;
            }
            other => {
                file = Some(PathBuf::from(other));
                i += 1;
            }
        }
    }
    let Some(file) = file else {
        return Err(Failure::Other("Error: tell me which file, like: rove build hello.rv".into()));
    };
    if for_web {
        return web::build(&file, output, wasm);
    }
    if let Some(board) = board {
        return board::build(&board::Request { file, board, output, upload });
    }
    if upload.is_some() {
        return Err(Failure::Other("Error: --upload goes with --board, like: --board esp32 --upload /dev/ttyUSB0".into()));
    }
    let source = compile::load(&file)?;
    let c_code = compile::to_c(&source)?;
    let output = output.unwrap_or_else(|| {
        let name = format!("{}{}", compile::stem(&file), std::env::consts::EXE_SUFFIX);
        file.with_file_name(name)
    });
    compile::compile_c_for(&c_code, &output, Speed::Full, &how)?;
    let _ = std::fs::remove_file(output.with_extension("c"));
    println!("Built {}", output.display());
    Ok(ExitCode::SUCCESS)
}

fn check(path: &Path) -> Result<ExitCode, Failure> {
    let source = compile::load(path)?;
    for note in compile::notes(&source)? {
        println!("{}\n", note.shown());
    }
    println!("No mistakes found in {}.", source.filename);
    Ok(ExitCode::SUCCESS)
}

/// `rove check --json`: {"ok": ..., "mistakes": [...], "notes": [...]}, on
/// one line of its own output, whatever was found.
fn check_json(path: &Path) -> Result<ExitCode, Failure> {
    let (mistakes, notes) = match compile::load(path).and_then(|source| compile::notes(&source)) {
        Ok(notes) => (Vec::new(), notes.iter().map(mistake_json).collect()),
        Err(Failure::Rove(report)) => (report.0.iter().map(mistake_json).collect(), Vec::new()),
        Err(Failure::Other(message)) => (vec![obj([("message", message.as_str().into())])], Vec::new()),
    };
    let ok = mistakes.is_empty();
    println!("{}", obj([("ok", Json::Bool(ok)), ("mistakes", Json::List(mistakes)), ("notes", Json::List(notes))]).to_string());
    Ok(if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn mistake_json(mistake: &compile::Mistake) -> Json {
    let error = &mistake.error;
    let or_null = |text: &Option<String>| text.as_deref().map_or(Json::Null, Json::from);
    let place = |of: fn(&rove_reader::Span) -> usize| {
        error.span.as_ref().map_or(Json::Null, |span| Json::Number(of(span) as f64))
    };
    let code = error.span.and_then(|span| mistake.text.split('\n').nth(span.line - 1));
    obj([
        ("file", mistake.filename.as_str().into()),
        ("line", place(|s| s.line)),
        ("column", place(|s| s.col)),
        ("length", place(|s| s.len)),
        ("message", error.message.as_str().into()),
        ("hint", or_null(&error.pointer)),
        ("fix", or_null(&error.fix)),
        ("code", code.map_or(Json::Null, |c| c.trim_end().into())),
    ])
}

fn show_js(path: &Path) -> Result<ExitCode, Failure> {
    let source = compile::load(path)?;
    print!("{}", compile::to_js(&source)?);
    Ok(ExitCode::SUCCESS)
}

fn show_c(path: &Path) -> Result<ExitCode, Failure> {
    let source = compile::load(path)?;
    print!("{}", compile::to_c(&source)?);
    Ok(ExitCode::SUCCESS)
}
