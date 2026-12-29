//! `rove lsp`: help for code editors, as a language server.
//!
//! An editor like VS Code starts `rove lsp` in the background and talks to
//! it with the Language Server Protocol (LSP): JSON messages, each after a
//! `Content-Length:` line saying how long it is. The editor says "this file
//! is open, and here is its text", and asks things like "what is under the
//! mouse?"; `rove lsp` answers.
//!
//! What it offers:
//!
//! - **mistakes** and **notes**: the same ones `rove check` finds, underlined
//!   as you type
//! - **hover**: what a function, setting, value or keyword is
//! - **completion**: names, built-ins, a library's functions after `math.`,
//!   and a function's settings (and their choices) inside `< >`
//! - **go to definition**, also into libraries
//! - **the outline** of a file, and **help with a call's values**
//!
//! The pieces: [`json`] reads and writes the messages, [`index`] finds what
//! every name refers to, [`features`] answers each question, and [`text`]
//! turns editor positions into Rove's lines and columns.

mod features;
mod index;
pub mod json;
mod text;

use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::process::ExitCode;
use std::sync::mpsc;

use features::Document;
use json::{obj, Json};

use crate::compile::Failure;

pub fn serve(args: &[String]) -> Result<ExitCode, Failure> {
    if args.iter().any(|a| a == "--version") {
        println!("rove lsp {}", env!("CARGO_PKG_VERSION"));
        return Ok(ExitCode::SUCCESS);
    }
    // A bug inside the checker shouldn't print over the conversation.
    std::panic::set_hook(Box::new(|info| eprintln!("rove lsp: {info}")));

    // Messages are read on their own thread, so that while one is being
    // answered the next ones queue up, and a burst of typing is checked once.
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let stdin = io::stdin();
        let mut input = stdin.lock();
        while let Some(message) = read_message(&mut input) {
            if send.send(message).is_err() {
                break;
            }
        }
    });

    let mut server = Server { documents: HashMap::new(), shut_down: false, out: io::stdout() };
    while let Ok(first) = receive.recv() {
        let mut batch = vec![first];
        batch.extend(receive.try_iter());
        let mut changed = Vec::new();
        for message in batch {
            match server.handle(&message) {
                Step::Go => {}
                Step::Changed(uri) => {
                    if !changed.contains(&uri) {
                        changed.push(uri);
                    }
                }
                Step::Exit => {
                    return Ok(if server.shut_down { ExitCode::SUCCESS } else { ExitCode::FAILURE })
                }
            }
        }
        for uri in changed {
            server.publish(&uri);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// One message from the editor, or `None` when it has gone away.
fn read_message(input: &mut impl BufRead) -> Option<Json> {
    loop {
        let mut length = None;
        loop {
            let mut header = String::new();
            if input.read_line(&mut header).ok()? == 0 {
                return None;
            }
            let header = header.trim();
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    length = value.trim().parse::<usize>().ok();
                }
            }
        }
        let Some(length) = length else { continue };
        let mut body = vec![0; length];
        input.read_exact(&mut body).ok()?;
        if let Some(message) = json::parse(&String::from_utf8_lossy(&body)) {
            return Some(message);
        }
    }
}

enum Step {
    Go,
    /// A file's text changed, so its mistakes should be checked again.
    Changed(String),
    Exit,
}

struct Server {
    documents: HashMap<String, Document>,
    shut_down: bool,
    out: io::Stdout,
}

impl Server {
    fn send(&mut self, message: Json) {
        let body = message.to_string();
        let mut out = self.out.lock();
        let _ = write!(out, "Content-Length: {}\r\n\r\n{body}", body.len());
        let _ = out.flush();
    }

    fn reply(&mut self, id: &Json, result: Json) {
        self.send(obj([("jsonrpc", "2.0".into()), ("id", id.clone()), ("result", result)]));
    }

    fn reply_error(&mut self, id: &Json, code: i64, message: &str) {
        let error = obj([("code", Json::Number(code as f64)), ("message", message.into())]);
        self.send(obj([("jsonrpc", "2.0".into()), ("id", id.clone()), ("error", error)]));
    }

