//! Programs for web browsers: `rove build app.rv --web` and `rove web app.rv`.
//!
//! A program turns into JavaScript (see the translator's js.rs), put in a
//! folder with `rove-web.js`, which runs it in a page, and an `index.html`:
//!
//! ```text
//! app-web/
//!   index.html      the page (or your own app.html, if there's one)
//!   app.js          the program
//!   app.js.map      its source map, leading browser tools back to the .rv lines
//!   rove-web.js     runs it, and draws what the page package describes
//! ```
//!
//! With `--wasm` the program is WebAssembly instead (app.wasm): its C is
//! compiled with clang and the WASI C library (the "sysroot").
//!
//! Any web host can serve that folder as it is. `rove web` builds it,
//! serves it on this computer, and builds again (and reloads the page)
//! whenever a file in the program's folder changes.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use std::{env, fs, thread};

use crate::compile::{self, Failure};

/// The page side, kept next to every program built for the web.
pub const ROVE_WEB_JS: &str = include_str!("../../library/web/rove-web.js");

/// The WASI C library release Rove downloads when it isn't installed.
const SYSROOT_VERSION: &str = "25";
const SYSROOT_URL: &str =
    "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-25/wasi-sysroot-25.0.tar.gz";
const BUILTINS_URL: &str = "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-25/libclang_rt.builtins-wasm32-wasi-25.0.tar.gz";

/// What it takes to make WebAssembly.
struct Toolchain {
    cc: String,
    sysroot: PathBuf,
    /// clang's own helpers for WebAssembly (for 64-bit multiplication with
    /// overflow checks, and the like), which some clang installs lack.
    builtins: Option<PathBuf>,
}

/// Where Rove keeps what it downloads: $ROVE_HOME, or ~/.rove.
fn rove_home() -> PathBuf {
    if let Some(home) = env::var_os("ROVE_HOME") {
        return PathBuf::from(home);
    }
    let home = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")).unwrap_or_else(|| ".".into());
    PathBuf::from(home).join(".rove")
}

fn find_toolchain() -> Result<Toolchain, Failure> {
    let cc = env::var("ROVE_WEB_CC").unwrap_or_else(|_| "clang".into());
    let works = Command::new(&cc).arg("--version").output().is_ok_and(|o| o.status.success());
    if !works {
        return Err(Failure::Other(format!(
            "Error: to build for the web, Rove needs clang (with WebAssembly support), and I couldn't run \"{cc}\".\n\n  \
             Fix: install clang and lld: on Ubuntu or Debian, sudo apt install clang lld; on macOS,\n  \
             brew install llvm lld (Apple's clang can't make WebAssembly) and set ROVE_WEB_CC to\n  \
             $(brew --prefix llvm)/bin/clang."
        )));
    }
    let (sysroot, builtins) = match env::var_os("ROVE_WASI_SYSROOT") {
        Some(dir) => {
            let dir = PathBuf::from(dir);
            let builtins = find_builtins(dir.parent().unwrap_or(&dir));
            (dir, builtins)
        }
        None => {
            let base = rove_home().join(format!("wasi-{SYSROOT_VERSION}"));
            let sysroot = base.join(format!("wasi-sysroot-{SYSROOT_VERSION}.0"));
            if !sysroot.join("lib").is_dir() {
                download(&base)?;
            }
            let builtins = find_builtins(&base);
            (sysroot, builtins)
        }
    };
    Ok(Toolchain { cc, sysroot, builtins })
}

