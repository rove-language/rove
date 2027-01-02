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
mod check;
mod compile;
mod database;
mod load;
mod lsp;
mod new;
mod page_part;
mod files;
mod godot;
mod fix;
mod pieces;
mod project;
mod reads;
mod rows;
mod words;
mod settings;
mod examples;
mod test;
mod web;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use compile::{Failure, Speed};

const USAGE: &str = "Rove

  rove new NAME                a folder to start a project in: a program, a test, and a guide for AI tools
  rove run FILE.rv             run a program
  rove build FILE.rv [-o OUT]  make a fast program file you can share
      --static               with everything it needs inside, to run on computers without Rove
      --target KIND          for another kind of computer, like aarch64-linux-musl (needs zig)
      --web                  for web browsers: a folder with the page, to put on any web host
      --wasm                 the same, with the program as WebAssembly instead of JavaScript
      --godot                a part of a game made in Godot: node kinds, for the project it is in
      --board NAME           for a microcontroller board, like esp32 or pico: an Arduino sketch
                             (--board list shows them; --upload PORT also puts it on the board)
  rove web FILE.rv             try a program in the browser: serves it, and reloads it when you save
  rove test [FOLDER or FILE]   run every test block, and every .rv/.rove with a .out next to it
  rove test FILE.rv NAME       only the tests with NAME in their name, or in a section like '<setup>'
      --all                    show every test, also those that pass in a folder's files
  rove test docs/              run every Rove example in the .md pages there, and check its output
  rove test PAGE.md --fix      the same, and rewrite output blocks that differ
  rove test --js [...]         the same, with every program run as JavaScript
  rove check [FILE or FOLDER]  look for mistakes without running anything: in one file, or in the whole project
      --json                   the same as JSON, for programs and AI tools to read
      --fix                    write what was meant where that's clear, like nothing for None, and show those lines
  rove settings [NAME...]      list the built-ins, or explain some, like: rove settings sort split math
  rove guide [WORD...]         pages on the language and its packages, for AI tools, like: rove guide tasks
  rove c FILE.rv               show the C code Rove turns a program into
  rove js FILE.rv              show the JavaScript Rove turns a program into
  rove run --js FILE.rv        run a program as JavaScript, with node
  rove time FILE.rv            run, then show how long each named section like <setup> took
  rove cheats ROWS.jsonl CMD   try known cheats on a grader you already have, in any language, like:
                             rove cheats answers.jsonl python3 score.py (rove cheats on its own says more)
  rove add NAME or FOLDER      add a package to this project (--update to replace it; rove add on its own lists them)
  rove lsp                     help for code editors, like VS Code: mistakes as you type, hover, completion
  rove version                 which Rove this is, like: rove 0.7.0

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

/// Start the program and wait for it. Told to end (by `kill`, a service
/// manager or a closed terminal), rove passes it on: the program would go on
/// alone otherwise, and whoever started `rove run` couldn't know.
fn run_and_wait(command: &mut Command) -> std::io::Result<std::process::ExitStatus> {
    // `kill -9` gives rove no time to pass anything on, so Linux is asked to
    // end the program then.
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        extern "C" {
            fn prctl(option: i32, number: std::ffi::c_ulong) -> i32;
        }
        const PR_SET_PDEATHSIG: i32 = 1;
        const SIGTERM: std::ffi::c_ulong = 15;
        // SAFETY: prctl is one system call, which is allowed after a fork.
        unsafe {
            command.pre_exec(|| {
                prctl(PR_SET_PDEATHSIG, SIGTERM);
                Ok(())
            });
        }
    }
    let mut child = command.spawn()?;
    #[cfg(unix)]
    {
        use std::sync::atomic::{AtomicI32, Ordering};
        static PROGRAM: AtomicI32 = AtomicI32::new(0);
        extern "C" {
            fn signal(signal: i32, handler: usize) -> usize;
            fn kill(process: i32, signal: i32) -> i32;
        }
        extern "C" fn pass_on(number: i32) {
            // SAFETY: kill may be called from a handler.
            unsafe { kill(PROGRAM.load(Ordering::Relaxed), number) };
        }
        const SIGHUP: i32 = 1;
        const SIGTERM: i32 = 15;
        if let Ok(id) = i32::try_from(child.id()) {
            PROGRAM.store(id, Ordering::Relaxed);
            for number in [SIGHUP, SIGTERM] {
                // SAFETY: the handler only loads a number and calls kill.
                unsafe { signal(number, pass_on as *const () as usize) };
            }
        }
    }
    child.wait()
}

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
        "run" => need_file(rest, "run").and_then(|file| {
            if rest[1..].iter().any(|a| a == "--js") {
                eprintln!("Note: what comes after the file goes to the program, --js too. To run it as JavaScript: rove run --js {}", file.display());
            }
            run(&file, &rest[1..])
        }),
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
        "check" => check::check(rest),
        "c" => need_file(rest, "c").and_then(|file| show_c(&file)),
        "js" => need_file(rest, "js").and_then(|file| show_js(&file)),
        "new" => new::new(rest),
        "add" => add::add(rest),
        "cheats" => cheats(rest),
        "lsp" => lsp::serve(rest),
        "settings" => Ok(settings::show(rest)),
        "guide" => new::guide(rest),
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

