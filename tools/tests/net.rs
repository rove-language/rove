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
