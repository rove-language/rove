//! Programs that once gave a wrong answer, or a different one in C and in
//! JavaScript. Each runs both ways, and has to say the same right thing.

use std::path::PathBuf;
use std::process::{Command, Output};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rove-both-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn rove(dir: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rove")).args(args).current_dir(dir).output().unwrap()
}

fn says(name: &str, program: &str, want: &str) {
    let dir = folder(name);
    std::fs::write(dir.join("main.rv"), program).unwrap();
    let c = rove(&dir, &["run", "main.rv"]);
    let js = rove(&dir, &["run", "--js", "main.rv"]);
    std::fs::remove_dir_all(&dir).unwrap();
    for (how, out) in [("C", c), ("JavaScript", js)] {
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(said.contains(want), "{name} in {how} said:\n{said}\nbut should say:\n{want}");
    }
}

#[test]
fn patterns() {
    says(
        "patterns",
        r##"print("ERROR disk full\nstep 2 ok".find_all("ERROR.*"))
print("line one\nline two".matches(".*"))
print("loss 0.5".find_all("lo|loss"), "Qwen2.5-7B".find_all("Qwen2|Qwen2[.]5"))
print("naïve café".find_all("[^\\x00-\\x7f]"), "plain".find_all("[\\x80-\\xff]"))
print("ABC".find_all("[\\x41-\\x5a]+"), "a\u{a0}b".find_all("\\S+"))
print("foo1 bar_2".find_all("[^\\W]+"))
"##,
        "[\"ERROR disk full\"]\nfalse\n[\"lo\"] [\"Qwen2\"]\n[\"ï\", \"é\"] []\n[\"ABC\"] [\"a\", \"b\"]\n[\"foo1\", \"bar_2\"]\n",
    );
}