/// `rove cheats`: the grade package's cheats.rv, from this project's
/// rove_packages if it has grade, or else from the packages the installer
/// brought. It needs nothing but Rove.
fn cheats(args: &[String]) -> Result<ExitCode, Failure> {
    let here = Path::new("rove_packages").join("grade").join("cheats.rv");
    let path = if here.is_file() {
        here
    } else {
        load::packages_folder()
            .map(|folder| folder.join("grade").join("cheats.rv"))
            .filter(|path| path.is_file())
            .ok_or_else(|| {
                Failure::Other(
                    "Error: rove cheats is part of the grade package, and it isn't here.\n\n  Fix: run Rove's installer again, which brings every package, or run rove add grade in this folder.".into(),
                )
            })?
    };
    run(&path, args)
}

fn run(path: &Path, program_args: &[String]) -> Result<ExitCode, Failure> {
    // `rove test --js` runs everything as JavaScript, examples in pages too.
    if std::env::var_os("ROVE_JS").is_some() {
        return run_js(path, program_args);
    }
    let source = compile::load(path)?;
    let program = compile::cached_program(&source)?;
    leave_interrupts_to_the_program();
    let status = run_and_wait(Command::new(&program.path).args(program_args))
        .map_err(|e| Failure::Other(format!("Error: couldn't start the program: {e}")))?;
    Ok(exit_code(status, program.calls_c))
}

/// `rove run --js`: the program as JavaScript, run with node. The output
/// is the same as `rove run`'s; this is how the two are compared.
/// A `rove run --js` that was killed leaves its folder behind. Folders a day
/// old whose process has ended go, so they don't pile up.
fn sweep_old_runs() {
    #[cfg(target_os = "linux")]
    for entry in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|n| n.strip_prefix("rove-js-")).and_then(|n| n.parse::<u32>().ok()) else {
            continue;
        };
        let age = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_some_and(|a| a.as_secs() > 86400) && !Path::new(&format!("/proc/{id}")).exists() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

pub fn run_js(path: &Path, program_args: &[String]) -> Result<ExitCode, Failure> {
    let source = compile::load(path)?;
    let js = compile::to_js(&source)?;
    let node = compile::node()?;
    let dir = std::env::temp_dir().join(format!("rove-js-{}", std::process::id()));
    sweep_old_runs();
    std::fs::create_dir_all(&dir).map_err(|e| Failure::Other(format!("Error: couldn't make {}: {e}", dir.display())))?;
    let file = dir.join(format!("{}.cjs", compile::stem(path)));
    std::fs::write(&file, js).map_err(|e| Failure::Other(format!("Error: couldn't write {}: {e}", file.display())))?;
    leave_interrupts_to_the_program();
    let status = run_and_wait(Command::new(node).arg(&file).args(program_args))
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
            // Nobody is left to print for (`rove run app.rv | head`), or
            // the terminal closed.
            1 | 13 => return Some(String::new()),
            15 => return Some("Stopped: another program, or the system, asked it to end.".into()),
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
        if !report.is_empty() {
            eprintln!("{report}");
        }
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
    let mut for_godot = false;
    let mut board: Option<String> = None;
    let mut upload: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" => {
                let Some(name) = args.get(i + 1) else {
                    return Err(Failure::Other("Error: -o needs a name for the program, like: rove build hello.rv -o hi".into()));
                };
                output = Some(PathBuf::from(name));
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
            "--godot" => {
                for_godot = true;
                i += 1;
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
            other if other.starts_with("--") => {
                return Err(Failure::Other(format!(
                    "Error: rove build has no option called {other}. It has -o, --static, --web, --wasm, --godot, --target, --board and --upload."
                )));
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
    if for_godot {
        return godot::build(&file, output, how.target);
    }
    if let Some(board) = board {
        return board::build(&board::Request { file, board, output, upload });
    }
    if upload.is_some() {
        return Err(Failure::Other("Error: --upload goes with --board, like: --board esp32 --upload /dev/ttyUSB0".into()));
    }
    let output = output.unwrap_or_else(|| {
        let name = format!("{}{}", compile::stem(&file), std::env::consts::EXE_SUFFIX);
        file.with_file_name(name)
    });
    if output.is_dir() {
        return Err(Failure::Other(format!(
            "Error: there's a folder called {0}, so the program can't have that name.\n\n  Fix: give it another one, like: rove build {1} -o {0}-app",
            output.display(),
            file.display()
        )));
    }
    if same_file(&file, &output) {
        return Err(Failure::Other(format!(
            "Error: -o {} would put the program in place of the code it's made from.\n\n  Fix: give it another name.",
            output.display()
        )));
    }
    let source = compile::load(&file)?;
    let c_code = compile::to_c(&source)?;
    // Under a name of its own until it's done, as the C is written next to it:
    // app.c may be yours.
    let partial = output.with_file_name(format!(".rove-build-{}{}", compile::own_id(), std::env::consts::EXE_SUFFIX));
    let built = compile::compile_c_for(&c_code, &partial, Speed::Full, &how).and_then(|()| {
        std::fs::rename(&partial, &output)
            .map_err(|e| Failure::Other(format!("Error: couldn't write {}: {e}", output.display())))
    });
    // When the C compiler finds a mistake that isn't in your code, its
    // message says where the C is, for the report.
    let wanted = built.is_err() && !compile::calls_c(&c_code);
    for left in ["c", "c.o", "bridge.cpp", "bridge.o"].into_iter().filter(|_| !wanted) {
        let _ = std::fs::remove_file(partial.with_extension(left));
    }
    if built.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    built?;
    println!("Built {}", output.display());
    Ok(ExitCode::SUCCESS)
}

/// Do these two name one file that's there?
fn same_file(one: &Path, other: &Path) -> bool {
    matches!((one.canonicalize(), other.canonicalize()), (Ok(one), Ok(other)) if one == other)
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
