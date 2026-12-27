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
        let out = Command::new(env!("CARGO_BIN_EXE_rove")).args(["check", file]).current_dir(&self.0).output().unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr)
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
    let said = check("print(all(\"SELECT id FORM notes\"))");
    assert!(said.contains("SQLite can't read this SQL"), "{said}");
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
    assert!(said.contains("nothing looks for \"waitign\" in state"), "{said}");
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
