//! Mistakes found by going over Rove again, each with the small program that
//! showed it. What runs is run in C and in JavaScript.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A folder of its own, gone when the test is over.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("rove-second-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    fn with(name: &str, program: &str) -> Folder {
        let folder = Folder::new(name);
        folder.write("main.rv", program);
        folder
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(name), text).unwrap();
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap()
    }

    fn rove(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_rove")).args(args).current_dir(&self.0).output().unwrap()
    }

    fn says(&self, args: &[&str]) -> String {
        said(&self.rove(args))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn said(out: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

/// Runs in C and in JavaScript, and says this both times.
fn runs(name: &str, program: &str, want: &str) {
    let folder = Folder::with(name, program);
    for how in [&["run", "main.rv"][..], &["run", "--js", "main.rv"]] {
        let said = folder.says(how);
        assert!(said.contains(want), "{name} with {how:?} said:\n{said}\nbut should say:\n{want}");
    }
}

/// The same for `rove test`, and whether the tests pass.
fn tests(name: &str, program: &str, pass: bool, want: &str) {
    let folder = Folder::with(name, program);
    for how in [&["test", "main.rv"][..], &["test", "--js", "main.rv"]] {
        let out = folder.rove(how);
        let said = said(&out);
        assert!(said.contains(want), "{name} with {how:?} said:\n{said}\nbut should say:\n{want}");
        assert_eq!(out.status.success(), pass, "{name} with {how:?} said:\n{said}");
    }
}

fn checks(name: &str, program: &str, want: &str) {
    let said = Folder::with(name, program).says(&["check", "main.rv"]);
    assert!(said.contains(want), "{name} said:\n{said}\nbut should say:\n{want}");
}

#[test]
fn nested_repeats_end_soon() {
    runs(
        "nested",
        r#"let almost = "a".repeat(40) + "!"
print(almost.matches("(a+)+"), almost.matches("(a|a)*"), almost.matches("([a-z]+)*"))
print("aab".matches("(a+)+b"), "abab".find_all("(ab)+"), "aaa".find_all("(a|aa)+"))
"#,
        "false false false\ntrue [\"abab\"] [\"aaa\"]\n",
    );
}

/// clang, the C compiler on a Mac, allows only 256 brackets inside each other
/// unless it's asked for more.
#[test]
fn a_long_sum_builds_with_clang() {
    if Command::new("clang").arg("--version").output().is_err() {
        return;
    }
    let sum = vec!["one"; 999].join(" + ");
    let folder = Folder::with("long-sum", &format!("var one = 1\nprint({sum})\n"));
    let rove = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rove"));
        command.args(args).current_dir(&folder.0).env("ROVE_CC", "clang").env("ROVE_CACHE", folder.0.join("cache"));
        said(&command.output().unwrap())
    };
    assert_eq!(rove(&["run", "main.rv"]), "999\n");
    // The kept pieces still work: later programs don't get slower to start.
    for made in std::fs::read_dir(folder.0.join("cache")).unwrap() {
        assert!(!made.unwrap().path().join("compile-whole").exists());
    }
    let built = rove(&["build", "main.rv", "-o", "sum"]);
    let ran = Command::new(folder.0.join("sum")).output().expect(&built);
    assert_eq!(said(&ran), "999\n");
}

#[test]
fn growing_and_shrinking_is_quick() {
    runs(
        "growing",
        "var xs = []
let same = xs
var d = {}
for i in 1...60000:
    xs += [i]
    d[i] = i
    if d.length > 100:
        d.remove(d.keys()[0])
print(xs.length, same.length, d.length)
",
        "60000 0 100\n",
    );
}

#[test]
fn the_lowest_whole_number() {
    runs("lowest", "print(-9223372036854775808, -9223372036854775807 - 1)\n", "-9223372036854775808 -9223372036854775808\n");
}

#[test]
fn a_choice_can_be_picked_with_an_if() {
    runs(
        "picked",
        "fn show(n) <look: tall | short = tall> = settings.look\nfor n in 1...2:\n    print(show(1) <look: if n > 1: tall else: short>)\n",
        "short\ntall\n",
    );
}

#[test]
fn a_zero_byte_isnt_cut_off_on_the_way_out() {
    runs("zero", "use files\nprint(attempt(fn() = files.write(\"a.txt\\u{0}.png\", \"x\")))\n", "can't have the character \\\\u{0} in it");
}

#[test]
fn a_test_that_expects_nothing_fails() {
    tests(
        "unreached",
        "fn found() = []\ntest \"all are big\":\n    for x in found():\n        expect x > 10\n",
        false,
        "this expect was never reached",
    );
}

#[test]
fn a_test_run_that_tests_nothing_fails() {
    tests("leaves", "use system\nsystem.exit(0)\ntest \"b\":\n    expect 1 == 2\n", false, "");
    let folder = Folder::with("no_such", "test \"adding\":\n    expect 1 + 1 == 2\n");
    for how in [&["test", "main.rv", "subtract"][..], &["test", "--js", "main.rv", "subtract"]] {
        let out = folder.rove(how);
        assert!(said(&out).contains("no test has \"subtract\" in its name") && !out.status.success(), "{}", said(&out));
    }
    assert!(folder.rove(&["test", "main.rv", "add"]).status.success());
}

/// The same last digit in C and in JavaScript, on every computer.
#[test]
fn mathematics_to_the_last_digit() {
    let program = "use math
var all = []
for i in 1...300:
    let x = i * 0.3719
    for v in [math.exp(x / 9), math.log(x), math.log(x) <base: 10>, math.log(x) <base: 2>, math.pow(x, 1.7), math.sin(x * 1000), math.cos(x), math.tan(x), math.atan2(x, 3)]:
        all.add(v * math.pow(2, 40))
print(all)
print(math.pow(2, 0.5) * 1e15, math.cos(7e14) * 1e15)
";
    let folder = Folder::with("digits", program);
    let (c, js) = (folder.says(&["run", "main.rv"]), folder.says(&["run", "--js", "main.rv"]));
    assert!(c.len() > 20_000, "{c}");
    assert_eq!(c, js);
}

#[test]
fn every_mistake_in_how_its_written_is_told_at_once() {
    let folder = Folder::with("syntax", "let a = (1 + \nprint(\"fine\")\nlet = 5\nfn f(:\n    return 1\nif true\n    print(2)\n");
    let said = folder.says(&["check", "main.rv"]);
    assert!(said.matches("Error:").count() >= 3, "{said}");
}

#[test]
fn a_loop_that_picks_with_if_is_checked() {
    runs(
        "best",
        "fn biggest(xs):\n    var best = 0\n    for x in xs:\n        best = if x > best: x else: best\n    return {\"best\": best}\nprint(biggest([3, 9, 2]))\n",
        "{\"best\": 9}\n",
    );
}

#[test]
fn a_new_value_in_a_var_can_change() {
    runs(
        "unlocked",
        "type Team:
    names: list
fn best(rows):
    var top = []
    for row in rows:
        if row.length > top.length:
            top = row
    top.add(\"winner\")
    return top
let rows = [[\"a\"], [\"b\", \"c\"]]
print(best(rows), rows)
let first = [\"Ann\"]
var team = Team(first)
team.names.add(\"Bo\")
print(team.names, first)
",
        "[\"b\", \"c\", \"winner\"] [[\"a\"], [\"b\", \"c\"]]\n[\"Ann\", \"Bo\"] [\"Ann\"]\n",
    );
}

#[test]
fn sorting_what_cant_change_isnt_silent() {
    runs(
        "sort_let",
        "fn tidy(xs):\n    sort(xs)\n    return xs\nvar mine = [3, 1]\nprint(tidy(mine))\nlet fixed = [3, 1]\nprint(tidy(fixed))\n",
        "[1, 3]\n",
    );
    runs("sort_let2", "fn tidy(xs):\n    sort(xs)\n    return xs\nlet fixed = [3, 1]\nprint(tidy(fixed))\n", "sort can't change it in place");
    checks("sort_tag", "let xs = [3, 1]\nsort(xs) <order: high_first>\n", "was made with let, so sort can't change it in place");
}

#[test]
fn lists_with_no_order_say_so() {
    runs(
        "orderless",
        "fn id(x) = x
fn less(a, b) = a < b
print(attempt(fn() = sort(id([true, false]))))
print(attempt(fn() = sort(id([1, \"a\"]))))
print(attempt(fn() = max(id([nothing, nothing]))))
print(attempt(fn() = less([1, \"a\"], [1, 2])))
",
        "err(\"I can't sort this list, because there's no order for a true/false value.\")
err(\"I can't sort this list, because it mixes kinds of values (like text and numbers).\")
err(\"max can't compare the items in this list, because there's no order for nothing.\")
err(\"I can't compare these lists using <, because one has text where the other has a number.\")
",
    );
    checks("bools", "print(sort([true, false]))\n", "because there's no order for a true/false value.");
}

#[test]
fn small_answers() {
    runs(
        "small",
        "use math
use json
print(math.floor(1e17) + 1, math.ceil(-1e18) - 1, math.floor(1e300))
print(json.parse(\"\\u{feff}[1]\"))
print(attempt(fn() = take([1, 2], 1.5)), take([1, 2, 3], 4 / 2))
",
        "100000000000000001 -1000000000000000001 1e+300\n[1]\nerr(\"take needs a whole number of items, but got 1.5.\") [1, 2]\n",
    );
}

#[test]
fn digits_for_all_text_are_for_the_numbers() {
    runs("owes", "using text <digits: 2>\nlet name = \"Ada\"\nprint(\"{name} owes {2.5}\")\n", "Ada owes 2.50\n");
    runs("owes_tag", "fn id(x) = x\nprint(\"{id(\"Ada\") <digits: 2>}\")\n", "");
}

#[test]
fn the_endless_function_is_named() {
    runs(
        "endless",
        "type Reader:\n    at: number = 0\nfn now(r: Reader) = r.at\nfn group(r: Reader, depth: number):\n    now(r)\n    if depth == 0:\n        return 0\n    return 1 + group(r, depth - 1)\nprint(group(Reader(), 10000000))\n",
        "Stopped: group kept calling itself and never stopped.",
    );
}

#[test]
fn a_failed_expect_shows_the_difference() {
    tests(
        "close",
        "fn back(a: number, b: number) = (a / b) * b\ntest \"there and back\":\n    expect back(51, 75) == 51\n",
        false,
        "back(51, 75) is 51.00000000000001",
    );
}

#[test]
fn a_function_kept_in_a_field() {
    runs(
        "field",
        "type Store:
    get: function
type Cart:
    add: function
fn find_user(id) = \"user {id}\"
fn add_item(item, count = 1) = \"{count} x {item}\"
let store = Store(find_user)
let cart = Cart(add_item)
print(store.get(7), cart.add(\"tea\", 3))
",
        "user 7 3 x tea\n",
    );
}

#[test]
fn what_was_skipped_says_why() {
    tests(
        "crash",
        "fn crash(n: number):\n    promises result >= 0\n    return number(\"abc{n}\")\n",
        true,
        "it stopped for every value I made up. crash(0) stopped:",
    );
}

#[test]
fn a_using_keeps_its_meaning() {
    let message = "the using on line 2 gives this the setting with: word, but \"word\" is something else here.";
    let start = "let word = \"-\"\nusing join <with: word>\n";
    for rest in [
        "fn line(words):\n    for word in words:\n        print(join([word, word]))\nline([\"a\"])\n",
        "fn line(word):\n    return join(word)\nprint(line([\"a\"]))\n",
        "fn line(words):\n    let word = \"x\"\n    print(word)\n    return join(words)\nprint(line([\"a\"]))\n",
    ] {
        checks("using", &format!("{start}{rest}"), message);
    }
    // The same one, or a setting of its own.
    for rest in [
        "fn line(words) = join(words)\nprint(line([\"a\", \"b\"]))\n",
        "for word in [\"a\"]:\n    print(join([word, word]) <with: \"+\">)\n",
        "for other in [\"a\"]:\n    print(join([other, other]))\n",
    ] {
        checks("using_fine", &format!("{start}{rest}"), "No mistakes found");
    }
    checks(
        "handed",
        "using sort <order: high_first>\nprint(map([[2, 3, 1]], sort))\n",
        "Note: sort doesn't have the settings of the using on line 1 when it's handed over like this.",
    );
}

#[test]
fn the_checker_sees_more() {
    for (program, want) in [
        ("let a = [1, 1, 1]\nprint(a[0] == a[1] == a[2])\n", "I can only compare two values at a time."),
        ("let guess = input(\"Guess: \")\nif guess == 7:\n    print(\"right\")\n", "Note: this is always false, because it compares text with a number."),
        ("dict Box:\n    length: number\nlet b: Box = {\"length\": 5}\nprint(b.length)\n", "length"),
        ("fn f() <n: number = 1>:\n    settings.n += 1\n    return settings.n\nprint(f())\n", "settings can't be changed inside the function."),
        ("var ws: list of number = [1]\nws.add(\"text\")\nprint(ws)\n", "this should be a number, but this is text."),
        ("print(sorted([1]))\n", "sort(items) gives the items in order"),
        ("print(sorted([1], reverse: true))\n", "I don't know anything called \"sorted\"."),
        ("let n = 7\nprint(int(n / 2))\n", "math.floor(x)"),
        ("var d = {\"a\": 1}\ndel d[\"a\"]\n", "ages.remove(\"Leo\")"),
        ("fn f():\n    global x\n", "take this line out"),
        ("from math import floor\n", "write use math at the top"),
        ("record Task:\n    title: text\n", "write type Player:"),
    ] {
        checks("sees", program, want);
    }
    // Two values written out say what they mean.
    checks("meant", "print(1 == \"1\")\n", "No mistakes found");
}

#[test]
fn building_leaves_your_files_alone() {
    let folder = Folder::with("build", "print(\"hi\")\n");
    folder.write("main.c", "int mine;\n");
    assert!(folder.rove(&["build", "main.rv"]).status.success());
    assert_eq!(folder.read("main.c"), "int mine;\n");
    assert!(folder.says(&["build", "main.rv", "-o", "main.rv"]).contains("in place of the code it's made from"));
    assert_eq!(folder.read("main.rv"), "print(\"hi\")\n");
    assert!(folder.says(&["build", "main.rv", "-o"]).contains("-o needs a name"));
    std::fs::create_dir(folder.0.join("lib")).unwrap();
    folder.write("lib.rv", "print(1)\n");
    assert!(folder.says(&["build", "lib.rv"]).contains("there's a folder called"));
    std::fs::create_dir(folder.0.join("site")).unwrap();
    folder.write("site/index.html", "mine");
    assert!(folder.says(&["build", "main.rv", "--web", "-o", "site"]).contains("has an index.html of its own"));
    assert_eq!(folder.read("site/index.html"), "mine");
    for _ in 0..2 {
        assert!(folder.rove(&["build", "main.rv", "--web", "-o", "web"]).status.success());
    }
    let left: Vec<_> = std::fs::read_dir(&folder.0)
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter(|name| name.starts_with(".rove-build"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn rove_check_says_which_file() {
    let folder = Folder::with("which", "print(1)\n");
    assert!(folder.says(&["check", "--jsn", "main.rv"]).contains("rove check has no option called --jsn"));
    assert!(folder.says(&["check", "--json", "gone.rv"]).contains("\"file\":\"gone.rv\""));
}

#[test]
fn fixing_keeps_what_python_meant() {
    for (wrong, right) in [
        ("x = 5\nx = 6\nprint(x)\n", "var x = 5\nx = 6\nprint(x)\n"),
        (
            "def outer():\n    x = 1\n    def inner():\n        x = 2\n        return x\n    print(inner())\n    return x\nprint(outer())\n",
            "fn outer():\n    var x = 1\n    fn inner():\n        var x = 2\n        return x\n    print(inner())\n    return x\nprint(outer())\n",
        ),
        (
            "let x = 7\nprint(\"big\" if x > 5 else \"mid\" if x > 2 else \"small\")\n",
            "let x = 7\nprint(if x > 5: \"big\" else: if x > 2: \"mid\" else: \"small\")\n",
        ),
        // What isn't clear stays as it is.
        ("let scores = [3, 1]\nlet best = max(scores, key=len)\nprint(best)\n", "let scores = [3, 1]\nlet best = max(scores, key=len)\nprint(best)\n"),
        (
            "fn f(c):\n    if c:\n        x = 2\n    else:\n        x = 3\n    return x\nprint(f(true))\n",
            "fn f(c):\n    if c:\n        x = 2\n    else:\n        x = 3\n    return x\nprint(f(true))\n",
        ),
    ] {
        let folder = Folder::with("fixing", wrong);
        folder.says(&["check", "--fix", "main.rv"]);
        assert_eq!(folder.read("main.rv"), right);
    }
    let folder = Folder::with("fixing_r", "let name = \"Ann\"\nprint(f\"{name!r}\")\n");
    folder.says(&["check", "--fix", "main.rv"]);
    assert!(folder.read("main.rv").contains("{name!r}"), "{}", folder.read("main.rv"));
}

/// File names on Linux can be any bytes.
#[cfg(target_os = "linux")]
#[test]
fn a_file_name_that_isnt_text() {
    use std::os::unix::ffi::OsStrExt;
    let folder = Folder::with(
        "bytes",
        "use files\nfor n in files.list(\"in\"):\n    print(n.is_text(), files.read(\"in/{n}\"))\n    files.delete(\"in/{n}\")\nprint(files.list(\"in\"))\n",
    );
    std::fs::create_dir(folder.0.join("in")).unwrap();
    for how in [&["run", "main.rv"][..], &["run", "--js", "main.rv"]] {
        std::fs::write(folder.0.join("in").join(Path::new(std::ffi::OsStr::from_bytes(b"a\xff.txt"))), "here").unwrap();
        assert_eq!(folder.says(how), "false here\n[]\n");
    }
}

/// What a browser would never send hurts the one who sent it.
#[test]
fn a_message_that_isnt_text_closes_its_own_socket() {
    let folder = Folder::with(
        "not_text",
        r#"use net
use process
let server = net.listen("localhost", 0)
fn visitor():
    let browser = net.connect("localhost", net.port(server), 5)
    let here = net.accept(server, 5)
    net.websocket(here, "dGhlIHNhbXBsZSBub25jZQ==")
    return [browser, here]
let bad = visitor()
let good = visitor()
# 0xff isn't text in UTF-8.
net.send(bad[0], process.output(["printf", "\\201\\201\\0\\0\\0\\0\\377"]))
net.send(good[0], process.output(["printf", "\\201\\202\\0\\0\\0\\0hi"]))
print(net.receive_message(bad[1], 2) == "", net.receive_message(good[1], 2))
"#,
    );
    assert_eq!(folder.says(&["run", "main.rv"]), "true hi\n");
}

/// A page needn't wait for a whole line of slow changes.
#[cfg(unix)]
#[test]
fn pages_dont_wait_for_every_change() {
    use std::io::{BufRead, Read, Write};
    let folder = Folder::with(
        "queue",
        "use harbor
use time
fn add(request):
    let start = time.now()
    while time.now() - start < 0.3:
        let _x = 1
    return \"added\"
harbor.serve({\"/\": fn(request) = \"hello\", \"POST /\": add}) <port: 0, log: quiet>
",
    );
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packages");
    let mut server = Command::new(env!("CARGO_BIN_EXE_rove"))
        .args(["run", "main.rv"])
        .env("ROVE_PATH", packages)
        .current_dir(&folder.0)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    std::io::BufReader::new(server.stdout.as_mut().unwrap()).read_line(&mut line).unwrap();
    let port: u16 = line.split("localhost:").nth(1).and_then(|l| l.split_whitespace().next()).unwrap().parse().unwrap();
    let ask = move |method: &str| {
        let mut to = std::net::TcpStream::connect(("localhost", port)).unwrap();
        write!(to, "{method} / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").unwrap();
        let mut got = String::new();
        to.read_to_string(&mut got).unwrap();
        got
    };
    let posts: Vec<_> = (0..8).map(|_| std::thread::spawn(move || ask("POST"))).collect();
    std::thread::sleep(std::time::Duration::from_millis(150));
    let start = std::time::Instant::now();
    let page = ask("GET");
    let took = start.elapsed().as_secs_f64();
    let all: Vec<String> = posts.into_iter().map(|p| p.join().unwrap()).collect();
    let _ = Command::new("kill").arg(server.id().to_string()).status();
    let _ = server.wait();
    assert!(page.contains("hello") && all.iter().all(|a| a.contains("added")), "{page}\n{all:?}");
    assert!(took < 1.5, "the page took {took} seconds, and all the changes 2.4");
}

/// A program that's ended takes what it runs along.
#[cfg(target_os = "linux")]
#[test]
fn a_killed_run_leaves_nothing() {
    let wait = |until: &dyn Fn() -> bool| (0..400).any(|_| until() || { std::thread::sleep(std::time::Duration::from_millis(50)); false });
    let running = |mark: &str| {
        std::fs::read_dir("/proc").unwrap().flatten().any(|p| {
            std::fs::read(p.path().join("environ")).is_ok_and(|e| String::from_utf8_lossy(&e).contains(mark))
        })
    };
    for how in [&["run", "main.rv"][..], &["run", "--js", "main.rv"]] {
        let folder = Folder::with("killed", "use files\nfiles.write(\"going\", \"\")\nvar i = 0\nwhile true:\n    i = (i + 1) % 7\n");
        let mark = format!("ROVE_TEST_MARK=k{}-{}", std::process::id(), how.len());
        let (name, value) = mark.split_once('=').unwrap();
        let mut rove =
            Command::new(env!("CARGO_BIN_EXE_rove")).args(how).env(name, value).current_dir(&folder.0).spawn().unwrap();
        assert!(wait(&|| folder.0.join("going").exists()), "it never started");
        rove.kill().unwrap();
        rove.wait().unwrap();
        assert!(wait(&|| !running(&mark)), "{how:?} left its program running");
    }
}

#[test]
fn angles_of_what_has_none() {
    runs(
        "infinite",
        "use math
let inf = 1e300 * 1e300
print(math.sin(inf), math.cos(-inf), math.tan(inf), math.sin(inf - inf))
print(math.log(inf) <base: 10>, math.log(inf) <base: 2>, math.hypot(inf - inf, inf), math.pow(inf - inf, 2), math.exp(inf - inf))
print(math.cos(1e300), math.sin(-1e300))
",
        "nan nan nan nan\ninfinity infinity infinity nan nan\n-0.575386112 0.8178819121\n",
    );
}