fn find_builtins(folder: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(folder).ok()?;
    for entry in entries.flatten() {
        let path = entry.path().join("libclang_rt.builtins-wasm32.a");
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

/// Get the WASI C library, once. It's about 65 MB, from the WebAssembly
/// project's own releases.
fn download(base: &Path) -> Result<(), Failure> {
    eprintln!("Getting the C library for WebAssembly (once, about 65 MB) into {}...", base.display());
    fs::create_dir_all(base)
        .map_err(|e| Failure::Other(format!("Error: couldn't make {}: {e}", base.display())))?;
    for url in [SYSROOT_URL, BUILTINS_URL] {
        let file = base.join("download.tar.gz");
        let got = Command::new("curl").args(["-fsSL", "-o"]).arg(&file).arg(url).status();
        if !got.is_ok_and(|s| s.success()) {
            return Err(Failure::Other(format!(
                "Error: I couldn't download {url}.\n\n  \
                 Fix: check the internet connection, or download it yourself, unpack it, and set\n  \
                 ROVE_WASI_SYSROOT to the wasi-sysroot folder inside."
            )));
        }
        let unpacked = Command::new("tar").arg("xzf").arg(&file).arg("-C").arg(base).status();
        let _ = fs::remove_file(&file);
        if !unpacked.is_ok_and(|s| s.success()) {
            return Err(Failure::Other(format!("Error: I couldn't unpack {url} into {}.", base.display())));
        }
    }
    Ok(())
}

/// Compile a program's C into WebAssembly at `wasm`.
fn compile_wasm(c_code: &str, wasm: &Path) -> Result<(), Failure> {
    if c_code.contains("\n/* rove-calls-c */\n") {
        return Err(Failure::Other(
            "Error: this program calls C with use c and c fn, which a web browser can't run.\n\n  \
             Fix: use the js library to call JavaScript instead, or keep the C part on a server."
                .into(),
        ));
    }
    let tools = find_toolchain()?;
    let c_path = wasm.with_file_name(format!(".rove-build-{}.c", compile::own_id()));
    fs::write(&c_path, c_code)
        .map_err(|e| Failure::Other(format!("Error: couldn't write {}: {e}", c_path.display())))?;
    let mut command = Command::new(&tools.cc);
    command
        .args([
            "--target=wasm32-wasip1",
            "-mexec-model=reactor",
            "-O2",
            "-w",
            "-std=gnu11",
            "-ffp-contract=off",
        ])
        .arg(format!("--sysroot={}", tools.sysroot.display()))
        .arg("-o")
        .arg(wasm)
        .arg(&c_path)
        .args(["-nodefaultlibs", "-lc"]);
    if let Some(builtins) = &tools.builtins {
        command.arg(builtins);
    }
    // Room for deep recursion, and the stack pointer for the page to put
    // back after a stop unwinds Rove code.
    command.args(["-Wl,-z,stack-size=8388608", "-Wl,--export=__stack_pointer", "-Wl,--strip-all"]);
    let result = crate::pieces::run_compiler(&mut command)
        .map_err(|e| Failure::Other(format!("Error: couldn't start {}: {e}", tools.cc)))?;
    if !result.status.success() {
        let said = String::from_utf8_lossy(&result.stderr);
        let fix = if said.contains("wasm-ld") || said.contains("unable to execute command") {
            "\n\n  Fix: clang needs wasm-ld to finish: install lld (sudo apt install lld, or brew install lld)."
        } else if said.contains("No available targets") || said.contains("unknown target") {
            "\n\n  Fix: this clang can't make WebAssembly. Install LLVM's own clang (on macOS: brew install llvm)\n  \
             and set ROVE_WEB_CC to it."
        } else {
            ""
        };
        return Err(Failure::Other(format!(
            "Error: I couldn't turn this program into WebAssembly.{fix}\n\nThe C compiler said:\n\n{said}"
        )));
    }
    let _ = fs::remove_file(&c_path);
    Ok(())
}

/// The page a program is shown in: the program's own `<name>.html` next to
/// it, if there is one, with the script added if it isn't there yet.
fn page_html(source_path: &Path, program: &str, live: bool) -> String {
    let stem = program.rsplit_once('.').map_or(program, |(s, _)| s);
    let live_mark = if live { " data-live=\"1\"" } else { "" };
    let script = format!("<script src=\"rove-web.js\" data-program=\"{program}\"{live_mark}></script>");
    let own = source_path.with_file_name(format!("{stem}.html"));
    if let Ok(html) = fs::read_to_string(&own) {
        if html.contains("rove-web.js") {
            // The page names the program file; it may be the other kind.
            let html = html.replace(&format!("{stem}.wasm\""), &format!("{program}\"")).replace(&format!("{stem}.js\""), &format!("{program}\""));
            return if live { html.replace("data-program=", "data-live=\"1\" data-program=") } else { html };
        }
        return match html.rfind("</body>") {
            Some(at) => format!("{}{script}\n{}", &html[..at], &html[at..]),
            None => format!("{html}\n{script}\n"),
        };
    }
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{stem}</title>\n</head>\n\
         <body>\n<div id=\"app\"></div>\n<pre id=\"rove-output\"></pre>\n{script}\n</body>\n</html>\n"
    )
}

/// rove-web.js with only what this page needs: a program built as
/// JavaScript needs nothing for WebAssembly, and only `rove web` reloads
/// the page. Without its comments, which are for people reading it.
fn rove_web_js(live: bool, wasm: bool) -> String {
    use rove_translator::js_small::{smaller, without_part};
    let mut js = ROVE_WEB_JS.to_string();
    if !wasm {
        js = without_part(&js, "wasm");
    }
    if !live {
        js = without_part(&js, "live");
    }
    format!("// rove-web.js, part of Rove (Apache License 2.0): github.com/rove-language/rove\n{}", smaller(&js))
}

/// Build a program for the web into `folder`: as JavaScript, or with
/// `wasm` as WebAssembly. Gives back the program file's name.
fn build_into(file: &Path, folder: &Path, live: bool, wasm: bool) -> Result<String, Failure> {
    let source = compile::load(file)?;
    let stem = compile::stem(file);
    let program = format!("{stem}.{}", if wasm { "wasm" } else { "js" });
    // Build beside, then move into place, so a page never loads half a file.
    // rove-web.js says that the folder is from an earlier build.
    if folder.join("index.html").exists() && !folder.join("rove-web.js").exists() {
        return Err(Failure::Other(format!(
            "Error: {0} has an index.html of its own, which this would overwrite.\n\n  Fix: build into another folder, or take that index.html out of {0} first. For a page of your own, save it as {stem}.html beside the program.",
            folder.display()
        )));
    }
    let partial = folder.join(format!(".{stem}.partial"));
    if wasm {
        let c_code = compile::to_c_for_page(&source)?;
        make_folder(folder)?;
        // A source map left from a JavaScript build would be for an old file.
        let _ = fs::remove_file(folder.join(format!("{stem}.js.map")));
        compile_wasm(&c_code, &partial)?;
    } else {
        // The source map leads a browser's developer tools from a line of
        // the JavaScript back to the .rv line it came from.
        let (js, map) = compile::to_js_for_page(&source, &program)?;
        make_folder(folder)?;
        fs::write(&partial, format!("{js}//# sourceMappingURL={program}.map\n"))
            .and_then(|_| fs::write(folder.join(format!("{program}.map")), map))
            .map_err(|e| Failure::Other(format!("Error: couldn't write into {}: {e}", folder.display())))?;
    }
    fs::rename(&partial, folder.join(&program))
        .map_err(|e| Failure::Other(format!("Error: couldn't write into {}: {e}", folder.display())))?;
    let write = |name: &str, text: &str| {
        fs::write(folder.join(name), text).map_err(|e| {
            Failure::Other(format!("Error: couldn't write {name} into {}: {e}", folder.display()))
        })
    };
    write("rove-web.js", &rove_web_js(live, wasm))?;
    write("index.html", &page_html(file, &program, live))?;
    Ok(program)
}

fn make_folder(folder: &Path) -> Result<(), Failure> {
    fs::create_dir_all(folder)
        .map_err(|e| Failure::Other(format!("Error: couldn't make the folder {}: {e}", folder.display())))
}

/// `rove build app.rv --web [-o folder]`
pub fn build(file: &Path, output: Option<PathBuf>, wasm: bool) -> Result<ExitCode, Failure> {
    let folder = output.unwrap_or_else(|| file.with_file_name(format!("{}-web", compile::stem(file))));
    let program = build_into(file, &folder, false, wasm)?;
    let size = fs::metadata(folder.join(&program)).map(|m| m.len()).unwrap_or(0);
    let kind = if wasm { "WebAssembly" } else { "JavaScript" };
    println!("Built {} ({} KB of {kind})", folder.display(), size / 1024);
    if !wasm {
        let js = fs::read_to_string(folder.join(&program)).unwrap_or_default();
        let top = file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let copied = copy_assets(&js, top, top, &folder, 0)?;
        if copied > 0 {
            println!("  With {copied} of its files (models, sounds, pictures)");
        }
    }
    println!("  Put the folder on any web host, or try it here with: rove web {}", file.display());
    Ok(ExitCode::SUCCESS)
}

/// What the server shows, and how it changes as the program is built again.
struct Live {
    /// Goes up with each build, so open pages know to load again.
    version: u64,
    /// The last build's mistake, shown on the page instead of the program.
    error: String,
}

/// `rove web app.rv [--port N]`: build, serve, and build again on changes.
pub fn serve(args: &[String]) -> Result<ExitCode, Failure> {
    let mut file = None;
    let mut port: u16 = 8000;
    let mut wasm = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--wasm" => {
                wasm = true;
                i += 1;
            }
            "--port" => {
                port = args.get(i + 1).and_then(|p| p.parse().ok()).ok_or_else(|| {
                    Failure::Other("Error: --port needs a number, like: rove web app.rv --port 3000".into())
                })?;
                i += 2;
            }
            other => {
                file = Some(PathBuf::from(other));
                i += 1;
            }
        }
    }
    let Some(file) = file else {
        return Err(Failure::Other("Error: tell me which file, like: rove web app.rv".into()));
    };
    let folder = env::temp_dir().join(format!("rove-web-{}-{}", compile::stem(&file), std::process::id()));
    let live = Arc::new(Mutex::new(Live { version: 1, error: String::new() }));
    // The first build must work, so mistakes show up right here.
    build_into(&file, &folder, true, wasm)?;

    let listener =
        (port..port.saturating_add(20)).find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok()).ok_or_else(
            || Failure::Other(format!("Error: I couldn't start a server on port {port} or the next 20.")),
        )?;
    let address = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    println!("Serving {} at http://localhost:{address}", file.display());
    println!("  It builds again, and the page reloads, when you save. Ctrl+C to stop.");

    let source_folder =
        file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")).to_path_buf();
    {
        let live = Arc::clone(&live);
        let file = file.clone();
        let folder = folder.clone();
        let watched = source_folder.clone();
        thread::spawn(move || watch(&file, &folder, &watched, &live, wasm));
    }
    for stream in listener.incoming().flatten() {
        let live = Arc::clone(&live);
        let folder = folder.clone();
        let source_folder = source_folder.clone();
        thread::spawn(move || {
            let _ = answer(stream, &folder, &source_folder, &live);
        });
    }
    Ok(ExitCode::SUCCESS)
}

