//! `rove check --fix` writes what was meant, and nothing else.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

/// A file in a folder of its own.
fn file(name: &str, text: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("rove-fix-{}-{name}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("app.rv");
    fs::write(&path, text).unwrap();
    path
}

fn rove(words: &[&str], path: &PathBuf) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rove")).args(words).arg(path).output().unwrap()
}

const START: &str = "var xs = [3, 1, 2]\nvar d = {\"a\": 1}\nvar x = 5\nlet s = \"ab\"\nprint(xs, d, x, s)\n";

#[test]
fn habits_from_other_languages() {
    let cases = [
        ("print(None, null, True)", "print(nothing, nothing, true)"),
        ("print(x is None, x is not None)", "print(x == nothing, x != nothing)"),
        ("print(x > 1 && x < 3 || !x)", "print(x > 1 and x < 3 or not x)"),
        (
            "if x > 1:\n    print(1)\nelif x > 0:\n    print(2)",
            "if x > 1:\n    print(1)\nelse if x > 0:\n    print(2)",
        ),
        ("print(1 if x > 2 else 0)", "print(if x > 2: 1 else: 0)"),
        ("print(x > 2 ? \"a:b\" : s)", "print(if x > 2: \"a:b\" else: s)"),
        ("const y = 5\nprint(y)", "let y = 5\nprint(y)"),
        ("y = 5\nprint(y)", "var y = 5\nprint(y)"),
        ("let a, b = 1, \"c, d\"\nprint(a, b)", "let a = 1\nlet b = \"c, d\"\nprint(a, b)"),
        ("rows = [1]\nfor row in rows:\n    print(row)", "var rows = [1]\nfor row in rows:\n    print(row)"),
        ("row = 1\nrows = [row]\nprint(rows)", "var row = 1\nvar rows = [row]\nprint(rows)"),
        ("x++", "x += 1"),
        ("print(number(s) or else 0)", "print(attempt(fn() = number(s)) or else 0)"),
        ("print(attempt(number(s)) or else 0)", "print(attempt(fn() = number(s)) or else 0)"),
        (
            "def f(a: int) -> str:\n    return \"{a}\"\nprint(f(1))",
            "fn f(a: number):\n    return \"{a}\"\nprint(f(1))",
        ),
        (
            "fn f(a: list[str]):\n    return a\nprint(f([s]))",
            "fn f(a: list of text):\n    return a\nprint(f([s]))",
        ),
        ("print(map(xs, lambda v: v * 2))", "print(map(xs, fn(v) = v * 2))"),
        ("print(map(xs, (v) => v * 2))", "print(map(xs, fn(v) = v * 2))"),
        ("print([v * 2 for v in xs if v > 1])", "print(map(filter(xs, fn(v) = v > 1), fn(v) = v * 2))"),
        ("print([v for v in xs if v > 1])", "print(filter(xs, fn(v) = v > 1))"),
        (
            "class Dog:\n    name: str\nprint(Dog(name=\"Rex\").name)",
            "type Dog:\n    name: text\nprint(Dog(name: \"Rex\").name)",
        ),
        ("raise ValueError(\"bad\")", "stop(\"bad\")"),
        ("throw new Error(\"bad\");", "stop(\"bad\")"),
        (
            "print(f\"{x:.2f} {x:,} {s:>8}\")",
            "print(\"{x <digits: 2>} {x <commas: yes>} {s <width: 8, align: right>}\")",
        ),
        ("print('it\\'s \"{s}\"')", "print(\"it's \\\"\\{s\\}\\\"\")"),
        ("print(f'hi {s}', `hi ${s}`)", "print(\"hi {s}\", \"hi {s}\")"),
        ("print(\"a\" + 1, \"-\" * 20)", "print(\"a\" + text(1), \"-\".repeat(20))"),
        ("print(len(xs), xs.length(), s.size())", "print(xs.length, xs.length, s.length)"),
        ("xs.append(4)\nxs.push(5)", "xs.add(4)\nxs.add(5)"),
        ("print(xs[1:3], s[:1], xs[1:])", "print(xs.slice(1, 3), s.slice(0, 1), xs.slice(1, xs.length))"),
        ("print(1 in xs, \"a\" not in d)", "print(xs.contains(1), not d.contains(\"a\"))"),
        (
            "print(xs.filter(v => v > 1).map(v => v * 2))",
            "print(map(filter(xs, fn(v) = v > 1), fn(v) = v * 2))",
        ),
        (
            "print(\", \".join([s]), [s].join(\"-\"))",
            "print(join([s]) <with: \", \">, join([s]) <with: \"-\">)",
        ),
        ("for i in range(len(xs)):\n    print(i)", "for i in 0...xs.length - 1:\n    print(i)"),
        ("for i in range(2, x):\n    print(i)", "for i in 2...x - 1:\n    print(i)"),
        (
            "for i, v in enumerate(xs):\n    print(i, v)",
            "for i in 0...xs.length - 1:\n    let v = xs[i]\n    print(i, v)",
        ),
        ("for k, v in d.items():\n    print(k, v)", "for k in d:\n    let v = d[k]\n    print(k, v)"),
        ("for v in xs:\n    pass", "for v in xs:\n    continue"),
        ("print(d.get(\"k\"), {name: s})", "print(d.get(\"k\", nothing), {\"name\": s})"),
        ("print(0xff, 1_000_000)", "print(255, 1000000)"),
        ("print(str(x), int(\"5\"), x.toString())", "print(text(x), number(\"5\"), text(x))"),
        (
            "print(s.toUpperCase(), s.strip(), s.startswith(\"a\"))",
            "print(s.upper(), s.trim(), s.starts_with(\"a\"))",
        ),
        (
            "match x:\n    case 5:\n        print(1)\n    case _:\n        print(2)",
            "match x:\n    5 =>\n        print(1)\n    _ =>\n        print(2)",
        ),
        ("if x > 1: print(1);", "if x > 1:\n    print(1)"),
        ("print(x, end=\"\")\nprint(x, file=sys.stderr)", "print(x) <end: nothing>\nprint(x) <to: errors>"),
        ("// a note\nconsole.log(x);", "# a note\nprint(x)"),
        (
            "fn f():\n    \"\"\"What\n    it does.\n    \"\"\"\n    return 1\nprint(f())",
            "fn f():\n    # What\n    # it does.\n\n    return 1\nprint(f())",
        ),
        ("let t = (1, 2)\nprint(t)", "let t = [1, 2]\nprint(t)"),
        ("test \"x\":\n    assert 1 + 1 == 2", "test \"x\":\n    expect 1 + 1 == 2"),
    ];
    let mut wrongs = String::new();
    for (i, (wrong, right)) in cases.iter().enumerate() {
        let path = file(&format!("habit{i}"), &format!("{START}{wrong}\n"));
        let out = rove(&["check", "--fix"], &path);
        let now = fs::read_to_string(&path).unwrap();
        if now != format!("{START}{right}\n") || !out.status.success() {
            wrongs += &format!(
                "{wrong}\nbecame\n{}{}\n",
                &now[START.len()..],
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }
    assert!(wrongs.is_empty(), "{wrongs}");
}

#[test]
fn libraries_go_to_the_top() {
    let path =
        file("top", "# About this file.\nlet x = 7\nimport json\nprint(x // 2, x ** 2, json.parse(\"1\"))\n");
    let out = rove(&["check", "--fix"], &path);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let now = fs::read_to_string(&path).unwrap();
    assert_eq!(now, "# About this file.\nuse math\nuse json\nlet x = 7\nprint(math.floor(x / 2), math.pow(x, 2), json.parse(\"1\"))\n");
}

/// What could mean two things stays as it is, and is told.
#[test]
fn what_is_not_clear_is_left_alone() {
    let cases = [
        // Python's makes a copy, and Rove's can change xs.
        "print(sorted(xs))",
        // A slip, more likely than a new name.
        "var total = 1\ntotl = 2\nprint(total)",
        "let MOST = 3\nMOST = 4\nprint(MOST)",
        // A let copy, which a var would share.
        "let copy = xs\ncopy.add(1)",
        "let copy = xs\ncopy = [1]\nprint(sort(copy))",
        // Python counts these from the end.
        "print(xs[-2:])",
        "print(!x == 5)",
        // Python's drops what's after the point.
        "print(int(x))",
        // `continue` would skip the print.
        "for v in xs:\n    if v > 1:\n        pass\n    print(v)",
        // In JavaScript these are positions.
        "for (const i in xs):\n    print(i)",
        "print(x * 3 // 2)",
        "class Dog:\n    name: text\n    fn bark(self):\n        return 1",
    ];
    for (i, code) in cases.iter().enumerate() {
        let text = format!("{START}{code}\n");
        let path = file(&format!("unclear{i}"), &text);
        let out = rove(&["check", "--fix"], &path);
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        assert!(!out.status.success(), "{code}");
    }
}

#[test]
fn a_whole_program_and_what_is_said() {
    let wrong = "class Item:\n    name: str\n    price: float\n\ndef total(items):\n    sum_all = 0\n    for item in items:\n        sum_all += item.price\n    return sum_all\n\ntest \"adds\":\n    items = []\n    items.append(Item(name='pen', price=10))\n    assert total(items) == 10\n";
    let path = file("whole", wrong);
    let plain = rove(&["check"], &path);
    let said = String::from_utf8_lossy(&plain.stderr).into_owned();
    assert!(said.ends_with("rove check --fix writes what was meant, where that's clear.\n"), "{said}");
    assert_eq!(fs::read_to_string(&path).unwrap(), wrong);

    let out = rove(&["check", "--fix"], &path);
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(said.starts_with("Fixed in app.rv:\n   1 | type Item:\n   2 |     name: text\n"), "{said}");
    assert!(said.contains("  13 |     items.add(Item(name: \"pen\", price: 10))\n"), "{said}");
    assert!(said.ends_with("\nNo mistakes found in app.rv.\n"), "{said}");
    assert!(rove(&["test"], &path).status.success());

    fs::write(&path, "print(None)\n").unwrap();
    let out = rove(&["check", "--fix", "--json"], &path);
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(said.contains(r#""fixed":[{"file":"app.rv","line":1,"code":"print(nothing)"}]"#), "{said}");
}

/// What a changed program does is what was meant, not only that it's let
/// through. `bank` and `names` are Python but for the `test` lines, and what
/// they expect is what Python gives.
#[test]
fn programs_from_memory_work() {
    for (name, text) in [
        ("shop", include_str!("habits/shop.txt")),
        ("bank", include_str!("habits/bank.txt")),
        ("cart", include_str!("habits/cart.txt")),
        ("names", include_str!("habits/names.txt")),
    ] {
        let path = file(name, text);
        let out = rove(&["check", "--fix"], &path);
        assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
        let out = rove(&["test"], &path);
        assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stdout));
    }
}

/// `use math` goes to the top and moves every line, while a mistake above it is
/// still to be looked at.
#[test]
fn a_line_that_moved_is_looked_at_again() {
    let path = file("moved", "fn both(a, b):\n    return a & b\n\nfn whole(a, b):\n    return a // b\n\nprint(both(true, false), whole(7, 2))\n");
    let out = rove(&["check", "--fix"], &path);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!said.contains("panicked"), "{said}");
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("use math\n") && text.contains("return math.floor(a / b)"), "{text}");
}
