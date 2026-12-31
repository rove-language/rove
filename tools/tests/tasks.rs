//! Tasks: while one waits, the others go on. What they give back is in
//! examples/tasks.rv; this is about when things happen, and about what a
//! cancelled task leaves behind. The times are far apart, so that a busy
//! computer doesn't fail them.

use std::process::Command;

fn run(name: &str, program: &str) -> String {
    let dir = std::env::temp_dir().join(format!("rove-tasks-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.rv"), program).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rove")).args(["run", "main.rv"]).current_dir(&dir).output().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

#[test]
fn waits_overlap() {
    let said = run(
        "waits",
        r#"use time

let start = time.now()
let _ = await map(1...20, fn(n) = spawn time.sleep(0.2))
print(time.now() - start < 2)
"#,
    );
    assert_eq!(said, "true\n");
}

/// A server and those who ask it, all tasks of one program.
#[test]
fn web_pages_load_at_the_same_time() {
    let said = run(
        "pages",
        r#"use http
use net
use time

let server = net.listen("127.0.0.1", 0)
let port = net.port(server)

fn answer(connection):
    let page = net.receive(connection, 5).split(" ")[1]
    time.sleep(0.4)
    net.send(connection, "HTTP/1.1 200 OK\r\nContent-Length: {page.length}\r\nConnection: close\r\n\r\n{page}")
    net.close(connection)

fn serve(times):
    for i in 1...times:
        let connection = net.accept(server, 5)
        spawn answer(connection)

let start = time.now()
let serving = spawn serve(9)
let asked = map(1...8, fn(n) = spawn http.get("http://127.0.0.1:{port}/{n}"))
print(map(await asked, fn(page) = page?.body))
print(time.now() - start < 2)
let quick = await first([spawn http.get("http://127.0.0.1:{port}/first"), spawn time.sleep(20)])
print(quick?.body)
await serving
print(time.now() - start < 4)
"#,
    );
    assert_eq!(
        said,
        "[\"/1\", \"/2\", \"/3\", \"/4\", \"/5\", \"/6\", \"/7\", \"/8\"]\ntrue\n/first\ntrue\n"
    );
}

#[cfg(unix)]
#[test]
fn a_cancelled_task_ends_the_program_it_runs() {
    let said = run(
        "programs",
        r#"use system
use time

fn there():
    let found = system.run(["ps", "-e", "-o", "args"], {})
    return found.output.contains("sleep 40.0625")

fn waits():
    let _ = system.run(["sleep", "40.0625"], {})
    print("never here")

let going = spawn waits()
time.sleep(0.3)
print(there())
let _ = await first([going, spawn time.sleep(0.1)])
time.sleep(0.3)
print(there())
print(attempt(fn() = await going))
"#,
    );
    assert_eq!(said, "true\nfalse\nerr(\"this task was cancelled, so it has nothing to give back.\")\n");
}

#[test]
fn tasks_that_wait_for_each_other_are_told() {
    let said = run(
        "circle",
        r#"use time

var tasks = []
fn wait_for(n):
    time.sleep(0.05)
    return await tasks[n]
tasks.add(spawn wait_for(1))
tasks.add(spawn wait_for(0))
print(attempt(fn() = await tasks[0]))
"#,
    );
    assert_eq!(said, "err(\"this would wait forever: every task is waiting for another.\")\n");
}