/// Models, sounds and pictures, which other tools make and a program reads.
fn is_asset(path: &Path) -> bool {
    let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    ["glb", "wav", "mp3", "ogg", "png", "jpg", "jpeg", "webp", "gif", "svg"].contains(&kind.as_str())
}

/// Copies the models, sounds and pictures the program names, like
/// "models/fox.glb", beside the page, so the folder is all a web host needs.
fn copy_assets(program: &str, top: &Path, inside: &Path, folder: &Path, depth: usize) -> Result<usize, Failure> {
    let Ok(entries) = fs::read_dir(inside) else { return Ok(0) };
    let mut copied = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name.ends_with("-web") || name == "target" || name == "node_modules" || path == folder {
            continue;
        }
        if path.is_dir() {
            if depth < 4 {
                copied += copy_assets(program, top, &path, folder, depth + 1)?;
            }
            continue;
        }
        let Ok(relative) = path.strip_prefix(top) else { continue };
        let named = relative.to_string_lossy().replace('\\', "/");
        if !is_asset(&path) || !(program.contains(&format!("\"{named}\"")) || program.contains(&format!("\"./{named}\""))) {
            continue;
        }
        let to = folder.join(relative);
        if let Some(parent) = to.parent() {
            make_folder(parent)?;
        }
        fs::copy(&path, &to)
            .map_err(|e| Failure::Other(format!("Error: couldn't copy {named} into {}: {e}", folder.display())))?;
        copied += 1;
    }
    Ok(copied)
}

