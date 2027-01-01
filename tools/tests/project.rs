//! Notes that need the whole project: its SQL, the words two programs
//! share, and what a key holds.

use std::path::PathBuf;
use std::process::Command;

struct Project(PathBuf);

impl Project {
    fn new(name: &str, files: &[(&str, &str)]) -> Project {
        let dir = std::env::temp_dir().join(format!("rove-project-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        Project(dir)
    }

    fn check(&self, file: &str) -> String {
        self.run(&["check", file]).1
    }

    /// Whether it went well, and what was said. With ROVE_SELFHOST_CHECK set
    /// to the check of the compiler written in Rove, built, that one must say
    /// the same.
    fn run(&self, args: &[&str]) -> (bool, String) {
        let run = |mut command: Command, args: &[&str]| {
            let out = command.args(args).current_dir(&self.0).output().unwrap();
            (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr))
        };
        let said = run(Command::new(env!("CARGO_BIN_EXE_rove")), args);
        if let Some(other) = std::env::var_os("ROVE_SELFHOST_CHECK").filter(|_| !args.contains(&"--json")) {
            assert_eq!(run(Command::new(other), &args[1..]), said, "the two compilers differ");
        }
        said
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Enough of cellar for its calls to be known.
const CELLAR: &str = "\
fn open(path) = path
fn grow(db, folder) = [db, folder]
fn query(db, sql, values = []) = [db, sql, values]
fn first(db, sql, values = []) = {\"asked\": [db, sql, values]}
fn insert(db, table, row) = [db, table, row]
fn update(db, table, changes, where, values = []) = [db, table, changes, where, values]
fn delete(db, table, where, values = []) = [db, table, where, values]
";

const TABLES: &str = "CREATE TABLE notes (id INTEGER PRIMARY KEY, title TEXT NOT NULL);\nINSERT INTO notes (title) VALUES ('a');\n";
const MORE: &str = "ALTER TABLE notes ADD COLUMN stars INTEGER;";

#[test]
fn sql_is_asked_of_the_projects_own_tables() {
    let program = |line: &str| {
        format!(
            "use cellar\nlet db = cellar.open(\"x\")\ncellar.grow(db, \"steps\")\nfn all(sql, values = []) = cellar.query(db, sql, values)\n{line}\n"
        )
    };
    let check = |line: &str| {
        Project::new(
            "sql",
            &[
                ("app.rv", &program(line)),
                ("rove_packages/cellar/cellar.rv", CELLAR),
                ("steps/01-start.sql", TABLES),
                ("steps/02-stars.sql", MORE),
            ],
        )
        .check("app.rv")
    };
    let fine = "No mistakes found in app.rv.\n";
    if check("print(cellar.query(db, \"SELECT nope FROM notes\"))") == fine {
        return; // no SQLite on this computer
    }
    for line in [
        "print(cellar.query(db, \"SELECT id, title FROM notes WHERE stars > ?\", [2]))",
        "print(all(\"SELECT count(*) AS n FROM notes\"))",
        "print(cellar.insert(db, \"notes\", {\"title\": \"b\"}))",
        // A table made somewhere else.
        "print(all(\"SELECT * FROM people\"))",
    ] {
        assert_eq!(check(line), fine, "{line}");
    }
    let said = check("print(cellar.query(db, \"SELECT id, titel FROM notes\"))");
    assert!(said.contains("Note: the database has no column called \"titel\" here."), "{said}");
    assert!(said.contains("^^^^^ did you mean \"title\"?"), "{said}");
    let said = check("print(all(\"SELECT * FROM notes ORDER BY satrs\"))");
    assert!(said.contains("no column called \"satrs\""), "{said}");
    let said = check("print(cellar.update(db, \"notes\", {\"title\": \"c\", \"strs\": 1}, \"id = ?\", [1]))");
    assert!(said.contains("no column called \"strs\""), "{said}");
    let said = check("print(cellar.insert(db, \"note\", {\"title\": \"c\"}))");
    assert!(said.contains("no table called \"note\"."), "{said}");
    let said = check("print(cellar.delete(db, \"id = 1\", \"notes\"))");
    assert!(said.contains("no table called \"id = 1\"."), "{said}");
    let said = check("print(all(\"SELECT id FORM notes\"))");
    assert!(said.contains("SQLite can't read this SQL"), "{said}");
    let said = check("print(all(\"SELECT lowr(title) AS title FROM notes\"))");
    assert!(said.contains("SQLite has no function called \"lowr\"."), "{said}");
    // SQL put together from a text with a name.
    assert_eq!(check("let LIST = \"SELECT id, title FROM notes\"\nprint(all(\"{LIST} ORDER BY stars\"))"), fine);
    let said = check("let LIST = \"SELECT id, titel FROM notes\"\nprint(all(\"{LIST} ORDER BY stars\"))");
    assert!(said.contains("no column called \"titel\""), "{said}");
}

#[test]
fn rows_have_what_their_query_asks_for() {
    let start = "use cellar\nlet db = cellar.open(\"x\")\ncellar.grow(db, \"steps\")\n\
                 dict Note:\n    id: number\n    title: text\n    stars: number or nothing\n\
                 fn all(sql, values = []) = cellar.query(db, sql, values)\n\
                 fn shown(n: Note) = n.title\nfn loud(n):\n    return n.title.upper()\n\
                 fn each(notes):\n    for n in notes:\n        print(loud(n))\n";
    let check = |lines: &str| {
        Project::new(
            "rows",
            &[
                ("app.rv", &format!("{start}{lines}\n")),
                ("rove_packages/cellar/cellar.rv", CELLAR),
                ("steps/01-start.sql", TABLES),
                ("steps/02-stars.sql", MORE),
            ],
        )
        .check("app.rv")
    };
    let fine = "No mistakes found in app.rv.\n";
    if check("print(cellar.query(db, \"SELECT nope FROM notes\"))") == fine {
        return; // no SQLite on this computer
    }
    for lines in [
        "for n in all(\"SELECT * FROM notes\"):\n    print(shown(n), n.stars)",
        "let some: list of Note = all(\"SELECT id, title, stars FROM notes\")\nprint(map(some, shown))",
        "each(all(\"SELECT title FROM notes\"))",
        // Another key can be there from another line.
        "var n = cellar.first(db, \"SELECT id FROM notes\")\nn.words = 3\nprint(n.words)",
        "let n = cellar.first(db, \"SELECT id FROM notes\") + {\"title\": \"a\"}\nprint(loud(n))",
        // What it asks for isn't known here.
        "fn find(columns) = all(\"SELECT {columns} FROM notes\")\nprint(map(find(\"id, title\"), fn(n) = n.title))",
        "match Note.from(cellar.first(db, \"SELECT id, title FROM notes\")):\n    ok(n) => print(n.stars)\n    err(why) => print(why)",
        "type Row:\n    id: number\n    size: number = 3\n    note: text or nothing\nprint(Row.list_from(all(\"SELECT id FROM notes\")))",
        // Only read when it's there.
        "fn maybe(n):\n    if n.contains(\"title\"):\n        print(n.title)\nmaybe(cellar.first(db, \"SELECT id FROM notes\"))",
    ] {
        assert_eq!(check(lines), fine, "{lines}");
    }
    for (lines, says) in [
        ("for n in all(\"SELECT id FROM notes\"):\n    print(n.title)", "the query this row comes from has no \"title\"."),
        ("for n in all(\"SELECT id FROM notes\"):\n    print(n.title)", "Fix: add it to the SELECT, which gives: id"),
        ("let n = cellar.first(db, \"SELECT id, title FROM notes\")\nprint(n[\"stars\"])", "has no \"stars\"."),
        ("fn some() = all(\"SELECT id FROM notes\")\nprint(map(some(), fn(n) = n.title))", "has no \"title\"."),
        ("fn some(which) = all(\"SELECT id FROM notes WHERE {which}\")\nprint(map(some(\"1\"), fn(n) = n.title))", "has no \"title\"."),
        ("print(map(all(\"SELECT id, title FROM notes\"), shown))", "a Note needs \"stars\", but the query this row came from doesn't give it."),
        ("let some: list of Note = all(\"SELECT id, stars FROM notes\")\nprint(some)", "a Note needs \"title\", but the query these rows came from"),
        ("print(map(all(\"SELECT id, stars AS title, stars FROM notes\"), shown))", "a Note needs text for title, but in this row it's a number."),
        ("print(Note.from(cellar.first(db, \"SELECT id FROM notes\")))", "a Note needs \"title\""),
        ("print(Note.list_from(all(\"SELECT id FROM notes\")))", "a Note needs \"title\", but the query this row came from"),
        ("type Row:\n    id: number\n    size: number\nprint(Row.from(cellar.first(db, \"SELECT id FROM notes\")))", "a Row needs \"size\""),
        ("each(all(\"SELECT id FROM notes\"))", "each reads \"title\" from these rows, but the query doesn't give it."),
        ("print(all(\"SELECT id FROM notes WHERE {db} AND titel = 1\"))", "no column called \"titel\""),
    ] {
        let said = check(lines);
        assert!(said.contains(says), "{lines}\n{said}");
    }
}

#[test]
fn words_made_in_one_program_and_looked_for_in_another() {
    let page = "fn colour(job):\n    match job.state:\n        \"waiting\" => return \"grey\"\n        \"done\" => return \"green\"\n        _ => return \"red\"\nprint(colour({\"state\": \"failed\"}))\n";
    let server = |word: &str| format!("fn shown(done):\n    let state = if done: \"done\" else: \"{word}\"\n    return {{\"state\": state}}\nprint(shown(1 > 2))\n");
    let check = |word: &str| Project::new("words", &[("page.rv", page), ("server.rv", &server(word))]).check("server.rv");
    assert_eq!(check("waiting"), "No mistakes found in server.rv.\n");
    // Another word altogether is somebody else's business.
    assert_eq!(check("queued"), "No mistakes found in server.rv.\n");
    let said = check("waitign");
    assert!(said.contains("nothing looks for state \"waitign\""), "{said}");
    assert!(said.contains("did you mean \"waiting\"?"), "{said}");
}

#[test]
fn what_a_key_holds_everywhere_else() {
    let check = |make: &str, line: &str| {
        let code = format!("fn cut(whole: dict, by: number) = \"{{whole}} {{by}}\"\nfn made(name) = {{\"words\": {make}, \"name\": name}}\nlet one = made(\"a\")\n{line}\n");
        Project::new("keys", &[("app.rv", &code)]).check("app.rv")
    };
    let fine = "No mistakes found in app.rv.\n";
    let said = check("\"some\"", "print(one.words - 1)");
    assert!(said.contains("- needs numbers, but words is text everywhere else."), "{said}");
    let said = check("\"some\"", "print(cut(one.words, 2))");
    assert!(said.contains("cut needs a dictionary or a record for whole, but words is text everywhere else."), "{said}");
    assert_eq!(check("5", "print(one.words - 1)"), fine);
    // It isn't clear what name is.
    assert_eq!(check("name", "print(one.words - 1)"), fine);
    assert_eq!(check("\"some\"", "print(one.name - 1)"), fine);
}

#[test]
fn keys_one_slip_away() {
    let page = "fn shown(job) = \"{job.state} {job.owner}\"\nprint(shown({\"state\": \"on\", \"owner\": \"Ana\"}))\n";
    let check = |line: &str| Project::new("slips", &[("page.rv", page), ("server.rv", &format!("{line}\n"))]).check("server.rv");
    let fine = "No mistakes found in server.rv.\n";
    assert_eq!(check("print({\"state\": \"off\", \"owner\": \"Bo\"})"), fine);
    let said = check("print({\"state\": \"off\", \"onwer\": \"Bo\"})");
    assert!(said.contains("nothing reads the key \"onwer\"."), "{said}");
    assert!(said.contains("did you mean \"owner\"?"), "{said}");
    let said = check("fn f(sent) = sent.get(\"ownr\", \"\")\nprint(f({\"state\": \"off\"}))");
    assert!(said.contains("nothing makes the key \"ownr\"."), "{said}");
    // Written twice, or with the other one beside it: it's meant.
    assert_eq!(check("print({\"onwer\": 1}, {\"onwer\": 2})"), fine);
    assert_eq!(check("print({\"owner\": 1, \"onwer\": 2})"), fine);
    // One that a `dict` lists, and the words it lists for a key.
    let listed = |key: &str, words: &str| check(&format!("dict Job:\n    {key}: text\n    state: {words}\nfn f(j: Job) = j.state\nprint(f({{\"state\": \"off\", \"{key}\": \"Bo\"}}), {{\"state\": \"broken\"}})"));
    assert_eq!(listed("owner", "off | broken"), fine);
    let said = check("dict Job:\n    onwer: text\n    state: off | borken\nfn f(j: Job) = j.state\nprint(f, {\"state\": \"broken\"})");
    assert!(said.contains("nothing else here has the key \"onwer\"."), "{said}");
    assert!(said.contains("nothing else here has state \"borken\"."), "{said}");
    // More than one letter, or only the last one, makes another word.
    assert_eq!(check("print({\"states\": 1, \"power\": 2})"), fine);
}

#[test]
fn words_of_a_page() {
    let page = "fn element(tag, kids = [], attrs = {}) = [tag, kids, attrs]\nfn on(node, event, handler) = [node, event, handler]\n";
    let css = ".composer { color: red } .lane.wide { margin: 1.5em }";
    let check = |line: &str| {
        Project::new("page", &[("app.rv", &format!("use page\n{line}\n")), ("page.rv", page), ("static/look.css", css)]).check("app.rv")
    };
    let fine = "No mistakes found in app.rv.\n";
    assert_eq!(check("print(page.element(\"div\", [], {\"class\": \"composer wide\", \"href\": \"/\", \"data-x\": 1}))"), fine);
    // Somebody's own tag, and a class that's styled somewhere else.
    assert_eq!(check("print(page.element(\"my-clock\", [], {\"class\": \"sunny\"}))"), fine);
    for (line, says) in [
        ("page.element(\"dvi\")", ""),
        ("page.element(\"spna\")", "a page has no tag called \"spna\"."),
        ("page.element(\"a\", [], {\"herf\": \"/\"})", "a page has no attribute called \"herf\"."),
        ("page.on(1, \"scorll\", 2)", "a page has no event called \"scorll\"."),
        ("page.element(\"p\", [], {\"class\": \"wide compsoer\"})", "no style sheet has the class \"compsoer\"."),
    ] {
        let said = check(&format!("print({line})"));
        assert!(if says.is_empty() { said == fine } else { said.contains(says) }, "{said}");
    }
}

#[test]
fn a_dictionary_without_a_key_thats_always_read() {
    let functions = "fn change(chat, changes):\n    print(changes)\n    return chat.id\nfn rename(chat, title) = change(chat, {\"title\": title})\n\
                     fn maybe(m):\n    if m.contains(\"x\"):\n        return m.x\n    return m.y\nfn both(m) = m.contains(\"a\") and m.a > 1\n";
    let check = |line: &str| Project::new("reads", &[("app.rv", &format!("{functions}{line}\n"))]).check("app.rv");
    let fine = "No mistakes found in app.rv.\n";
    assert_eq!(check("print(change({\"id\": 1}, {\"a\": 2}), maybe({\"q\": 1}), both({\"q\": 1}))"), fine);
    let said = check("print(change({\"title\": 1}, {\"id\": 1}))");
    assert!(said.contains("change reads \"id\" from chat, but this dictionary doesn't have it."), "{said}");
    let said = check("print(rename({\"title\": 1}, \"b\"))");
    assert!(said.contains("rename reads \"id\" from chat"), "{said}");
}

/// `rove check` on its own looks at every file but the packages, and says
/// each mistake once, also when several files use the one it's in.
#[test]
fn the_whole_project_at_once() {
    let project = Project::new("whole", &[
        ("main.rv", "use parts\n\nprint(parts.twice(2))\n"),
        ("other.rv", "use parts\n\nprint(parts.twice(3))\n"),
        ("parts.rv", "fn twice(n) = n * 2\n"),
        ("tools/fill.rv", "fn unused_here():\n    let spare = 1\n\nunused_here()\n"),
        ("rove_packages/other/other.rv", "let broken =\n"),
    ]);
    let run = |args: &[&str]| project.run(args);
    let (fine, said) = run(&["check"]);
    assert!(fine && said.contains("--> tools/fill.rv, line 2") && said.ends_with("No mistakes found in 4 files.\n"), "{said}");
    assert_eq!(run(&["check", "."]).1, said);
    std::fs::write(project.0.join("parts.rv"), "fn twice(n) = m * 2\n").unwrap();
    let (fine, said) = run(&["check"]);
    assert!(!fine && said.matches("parts.rv, line 1").count() == 1 && said.ends_with("\n1 mistake in 4 files.\n"), "{said}");
    let (fine, said) = run(&["check", "--json"]);
    assert!(!fine && said.starts_with("{\"ok\":false") && said.lines().count() == 1, "{said}");
}

/// A file saved in another encoding is refused by name, whether it's the
/// program, a library or one of many. Beside the program, it's left out.
#[test]
fn files_that_are_not_utf_8() {
    let project = Project::new("latin", &[
        ("app.rv", "use cafe\n\nprint(cafe.name())\n"),
        ("alone.rv", "use page\n\nprint(1)\n"),
        ("page.rv", "fn box() = 1\n"),
    ]);
    std::fs::write(project.0.join("cafe.rv"), b"fn name() = \"caf\xe9\"\n").unwrap();
    std::fs::write(project.0.join("look.css"), b".caf\xe9 { color: red }\n").unwrap();
    let refused = "Error: \"cafe.rv\" isn't saved as UTF-8 text, so I can't read it.\n\n  \
                   Fix: open it in your editor and save it again with the encoding UTF-8.\n";
    let run = |args: &[&str]| project.run(args);
    assert_eq!(run(&["check", "cafe.rv"]), (false, refused.to_string()));
    assert_eq!(run(&["check", "app.rv"]), (false, refused.replace("cafe.rv", "./cafe.rv")));
    assert_eq!(run(&["check", "alone.rv"]), (true, "No mistakes found in alone.rv.\n".to_string()));
    std::fs::remove_file(project.0.join("app.rv")).unwrap();
    let (fine, said) = run(&["check"]);
    assert!(!fine && said.matches(refused).count() == 1 && said.ends_with("\n1 mistake in 3 files.\n"), "{said}");
}

#[test]
fn the_same_mistake_is_told_once() {
    let code = "use math\nprint(math.sine(1) + math.sine(2))\nprint(math.sine(3))\nprint(math.sine(4))\nprint(math.cosine(4))\n";
    let project = Project::new("repeated", &[("a.rv", code)]);
    let said = project.check("a.rv");
    assert_eq!(said.matches("called \"sine\"").count(), 1, "{said}");
    assert!(said.contains("\n\n  The same on lines 3 and 4.\n"), "{said}");
    assert!(said.trim_end().ends_with("That's 2 mistakes."), "{said}");
    let (_, json) = project.run(&["check", "--json", "a.rv"]);
    assert!(json.contains("\"line\":2,\"also\":[3,4]"), "{json}");
}

/// What's sure to go wrong is a mistake, what may is a note, and a function
/// with no name is how something is allowed to stop.
#[test]
fn what_is_sure_to_go_wrong_is_a_mistake() {
    let add = "fn add(x):\n    return x + 1\n\n";
    let check = |program: String| {
        let project = Project::new("sure", &[("a.rv", &program)]);
        let (fine, said) = project.run(&["check", "a.rv"]);
        let json = project.run(&["check", "a.rv", "--json"]).1;
        assert_eq!(json.starts_with("{\"ok\":true"), fine, "{json}");
        assert_eq!(said.contains("No mistakes found"), fine, "{said}");
        (fine, said)
    };
    for (program, says) in [
        (format!("{add}print(add(\"a\"))"), "Error: add needs a number for x, but this is text."),
        ("let days = [1, 2]\nprint(days[2])".to_string(), "Error: there's no item at position 2"),
        (
            "fn half(n):\n    promises result * 2 == n\n    return n - 1\n\nprint(half(2))".to_string(),
            "Error: half doesn't keep this promise when n is",
        ),
        ("test \"less\" for any a:\n    expect a - 1 > a".to_string(), "Error: this fails when a is"),
    ] {
        let (fine, said) = check(program);
        assert!(!fine && said.contains(says), "{said}");
    }
    for (program, notes) in [
        (format!("{add}print(attempt(fn() = add(\"a\")))"), 0),
        ("let days = [1, 2]\nprint(attempt(fn() = days[2]))".to_string(), 0),
        ("fn next(xs: list, i):\n    needs i >= 0 and i < xs.length\n    return xs[i + 1]\n\nprint(next([1, 2], 0))".to_string(), 1),
    ] {
        let (fine, said) = check(program);
        assert!(fine && said.matches("Note: ").count() == notes, "{said}");
    }
}