/// JavaScript's own patterns can take for ever on this one.
#[test]
fn a_pattern_that_nests_repeats_ends() {
    let dir = folder("slow_pattern");
    std::fs::write(dir.join("main.rv"), "print((\"a\".repeat(40) + \"b\").matches(\"(a+)+c\"))\n").unwrap();
    let out = rove(&dir, &["run", "main.rv"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "false\n");
}

#[test]
fn whole_numbers_and_decimals_past_2_to_the_53() {
    says(
        "big",
        r#"let a = 9007199254740993
let b = 9007199254740992.0
let c = 9007199254740992
print(a == b, b == c, a == c, a > b)
print(sort([a, b, c])[2])
var d = {}
d[a] = "odd"
d[b] = "even"
print(d.length, d.get(c, "missing"))
let id = 1234567890123456789
print(round(id), round(id) <digits: 2>, round(a) <digits: 2>)
print(round(2.5), round(-2.5), round(2.675) <digits: 2>)
"#,
        "false true false true\n9007199254740993\n2 even\n1234567890123456789 1234567890123456789 9007199254740993\n",
    );
}

#[test]
fn a_whole_number_too_big_to_keep_is_told() {
    says(
        "too_big",
        "use json\nmatch attempt(fn() = json.parse(\"[9223372036854775809]\")):\n    ok(x) => print(\"kept\", x)\n    err(why) => print(\"told\")\nmatch attempt(fn() = number(\"9223372036854775809\")):\n    ok(x) => print(\"kept\", x)\n    err(why) => print(\"told\")\n",
        "told\ntold\n",
    );
}

#[test]
fn random_numbers_stay_below_the_top() {
    says(
        "random",
        "use random\nrandom.seed(5)\nvar hits = 0\nfor i in 1...10000:\n    if random.number(1000000000000000, 1000000000000001) == 1000000000000001:\n        hits += 1\nprint(hits)\n",
        "0\n",
    );
}

/// Going through a text by position takes as long as its length, with and
/// without letters that aren't ASCII. It was the length times itself.
#[test]
fn text_by_position_is_quick() {
    says(
        "positions",
        r#"use time
let start = time.now()
for t in ["some word ".repeat(100000) + "é", "é" + "some word ".repeat(100000)]:
    var n = 0
    for i in 0...t.length - 1:
        if t[i] == " " and t.slice(i - 4, i) == "word":
            n += 1
    print(n)
print(time.now() - start < 30)
"#,
        "100000\n100000\ntrue\n",
    );
}

#[test]
fn steps() {
    says(
        "steps",
        r#"<double>:
    it * 2

<fact>:
    let rest = if it <= 1: 1 else: (it - 1) |> <fact>
    it * rest

fn twice(v):
    return v |> <double>

print(twice(3), 5 |> <fact>)
let strict = true
match 404:
    404 if not strict => print("not strict")
    404 if strict => print("not found, and strict")
    _ => print("other")
"#,
        "6 120\nnot found, and strict\n",
    );
}

#[test]
fn settings_are_worked_out_after_values() {
    says(
        "order",
        r#"fn label(item) <tag: number = 0> = "{item} tagged {settings.tag}"

fn pop(queue):
    let first = queue[0]
    queue.remove(first)
    return first

var queue = [10, 20]
print(label(pop(queue)) <tag: pop(queue)>)
"#,
        "10 tagged 20\n",
    );
}

#[test]
fn promises_hold_when_nothing_is_handed_back() {
    says(
        "nothing_promised",
        "fn first_at(name: text):\n    promises result == 50\n    let _at = name.find(\"@\")?\n    return 50\n\nprint(first_at(\"a@b\"))\nprint(first_at(\"no at sign\"))\n",
        "50\nStopped: first_at promises result == 50",
    );
}

#[test]
fn promises_are_checked_after_own_tasks_end() {
    says(
        "late",
        r#"use time

fn later(xs: list):
    time.sleep(0.01)
    xs.add(2)

fn one(n: number):
    promises result.length == 1
    var xs = [n]
    let _ = spawn later(xs)
    return xs

print(one(1))
"#,
        "Stopped: one promises result.length == 1",
    );
}

/// A list of results nobody looks at can hide a failure, like one alone can.
#[test]
fn failures_in_a_list_are_heard() {
    let save = "fn save(n: number):\n    if n == 2:\n        return err(\"disk full\")\n    return ok(n)\n\n";
    for (name, line) in [
        ("await_map", "await map([1, 2, 3], fn(n) = spawn save(n))"),
        ("map", "map([1, 2, 3], save)"),
        ("piped_map", "[1, 2, 3] |> map(save)"),
    ] {
        says(name, &format!("{save}{line}\nprint(\"all saved\")\n"), "disk full");
    }
}

#[test]
fn a_folder_linked_into_itself_is_listed_once() {
    says(
        "round",
        r#"use files
use process
let d = files.temp_folder()
files.write("{d}/a.txt", "x")
files.make_folder("{d}/sub")
files.write("{d}/sub/b.txt", "x")
for name in ["one", "two", "sub/three"]:
    let _ = process.run(["ln", "-s", d, "{d}/{name}"])
print(files.list(d) <deep: yes>.length, "files")
let _ = attempt(fn() = files.delete_folder(d))
"#,
        " files\n",
    );
}

#[test]
fn a_program_that_prints_too_much_is_stopped() {
    says(
        "flood",
        r#"use process
let r = process.run(["sh", "-c", "yes"], "", 60, {"most_output": 1})
print(r.ok, r.output_cut, r.timed_out, r.code, r.output.length < 20000000)
print(process.summary(r))
print(process.run(["echo", "hi"], "", 60, {"most_output": 1}).output_cut)
"#,
        "false true false nothing true\nit was stopped for printing too much.\nfalse\n",
    );
}

/// Output that can't be written is a failure: a script that reads the exit
/// code must see it.
#[cfg(target_os = "linux")]
#[test]
fn output_that_is_lost_is_a_failure() {
    let dir = folder("full");
    std::fs::write(dir.join("main.rv"), "print(\"kept?\")\n").unwrap();
    for how in [vec!["run", "main.rv"], vec!["run", "--js", "main.rv"]] {
        let full = std::fs::OpenOptions::new().write(true).open("/dev/full").unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_rove")).args(&how).current_dir(&dir).stdout(full).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{how:?}: {}", String::from_utf8_lossy(&out.stderr));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With no output open, the first file a program opens would get its prints.
#[cfg(target_os = "linux")]
#[test]
fn prints_never_go_into_a_file() {
    let dir = folder("closed");
    std::fs::write(
        dir.join("main.rv"),
        "use files\nfiles.write(\"open.txt\", \"{map(0...2, fn(n) = files.exists(\"/proc/self/fd/{n}\"))}\")\n",
    )
    .unwrap();
    let built = rove(&dir, &["build", "main.rv"]);
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let _ = Command::new("sh").args(["-c", "./main <&- >&- 2>&-"]).current_dir(&dir).status().unwrap();
    let open = std::fs::read_to_string(dir.join("open.txt")).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(open, "[true, true, true]");
}

/// Tasks that lost a race end, with their threads, while the program goes on.
#[cfg(target_os = "linux")]
#[test]
fn cancelled_tasks_dont_pile_up() {
    let dir = folder("pile");
    std::fs::write(
        dir.join("main.rv"),
        "use files\nuse time\nfn slow() = time.sleep(30)\nfn quick() = 1\nvar most = 0\nfor i in 1...400:\n    let _ = await first([spawn quick(), spawn slow()])\n    if i % 100 == 0:\n        for line in files.lines(\"/proc/self/status\"):\n            if line.starts_with(\"Threads:\"):\n                most = max([most, number(line.slice(8, line.length).trim())])\nprint(most < 100)\n",
    )
    .unwrap();
    let out = rove(&dir, &["run", "main.rv"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "true\n", "{}", String::from_utf8_lossy(&out.stderr));
}

/// /dev/shm is another disk than /tmp nearly everywhere.
#[cfg(target_os = "linux")]
#[test]
fn files_move_to_another_disk() {
    if !std::path::Path::new("/dev/shm").is_dir() {
        return;
    }
    let to = format!("/dev/shm/rove-both-moved-{}", std::process::id());
    says(
        "disks",
        &format!("use files\nfiles.write(\"a.txt\", \"kept\")\nfiles.move(\"a.txt\", \"{to}\")\nprint(files.read(\"{to}\"), files.exists(\"a.txt\"))\nfiles.delete(\"{to}\")\n"),
        "kept false\n",
    );
}

/// A picture starts with a byte that is no letter. It lost it on the way,
/// or the server waited for it for ever.
#[test]
fn a_picture_goes_through_http_whole() {
    let dir = folder("picture");
    std::fs::write(
        dir.join("main.rv"),
        r#"use http
use net
use process
let png = process.output(["printf", "\\211PNG\\r\\n\\032\\n\\001"])
let server = net.listen("localhost", 0)
fn serve():
    let c = net.accept(server, 5)
    let _ = net.receive(c, 5)
    net.send(c, "HTTP/1.0 200 OK\r\nContent-Length: 9\r\n\r\n" + png)
    net.close(c)
fn fetch():
    print(http.get("http://localhost:{net.port(server)}/a.png")?.body == png)
await [spawn serve(), spawn fetch()]
let raw = "POST / HTTP/1.1\r\nContent-Length: 9\r\n\r\n" + png
match http.parse_request(raw, http.byte_size(raw)):
    ok(r) => print(r.body == png)
    _ => print("not read")
"#,
    )
    .unwrap();
    let out = rove(&dir, &["run", "main.rv"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "true\ntrue\n", "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn commands_and_tables_are_shown() {
    says(
        "shown",
        "use cli\nuse process\nprint(process.shown([\"rm\", \"-r\", \"my folder\", \"a;b\", \"it's\", \"\"]))\nprint(process.shown(\"ls -l\"))\ncli.table([[\"Name\", \"Paid\"], [\"Mia\", 5], [\"Leo\", nothing], [\"Ana\", true]])\n",
        "rm -r 'my folder' 'a;b' 'it'\\''s' ''\nls -l\n",
    );
}

/// An empty message isn't the other side hanging up.
#[test]
fn an_empty_websocket_message_keeps_the_connection() {
    let dir = folder("empty_message");
    std::fs::write(
        dir.join("main.rv"),
        r#"use net
use process
let server = net.listen("localhost", 0)
let browser = net.connect("localhost", net.port(server), 5)
let here = net.accept(server, 5)
net.websocket(here, "dGhlIHNhbXBsZSBub25jZQ==")
# An empty message and then "hi", masked with four zero bytes.
net.send(browser, process.output(["printf", "\\201\\200\\0\\0\\0\\0"]))
print(net.receive_message(here, 2))
net.send(browser, process.output(["printf", "\\201\\202\\0\\0\\0\\0hi"]))
print(net.receive_message(here, 2))
net.close(browser)
print(net.receive_message(here, 2) == "")
"#,
    )
    .unwrap();
    let out = rove(&dir, &["run", "main.rv"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "nothing\nhi\ntrue\n", "{}", String::from_utf8_lossy(&out.stderr));
}

/// `kill` on `rove run` ends the program, and the program it waits for.
#[cfg(target_os = "linux")]
#[test]
fn nothing_goes_on_alone() {
    let dir = folder("alone");
    std::fs::write(
        dir.join("main.rv"),
        "use process\nlet _ = process.run([\"sh\", \"-c\", \"echo $$ > pid; exec sleep 600\"], \"\", 0)\n",
    )
    .unwrap();
    let mut running = Command::new(env!("CARGO_BIN_EXE_rove")).args(["run", "main.rv"]).current_dir(&dir).spawn().unwrap();
    let wait = |until: &dyn Fn() -> bool| {
        for _ in 0..600 {
            if until() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        false
    };
    let pid = || std::fs::read_to_string(dir.join("pid")).unwrap_or_default().trim().to_string();
    assert!(wait(&|| !pid().is_empty()), "it never started");
    assert!(Command::new("kill").arg(running.id().to_string()).status().unwrap().success());
    assert!(!running.wait().unwrap().success());
    let gone = || !std::path::Path::new("/proc").join(pid()).exists();
    let ended = wait(&gone);
    if !ended {
        let _ = Command::new("kill").arg(pid()).status();
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(ended, "the program it waited for went on alone");
}

#[test]
fn a_character_far_too_big_is_told_as_it_was_given() {
    says(
        "character",
        "print(character(65.0))\nprint(attempt(fn() = character(1e+308)))\n",
        "A\nerr(\"character needs a character's number, 0 to 1114111, but got 1e+308.\")\n",
    );
}