/// The newest change among the files a program is made from: Rove files,
/// the pages beside it, and the models, sounds and pictures it may read.
fn newest_change(folder: &Path, depth: usize) -> SystemTime {
    let mut newest = SystemTime::UNIX_EPOCH;
    let Ok(entries) = fs::read_dir(folder) else { return newest };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name.ends_with("-web") || name == "target" || name == "node_modules" {
            continue;
        }
        if path.is_dir() {
            if depth < 3 {
                newest = newest.max(newest_change(&path, depth + 1));
            }
            continue;
        }
        let watched = ["rv", "rove", "html"].iter().any(|ext| path.extension().is_some_and(|e| e == *ext));
        if watched || is_asset(&path) {
            if let Ok(modified) = entry.metadata().and_then(|m| m.modified()) {
                newest = newest.max(modified);
            }
        }
    }
    newest
}

fn watch(file: &Path, folder: &Path, source_folder: &Path, live: &Mutex<Live>, wasm: bool) {
    let mut seen = newest_change(source_folder, 0);
    loop {
        thread::sleep(Duration::from_millis(300));
        let now = newest_change(source_folder, 0);
        if now == seen {
            continue;
        }
        seen = now;
        let result = build_into(file, folder, true, wasm);
        let mut live = live.lock().unwrap();
        live.version += 1;
        match result {
            Ok(_) => {
                live.error.clear();
                println!("Built again: the page reloads.");
            }
            Err(report) => {
                eprintln!("{report}");
                live.error = report.to_string();
            }
        }
    }
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Answer one request: the built files, then files from the program's own
/// folder (pictures, styles), and the two the live page asks about.
fn answer(
    mut stream: TcpStream,
    folder: &Path,
    source_folder: &Path,
    live: &Mutex<Live>,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
            break;
        }
    }
    let mut words = first.split_whitespace();
    let _method = words.next().unwrap_or("");
    let target = words.next().unwrap_or("/");
    let path = target.split(['?', '#']).next().unwrap_or("/");
    let send = |stream: &mut TcpStream, status: &str, kind: &str, body: &[u8]| -> std::io::Result<()> {
        write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            body.len()
        )?;
        stream.write_all(body)
    };
    if path == "/__rove/version" {
        let version = live.lock().unwrap().version.to_string();
        return send(&mut stream, "200 OK", "text/plain", version.as_bytes());
    }
    if path == "/__rove/error" {
        let error = live.lock().unwrap().error.clone();
        return send(&mut stream, "200 OK", "text/plain; charset=utf-8", error.as_bytes());
    }
    let relative = percent_decode(path.trim_start_matches('/'));
    if relative.split('/').any(|part| part == "..") {
        return send(&mut stream, "403 Forbidden", "text/plain", b"Forbidden");
    }
    let relative = if relative.is_empty() || relative.ends_with('/') {
        format!("{relative}index.html")
    } else {
        relative
    };
    for base in [folder, source_folder] {
        let candidate = base.join(&relative);
        if candidate.is_file() {
            let mut body = Vec::new();
            fs::File::open(&candidate)?.read_to_end(&mut body)?;
            return send(&mut stream, "200 OK", content_type(&candidate), &body);
        }
    }
    send(&mut stream, "404 Not Found", "text/plain", format!("There's no {path} here.").as_bytes())
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&text[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