    fn publish(&mut self, uri: &str) {
        let Some(doc) = self.documents.get_mut(uri) else { return };
        let diagnostics = features::diagnostics(doc);
        let params = obj([("uri", uri.into()), ("diagnostics", diagnostics)]);
        self.send(obj([
            ("jsonrpc", "2.0".into()),
            ("method", "textDocument/publishDiagnostics".into()),
            ("params", params),
        ]));
    }

    fn handle(&mut self, message: &Json) -> Step {
        let method = message.get("method").as_str().unwrap_or("");
        let id = message.get("id");
        let params = message.get("params");
        let uri = params.get("textDocument").get("uri").as_str().unwrap_or("").to_string();
        match method {
            "initialize" => {
                let result = obj([
                    ("capabilities", capabilities()),
                    (
                        "serverInfo",
                        obj([("name", "rove lsp".into()), ("version", env!("CARGO_PKG_VERSION").into())]),
                    ),
                ]);
                self.reply(id, result);
            }
            "shutdown" => {
                self.shut_down = true;
                self.reply(id, Json::Null);
            }
            "exit" => return Step::Exit,
            "textDocument/didOpen" => {
                let text = params.get("textDocument").get("text").as_str().unwrap_or("").to_string();
                self.documents.insert(uri.clone(), Document::new(features::uri_path(&uri), text));
                return Step::Changed(uri);
            }
            "textDocument/didChange" => {
                // The whole text comes each time (the server asks for that).
                let text = params.get("contentChanges").as_list().last().and_then(|c| c.get("text").as_str());
                if let (Some(doc), Some(text)) = (self.documents.get_mut(&uri), text) {
                    doc.set_text(text.to_string());
                    return Step::Changed(uri);
                }
            }
            "textDocument/didSave" => {
                // A library the file uses may have changed on disk: read them again.
                if let Some(doc) = self.documents.get_mut(&uri) {
                    let text = std::mem::take(&mut doc.text);
                    doc.set_text(text);
                }
                // Other open files may use the one just saved.
                return Step::Changed(uri);
            }
            "textDocument/didClose" => {
                self.documents.remove(&uri);
                let params = obj([("uri", uri.as_str().into()), ("diagnostics", Json::List(Vec::new()))]);
                self.send(obj([
                    ("jsonrpc", "2.0".into()),
                    ("method", "textDocument/publishDiagnostics".into()),
                    ("params", params),
                ]));
            }
            "textDocument/hover"
            | "textDocument/completion"
            | "textDocument/definition"
            | "textDocument/signatureHelp"
            | "textDocument/documentSymbol" => {
                let result = match self.documents.get(&uri) {
                    Some(doc) => {
                        let lines = doc.lines();
                        let (line, col) = text::from_position(&lines, params.get("position"));
                        let answer =
                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match method {
                                "textDocument/hover" => features::hover(doc, line, col),
                                "textDocument/completion" => features::completion(doc, line, col),
                                "textDocument/definition" => features::definition(doc, &uri, line, col),
                                "textDocument/signatureHelp" => features::signature_help(doc, line, col),
                                _ => features::symbols(doc),
                            }));
                        answer.unwrap_or(Json::Null)
                    }
                    None => Json::Null,
                };
                self.reply(id, result);
            }
            _ if !id.is_null() => {
                if self.shut_down {
                    self.reply_error(id, -32600, "the server has been shut down");
                } else {
                    self.reply_error(id, -32601, &format!("rove lsp doesn't handle {method}"));
                }
            }
            _ => {} // a notification we don't need
        }
        Step::Go
    }
}

fn capabilities() -> Json {
    let triggers = |chars: &[&str]| Json::List(chars.iter().map(|c| Json::from(*c)).collect());
    obj([
        // 1: the editor sends the whole text on every change.
        ("textDocumentSync", obj([("openClose", true.into()), ("change", 1.into()), ("save", true.into())])),
        ("hoverProvider", true.into()),
        ("definitionProvider", true.into()),
        ("documentSymbolProvider", true.into()),
        ("completionProvider", obj([("triggerCharacters", triggers(&[".", "<", ":", ","]))])),
        ("signatureHelpProvider", obj([("triggerCharacters", triggers(&["(", ","]))])),
    ])
}
