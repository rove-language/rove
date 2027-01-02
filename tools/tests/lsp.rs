//! `rove lsp` talks to an editor: start it, send it what an editor would,
//! and check its answers.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdout, Command, Stdio};

struct Editor {
    server: Child,
    output: BufReader<ChildStdout>,
    next_id: usize,
}

impl Editor {
    fn start() -> Editor {
        let mut server = Command::new(env!("CARGO_BIN_EXE_rove"))
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("rove lsp starts");
        let output = BufReader::new(server.stdout.take().unwrap());
        Editor { server, output, next_id: 0 }
    }

    fn send(&mut self, body: &str) {
        let input = self.server.stdin.as_mut().unwrap();
        write!(input, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        input.flush().unwrap();
    }

    fn receive(&mut self) -> String {
        let mut length = 0;
        loop {
            let mut header = String::new();
            assert!(self.output.read_line(&mut header).unwrap() > 0, "rove lsp stopped");
            let header = header.trim();
            if header.is_empty() {
                break;
            }
            if let Some(n) = header.strip_prefix("Content-Length: ") {
                length = n.parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        self.output.read_exact(&mut body).unwrap();
        String::from_utf8(body).unwrap()
    }

    /// Ask something, and give back the answer (skipping other messages).
    fn ask(&mut self, method: &str, params: &str) -> String {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{params}}}"#));
        loop {
            let message = self.receive();
            if message.contains(&format!(r#""id":{id},"#)) {
                return message;
            }
        }
    }

    fn tell(&mut self, method: &str, params: &str) {
        self.send(&format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{params}}}"#));
    }

    /// The next list of mistakes the server sends.
    fn mistakes(&mut self) -> String {
        loop {
            let message = self.receive();
            if message.contains("textDocument/publishDiagnostics") {
                return message;
            }
        }
    }
}

fn at(uri: &str, line: usize, character: usize) -> String {
    format!(r#"{{"textDocument":{{"uri":"{uri}"}},"position":{{"line":{line},"character":{character}}}}}"#)
}

fn quoted(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

#[test]
fn answers_an_editor() {
    let folder = std::env::temp_dir().join(format!("rove-lsp-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("scores.rv");
    let program = "\
# Says hello, nicely or not.
fn greet(name) <style: friendly | formal = friendly>:
    return \"Hi {name}\"

var scores = [88, 42, 97]
sort(scores) <order: high_first>
print(greet(\"Ava\") <style: formal>)
";
    std::fs::write(&file, program).unwrap();
    let uri = format!("file://{}", file.display());

    let mut editor = Editor::start();
    let hello = editor.ask("initialize", r#"{"capabilities":{}}"#);
    assert!(hello.contains(r#""hoverProvider":true"#), "{hello}");
    editor.tell("initialized", "{}");

    // A file without mistakes gets an empty list.
    let open = format!(
        r#"{{"textDocument":{{"uri":"{uri}","languageId":"rove","version":1,"text":"{}"}}}}"#,
        quoted(program)
    );
    editor.tell("textDocument/didOpen", &open);
    let none = editor.mistakes();
    assert!(none.contains(r#""diagnostics":[]"#), "{none}");

    // Hover: a built-in, its setting, and a function with its comment.
    let sort = editor.ask("textDocument/hover", &at(&uri, 5, 1));
    assert!(sort.contains("Put a list in order") && sort.contains("low_first"), "{sort}");
    let order = editor.ask("textDocument/hover", &at(&uri, 5, 16));
    assert!(order.contains("A setting of `sort`"), "{order}");
    let greet = editor.ask("textDocument/hover", &at(&uri, 6, 7));
    assert!(greet.contains("fn greet(name) <style: friendly | formal = friendly>"), "{greet}");
    assert!(greet.contains("Says hello, nicely or not."), "{greet}");

    // Go to definition: from the call to where greet is written.
    let found = editor.ask("textDocument/definition", &at(&uri, 6, 7));
    assert!(found.contains(r#""start":{"line":1,"character":3}"#), "{found}");

    // A mistake as it's typed: underlined where `rove check` points.
    let wrong = program.replace("high_first", "biggest");
    let change = format!(
        r#"{{"textDocument":{{"uri":"{uri}","version":2}},"contentChanges":[{{"text":"{}"}}]}}"#,
        quoted(&wrong)
    );
    editor.tell("textDocument/didChange", &change);
    let mistake = editor.mistakes();
    assert!(mistake.contains("biggest"), "{mistake}");
    assert!(mistake.contains(r#""start":{"line":5,"character":21}"#), "{mistake}");

    // Completion inside a tag: the setting's choices.
    let typing = format!("{program}sort(scores) <order: ");
    let change = format!(
        r#"{{"textDocument":{{"uri":"{uri}","version":3}},"contentChanges":[{{"text":"{}"}}]}}"#,
        quoted(&typing)
    );
    editor.tell("textDocument/didChange", &change);
    let choices = editor.ask("textDocument/completion", &at(&uri, 7, 21));
    assert!(
        choices.contains(r#""label":"high_first""#) && choices.contains(r#""label":"low_first""#),
        "{choices}"
    );
    assert!(!choices.contains(r#""label":"print""#), "{choices}");

    // Signature help inside a call.
    let help = editor.ask("textDocument/signatureHelp", &at(&uri, 6, 12));
    assert!(help.contains("greet(name)"), "{help}");

    let bye = editor.ask("shutdown", "null");
    assert!(bye.contains(r#""result":null"#), "{bye}");
    editor.tell("exit", "null");
    assert!(editor.server.wait().unwrap().success());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn knows_using_on_a_library_function() {
    let folder = std::env::temp_dir().join(format!("rove-lsp-using-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("clock.rv");
    let program = "\
use time

using time.date <zone: \"UTC\">
print(time.date(0)[\"zone\"])
";
    std::fs::write(&file, program).unwrap();
    let uri = format!("file://{}", file.display());

    let mut editor = Editor::start();
    editor.ask("initialize", r#"{"capabilities":{}}"#);
    editor.tell("initialized", "{}");
    let open = format!(
        r#"{{"textDocument":{{"uri":"{uri}","languageId":"rove","version":1,"text":"{}"}}}}"#,
        quoted(program)
    );
    editor.tell("textDocument/didOpen", &open);
    let none = editor.mistakes();
    assert!(none.contains(r#""diagnostics":[]"#), "{none}");

    // Hover on the function's name in the using line, and on its setting.
    let date = editor.ask("textDocument/hover", &at(&uri, 2, 12));
    assert!(date.contains("time.date"), "{date}");
    let zone = editor.ask("textDocument/hover", &at(&uri, 2, 18));
    assert!(zone.contains("A setting of `date`"), "{zone}");

    // Completion inside the tag: time.date's settings.
    let typing = format!("{program}using time.date <");
    let change = format!(
        r#"{{"textDocument":{{"uri":"{uri}","version":2}},"contentChanges":[{{"text":"{}"}}]}}"#,
        quoted(&typing)
    );
    editor.tell("textDocument/didChange", &change);
    let settings = editor.ask("textDocument/completion", &at(&uri, 4, 17));
    assert!(settings.contains(r#""label":"zone""#), "{settings}");

    editor.ask("shutdown", "null");
    editor.tell("exit", "null");
    assert!(editor.server.wait().unwrap().success());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn knows_the_keys_of_a_dictionary() {
    let folder = std::env::temp_dir().join(format!("rove-lsp-dict-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("chat.rv");
    let program = "\
dict Message:
    id: number
    said: text
fn shown(all: list of Message):
    for m in all:
        print(m.id)
";
    std::fs::write(&file, program).unwrap();
    let uri = format!("file://{}", file.display());

    let mut editor = Editor::start();
    editor.ask("initialize", r#"{"capabilities":{}}"#);
    editor.tell("initialized", "{}");
    let open = format!(
        r#"{{"textDocument":{{"uri":"{uri}","languageId":"rove","version":1,"text":"{}"}}}}"#,
        quoted(program)
    );
    editor.tell("textDocument/didOpen", &open);
    editor.mistakes();
    let kind = editor.ask("textDocument/hover", &at(&uri, 3, 24));
    assert!(kind.contains("dict Message:\\n    id: number"), "{kind}");
    let keys = editor.ask("textDocument/completion", &at(&uri, 5, 16));
    assert!(keys.contains(r#""label":"id""#) && keys.contains(r#""label":"said""#), "{keys}");
    let more = format!("{program}let m = Message.from(1)\n");
    editor.tell(
        "textDocument/didChange",
        &format!(
            r#"{{"textDocument":{{"uri":"{uri}","version":2}},"contentChanges":[{{"text":"{}"}}]}}"#,
            quoted(&more)
        ),
    );
    editor.mistakes();
    let from = editor.ask("textDocument/completion", &at(&uri, 6, 16));
    assert!(
        from.contains(r#""label":"from""#)
            && from.contains(r#""label":"list_from""#)
            && !from.contains(r#""label":"add""#),
        "{from}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn shows_notes_and_what_is_proved() {
    let folder = std::env::temp_dir().join(format!("rove-lsp-notes-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("shop.rv");
    let program = "\
fn larger(a, b):
    promises result >= a and result >= b
    return if a > b: a else: b

fn half_off(price):
    needs price >= 0
    promises result < price
    return price - 1

fn discount(price):
    promises result >= 0
    return price - 5

print(larger(1, 2), half_off(10), discount(20))
";
    std::fs::write(&file, program).unwrap();
    let uri = format!("file://{}", file.display());

    let mut editor = Editor::start();
    editor.ask("initialize", r#"{"capabilities":{}}"#);
    editor.tell("initialized", "{}");
    let open = format!(
        r#"{{"textDocument":{{"uri":"{uri}","languageId":"rove","version":1,"text":"{}"}}}}"#,
        quoted(program)
    );
    editor.tell("textDocument/didOpen", &open);

    // A broken promise is a mistake, though the program can run.
    let notes = editor.mistakes();
    assert_eq!(notes.matches(r#""severity":1"#).count(), 1, "{notes}");
    assert!(!notes.contains(r#""severity":2"#), "{notes}");
    assert!(notes.contains("discount") && notes.contains(r#""line":10"#), "{notes}");
    assert!(!notes.contains("Note: "), "{notes}");

    // Hover shows what a function promises, and whether that's certain.
    let larger = editor.ask("textDocument/hover", &at(&uri, 13, 7));
    assert!(larger.contains("    promises result >= a and result >= b"), "{larger}");
    assert!(larger.contains("It keeps its promises"), "{larger}");
    let discount = editor.ask("textDocument/hover", &at(&uri, 9, 4));
    assert!(discount.contains("promises result >= 0"), "{discount}");
    assert!(!discount.contains("It keeps its promises"), "{discount}");

    // Once it's fixed, the mistake goes away.
    let fixed = program.replace("return price - 5", "return if price > 5: price - 5 else: 0");
    editor.tell(
        "textDocument/didChange",
        &format!(
            r#"{{"textDocument":{{"uri":"{uri}","version":2}},"contentChanges":[{{"text":"{}"}}]}}"#,
            quoted(&fixed)
        ),
    );
    let none = editor.mistakes();
    assert!(none.contains(r#""diagnostics":[]"#), "{none}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn knows_what_a_test_pretends() {
    let folder = std::env::temp_dir().join(format!("rove-lsp-pretend-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("sizes.rv");
    let program = "\
use files

fn size() = number(files.read(\"size.txt\"))

test \"fifty\":
    pretend files.read(path) = \"50\"
    expect size() == 50
    pretend size() = 7
    expect size() == 7
";
    std::fs::write(&file, program).unwrap();
    let uri = format!("file://{}", file.display());

    let mut editor = Editor::start();
    editor.ask("initialize", r#"{"capabilities":{}}"#);
    editor.tell("initialized", "{}");
    let open = format!(
        r#"{{"textDocument":{{"uri":"{uri}","languageId":"rove","version":1,"text":"{}"}}}}"#,
        quoted(program)
    );
    editor.tell("textDocument/didOpen", &open);
    let none = editor.mistakes();
    assert!(none.contains(r#""diagnostics":[]"#), "{none}");

    // The word itself, a library's function, and one of the file's own.
    let word = editor.ask("textDocument/hover", &at(&uri, 5, 6));
    assert!(word.contains("in place of a function"), "{word}");
    let read = editor.ask("textDocument/hover", &at(&uri, 5, 19));
    assert!(read.contains("files.read"), "{read}");
    let size = editor.ask("textDocument/definition", &at(&uri, 7, 13));
    assert!(size.contains(r#""line":2"#), "{size}");

    // The outline has the function once, and not what stands in for it.
    let outline = editor.ask("textDocument/documentSymbol", &format!(r#"{{"textDocument":{{"uri":"{uri}"}}}}"#));
    assert!(outline.contains(r#""name":"size""#) && !outline.contains("pretend"), "{outline}");

    editor.ask("shutdown", "null");
    editor.tell("exit", "null");
    assert!(editor.server.wait().unwrap().success());
    let _ = std::fs::remove_dir_all(&folder);
}
