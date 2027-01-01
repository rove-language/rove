//! Serving many at once: one connection that stops reading, or closes
//! early, must not hold up or cut off the others.

use std::process::Command;

const PROGRAM: &str = r#"use net
use files

let BIG = 20000000

fn many(letter, size):
    var t = letter
    while t.length < size:
        t += t
    return t.slice(0, size)

fn read_all(connection, most):
    var got = 0
    while got < most:
        let more = net.receive(connection, 5)
        if more == nothing or more == "":
            return got
        got += net.byte_size(more)
    return got

let server = net.listen("localhost", 0)
let port = net.port(server)
let slow = net.connect("localhost", port, 5)
let to_slow = net.accept(server, 5)
let quick = net.connect("localhost", port, 5)
let to_quick = net.accept(server, 5)
let _ = net.ready([server], 0.01)

# Nobody reads these yet, so neither would ever end if sending waited.
files.write("big.txt", many("x", BIG))
print(net.send_file(to_slow, "big.txt"))
print(net.send(to_slow, "the end"))

net.send(to_quick, "hello")
print(net.receive(quick, 5))

# Closed, but what was sent still arrives, all of it.
net.close(to_slow)
net.close(to_slow)
print(read_all(slow, BIG + 7) == BIG + 7)
print(net.receive(slow, 5) == "")

# One that never reads is hung up on, and doesn't fill the memory.
var sent = 0
let more = many("y", 1000000)
while sent < 100 and net.send(to_quick, more):
    sent += 1
print(sent < 100)
print("done")
"#;

