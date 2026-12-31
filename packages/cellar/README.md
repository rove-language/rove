# cellar

Keep your program's data in a database file, with SQLite. Rows come back as dictionaries, and values always go in through `?`s, so they can't change the SQL.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add cellar
```

That puts a copy in `rove_packages/cellar/`, where you can read it and even change it. Then `use cellar` in your program.

It needs SQLite's library, which comes with macOS. On Linux: `sudo apt install libsqlite3-dev` (or your system's package for it).

## Examples

- [examples/todo.rv](examples/todo.rv): a to-do list kept in a database file

## Using it

```text
use cellar

let db = cellar.open("notes.db")
cellar.run(db, "CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY, text TEXT, likes INTEGER DEFAULT 0)")

let id = cellar.insert(db, "notes", {"text": "Learn Rove"})
cellar.update(db, "notes", {"likes": 3}, "id = ?", [id])

for note in cellar.query(db, "SELECT * FROM notes WHERE likes > ?", [2]):
    print(note["text"])

let total = cellar.value(db, "SELECT count(*) FROM notes")
```

A database is one file (here notes.db), so there's no server to set up. You ask it things in SQL, the language nearly every database speaks. Rows come back as dictionaries, with a key for each column.

Values go into SQL through ?s, never by putting them into the text yourself: query(db, "SELECT * FROM users WHERE name = ?", [name]). Then a name like  x' OR '1'='1  is only a strange name, not a command that shows everyone's data. (That trick is called SQL injection.)

Rove's whole numbers are SQL INTEGERs, decimals are REALs, text is TEXT, true and false are 1 and 0, and nothing is NULL. Text ends at a \u{0} character, if it has one, because C ends text there.

cellar needs SQLite's library, which comes with macOS. On Linux, install it with:  sudo apt install libsqlite3-dev  (or your system's package for it).

This file is written in Rove, calling SQLite's C functions. cellar.h has the few small C helpers it needs.

### Functions

#### `cellar.open(path) <sharing: yes | no = no>`

Open a database file, making it if it isn't there. ":memory:" makes one that lives only while the program runs, handy for tests.

<sharing: yes> is for a database that several programs use at once, like a website and its nightly jobs: reading never waits for writing, and a row can't point at one that isn't there (REFERENCES is checked).

#### `cellar.close(db)`

Close a database when you're done with it. (Ending the program closes it too.)

#### `cellar.run(db, sql, values = [])`

Run SQL that changes things (CREATE, INSERT, UPDATE, DELETE, ...). Gives back how many rows it changed.

#### `cellar.query(db, sql, values = [])`

Run SQL that reads (SELECT), and give back every row it found, each as a dictionary: [{"id": 1, "text": "Learn Rove"}, ...].

#### `cellar.first(db, sql, values = [])`

The first row a SELECT finds, or nothing if it finds none.

#### `cellar.only(db, sql, values = [])`

The row a SELECT finds, when it has to be there: one just added, or a count, which always has an answer. The program stops if there's none.

#### `cellar.value(db, sql, values = [])`

The first value of the first row: for questions with one answer, like "SELECT count(*) FROM notes". nothing if there's no row.

#### `cellar.insert(db, table, row)`

Add a row, like insert(db, "notes", {"text": "hi", "likes": 0}). Gives back the new row's id.

#### `cellar.update(db, table, changes, where, values = [])`

Change rows: update(db, "notes", {"likes": 4}, "id = ?", [7]). where is SQL that picks the rows, with ?s for its values. Gives back how many rows changed.

#### `cellar.delete(db, table, where, values = [])`

Delete rows: delete(db, "notes", "id = ?", [7]). Gives back how many went.

#### `cellar.together(db, changes)`

Do several changes as one: either all of them happen, or none do. They are undone if anything stops on the way, or if the function gives back err(why). Gives back what the function gave back, so an err can go straight on to whoever asked:

```text
cellar.together(db, fn() = move_money(db, from, to, 10))?
```

together can be used inside together: if the inner one fails, only its own changes are undone. (SQLite calls each one a savepoint.)

When two programs share a database, like a website and its nightly jobs, the second waits for its turn before changes() reads anything. So it's safe to look first and then change: "is this seat free?", then book it.

#### `cellar.grow(db, folder)`

Bring a database's tables up to date from a folder of .sql files, each one a step, taken in the order of their names:

```text
schema/01-start.sql      CREATE TABLE notes (...);
schema/02-stars.sql      ALTER TABLE notes ADD COLUMN stars INTEGER;

cellar.grow(db, "schema")
```

The database remembers how many steps it has taken, so only new ones run, and an old copy catches up when it's opened. Add a file for each change, and never edit one that has run somewhere. If a step fails, none of them happen. Gives back how many steps it took.

#### `cellar.copy(db, path)`

Keep a whole copy of the database in a new file, even while people are using it, and check that it's sound: ok(path), or err(why).

*Made from the comments in [cellar.rv](cellar.rv). Read the file itself for every detail.*

## Testing

```console
$ rove test .
```

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