#[test]
fn a_connection_that_stops_reading_holds_up_nobody() {
    let dir = std::env::temp_dir().join(format!("rove-net-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("many.rv"), PROGRAM).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rove")).args(["run", "many.rv"]).current_dir(&dir).output().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "true\ntrue\nhello\ntrue\ntrue\ntrue\ndone\n",
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

const PROGRAMS: &str = r#"use net
use time

fn all(connection):
    var got = ""
    while true:
        let more = net.receive(connection, 10)
        if more == nothing or more == "":
            return got
        got += more

# One that is told everything at once, and fails.
let counting = net.run(["sh", "-c", "cat; echo oh >&2; exit 3"], {"input": "a \"b\" $HOME\n"})
print(net.ready([counting], 10) == [counting])
print(all(counting).trim())
let how = net.outcome(counting)
print("{how["code"]} {how["errors"].trim()}")

# One that is typed to.
let echo = net.run(["cat"], {})
net.send(echo, "one\n")
print(net.receive(echo, 10).trim())
net.send(echo, "two\n")
print(net.receive(echo, 10).trim())

# Two at once, and stopping one that would take a minute.
let start = time.now()
let slow = net.run(["sleep", "60"], {})
let quick = net.run(["echo", "quick"], {})
print(net.ready([slow, quick], 10) == [quick])
net.close(slow)
net.close(echo)
print(time.now() - start < 30)

match attempt(fn() = net.run(["no-such-program-here"], {})):
    ok(_) => print("started")
    err(why) => print(why.contains("no-such-program-here"))
"#;

#[test]
fn programs_run_beside_the_connections() {
    let dir = std::env::temp_dir().join(format!("rove-net-run-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("programs.rv");
    std::fs::write(&source, PROGRAMS).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_rove")).arg("run").arg(&source).current_dir(&dir).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "true\na \"b\" $HOME\n3 oh\none\ntwo\ntrue\ntrue\ntrue\n",
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

const ASKING: &str = r#"use http
use net

fn told(method, path, body):
    match http.start(method, "http://127.0.0.1:PORT{path}", body, {"X-Key": "k"}):
        ok(g) =>
            var going = g
            var got = ""
            while not going.ended:
                got += http.more(going)
            return "{going.response.status} {got} {going.problem != ""}"
        err(why) => return why

print(told("GET", "/a", ""))
print(told("POST", "/b", "two words"))
print(told("GET", "/cut", ""))
var one = http.start("GET", "http://127.0.0.1:PORT/wait") or else stop("it didn't start")
var two = http.start("GET", "http://127.0.0.1:PORT/a") or else stop("it didn't start")
print(net.ready([one.connection, two.connection], 10) == [two.connection])
http.stop_waiting(one)
print(one.problem)
match http.start("GET", "http://127.0.0.1:PORT/", "", {"A": "b\r\nC: d"}):
    ok(_) => print("two headers from one")
    err(_) => print("refused")
"#;

#[test]
fn websites_are_heard_beside_the_connections() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            std::thread::spawn(move || {
                let mut got = Vec::new();
                let mut chunk = [0u8; 4096];
                loop {
                    let Ok(n) = stream.read(&mut chunk) else { return };
                    if n == 0 {
                        return;
                    }
                    got.extend_from_slice(&chunk[..n]);
                    let said = String::from_utf8_lossy(&got).into_owned();
                    let Some(end) = said.find("\r\n\r\n") else { continue };
                    let (head, body) = (&said[..end], &said[end + 4..]);
                    if head.starts_with("POST") && body.len() < 9 {
                        continue;
                    }
                    if head.contains("/wait") {
                        std::thread::sleep(std::time::Duration::from_secs(30));
                    }
                    let key = head.to_lowercase().contains("x-key: k\r\n");
                    let method = head.split(' ').next().unwrap();
                    let words = format!("{method} [{body}] {key}");
                    let len = words.len() + if head.contains("/cut") { 9 } else { 0 };
                    let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n{words}");
                    return;
                }
            });
        }
    });
    let dir = std::env::temp_dir().join(format!("rove-net-ask-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("asking.rv");
    std::fs::write(&source, ASKING.replace("PORT", &port.to_string())).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_rove"))
        .arg("run")
        .arg(&source)
        .current_dir(&dir)
        .env("NO_PROXY", "127.0.0.1")
        .env("no_proxy", "127.0.0.1")
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "200 GET [] true false\n200 POST [two words] true false\n200 GET [] true true\ntrue\nstopped\nrefused\n",
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

// A picture made in the program, or what a visitor typed, can have a zero
// byte in it. That's no end of the text: all of it arrives.
const ZEROS: &str = r#"use net

let server = net.listen("localhost", 0)
let client = net.connect("localhost", net.port(server), 5)
let visitor = net.accept(server, 5)

fn all(size):
    var got = ""
    while net.byte_size(got) < size:
        let more = net.receive(client, 5)
        if more == nothing or more == "":
            return got
        got += more
    return got

print(net.send(visitor, "a\u{0}b\u{0}"))
print(all(4) == "a\u{0}b\u{0}")

# The same in a WebSocket's message: two bytes that say how long it is, then it.
print(net.send_message(visitor, "a\u{0}b"))
let framed = all(5)
print("{framed.ends_with("a\u{0}b")} {net.byte_size(framed) > 3}")

# A name is another matter: the system would read only the start of it.
match attempt(fn() = net.connect("localhost\u{0}.example.com", 80, 1)):
    ok(_) => print("connected")
    err(why) => print(why)
"#;

#[test]
fn a_zero_byte_is_sent_like_any_other() {
    let dir = std::env::temp_dir().join(format!("rove-zeros-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("zeros.rv"), ZEROS).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rove")).args(["run", "zeros.rv"]).current_dir(&dir).output().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "true\ntrue\ntrue\ntrue true\nthe host can't have the character \\u{0} in it, but this one is \"localhost\\u{0}.example.com\".\n",
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

const HUNG_UP: &str = r#"use net
use time

let server = net.listen("localhost", 0)
let one = net.connect("localhost", net.port(server), 5)
let other = net.accept(server, 5)

# Another task hangs it up while this one waits to hear from it.
fn hang_up():
    time.sleep(0.05)
    net.close(other)
let hanging = spawn hang_up()
print(net.ready([server, other], 0.5))
await hanging
"#;

#[test]
fn a_connection_closed_while_waiting_stops_nothing() {
    assert_eq!(printed("hung-up", HUNG_UP), "[]\n");
}

/// Text from an old Windows file isn't UTF-8: an é in it is one byte, which
/// must not take the letters after it along.
const OLD_LETTERS: &str = r#"use net
use http
let server = net.listen("localhost", 0)
let one = net.connect("localhost", net.port(server), 5)
let other = net.accept(server, 5)
net.send(one, "Jos" + http.decode("%E9") + " Ortega, GR\u{DC}N")
let heard = net.receive(other, 5)
print(heard.upper().ends_with(" ORTEGA, GRÜN"), heard.lower().contains("ortega"), heard.lower().length == heard.length)
"#;

#[test]
fn letters_beside_a_byte_that_is_not_text_are_kept() {
    assert_eq!(printed("old-letters", OLD_LETTERS), "true true true\n");
}

fn printed(name: &str, program: &str) -> String {
    let dir = std::env::temp_dir().join(format!("rove-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.rv"), program).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rove")).args(["run", "main.rv"]).current_dir(&dir).output().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr)
}
