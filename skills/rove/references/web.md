# Web apps, servers, databases, and the packages

The language and the libraries in [library.md](library.md) come with `rove`.
Everything here is a **package**, which a project adds once:

```console
$ rove add page
```

That puts a copy in `rove_packages/page/`. Read its `README.md` (and `GUIDE.md`
if there is one) before using it, and don't guess names: `rove check` lists
what a package has when you ask for something it doesn't.

If `rove add` can't download a package, Rove was installed without its
packages: run the installer again (the `curl` line in [SKILL.md](../SKILL.md)),
which puts them in `~/.rove/packages`. Don't write a stand-in under a
package's name.

## A page in the browser: `page`

`rove web todo.rv` serves it and reloads on save. `rove build todo.rv --web`
makes a folder for any web host.

```text
use page

var todos = page.load("todos", [])
page.keep("todos", fn() = todos)

fn add(words):
    todos.add({"what": words, "done": false})

fn remove(todo):
    todos = filter(todos, fn(t) = t != todo)

fn row(todo) = page.row([
    page.edit(todo, "done", todo.what),
    page.button("Remove", fn() = remove(todo)),
]) |> page.with_key(todo.what)

fn view() = [
    page.heading("{filter(todos, fn(t) = not t.done).length} to do"),
    page.entry("What needs doing?", add),
    page.column(map(todos, row)),
]

page.show(view) <title: "To do">
```

- `view()` describes the page from your variables, and runs again after every
  click and key. Change the variable, never the page: there's no finding an
  element and changing it.
- A button that needs a value takes a small function:
  `page.button("Remove", fn() = remove(todo))`.
- Give the rows of a list that can change a key: `|> page.with_key(id)`.
- Looks are settings on a piece, not CSS: `page.card(kids) <pad: large>`,
  `page.button("Add", add) <look: primary>`, and
  `page.theme() <accent: "teal">` once for the whole app.
- `time.sleep` is refused in a browser: use `page.after(seconds, then)` or
  `page.every(seconds, then)`.
- JavaScript, when nothing else will do: `use js`, then
  `js.call("Math.max", [3, 9])`.

## A server with a database: `harbor` and `cellar`

`notes.rv` holds the work and its tests, with nothing that starts by itself:

```text
# notes: keep notes in a database file, behind a small web API.

use cellar
use harbor

dict NewNote:
    words: text

fn open_notes(path: text):
    let db = cellar.open(path)
    cellar.run(db, "CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY, words TEXT NOT NULL)")
    return db

# Add a note: ok(its id), or err(why).
fn add_note(db, sent):
    let note = NewNote.from(sent)?
    if note.words.trim() == "":
        return err("words is empty")
    return ok(cellar.insert(db, "notes", {"words": note.words.trim()}))

fn all_notes(db) = cellar.query(db, "SELECT id, words FROM notes ORDER BY id")

fn routes(db):
    fn create(request):
        let id = add_note(db, harbor.json_body(request)?)?
        return harbor.as_json({"id": id}, 201)

    return {
        "/api/notes": fn(request) = all_notes(db),
        "POST /api/notes": create,
        "/": "public",
    }

test "a note is kept, trimmed":
    let db = open_notes(":memory:")
    expect add_note(db, {"words": " tea "}) == ok(1)
    expect all_notes(db) == [{"id": 1, "words": "tea"}]

test "a note needs words":
    let db = open_notes(":memory:")
    expect add_note(db, {}) == err("words is missing")
    expect add_note(db, {"words": " "}) == err("words is empty")
```

`server.rv` starts it (http://localhost:8000 unless you say):

```text
use harbor
use notes

let db = notes.open_notes("notes.db")
harbor.serve(notes.routes(db)) <port: 8000>
```

- Routes are one dictionary: `"METHOD /path/:id": function` (GET when there's
  no method), or a folder's name to serve its files. `request.params["id"]`,
  `request.query`, `request.form` and `request.headers` hold what was sent.
- A route gives back a dictionary, list or record (sent as JSON), text (sent
  as plain text), `harbor.html(...)`, `harbor.page("home.html", values)`,
  `harbor.redirect("/")` or `harbor.not_found()`. An `err(why)` becomes a 400
  with the reason, so `?` is all a bad request needs.
- Check what visitors send with a `dict` and `Name.from(...)`, as above.
- **Values go into SQL through `?`,** in a list. Never build SQL with `{...}`.
- `harbor.page` and `page` pieces escape visitors' words. With `harbor.html`,
  call `harbor.escape(words)` yourself.
- `rove test` stops at a line outside a test that does something for real, like
  `harbor.serve(app)`. Keep it in `server.rv`, and test `notes.rv` with
  `cellar.open(":memory:")`, or write it under `if not system.is_testing():`.
- On Linux, cellar needs SQLite: `sudo apt install libsqlite3-dev`.
- Online, put a proxy that does HTTPS in front (Caddy, nginx), and serve with
  `<mode: production, proxy: https>`.

## A page that talks to that server: `wire`

`notes_page.rv`, built into the folder the server gives out with
`rove build notes_page.rv --web -o public`:

```text
use page
use wire

var notes = wire.ask("/api/notes")

fn add(words):
    wire.post("/api/notes", {"words": words}, fn(answer) = wire.again(notes))

fn view() = [
    page.heading("Notes"),
    page.entry("A new note", add),
    wire.show(notes, fn(list) = page.bullets(map(list, fn(note) = note["words"]))),
]

page.theme() <accent: "teal">
page.show(view) <title: "Notes">
```

`wire.show` shows "Loading..." while it waits, then the data, or what went
wrong. `wire.again(notes)` asks again.

## All the packages

| For | Packages |
| --- | --- |
| Web | `harbor`, `page`, `wire` (all above), `kit` (tabs, dialogs, toasts), `motion` (animation), `markdown`, `web` (sites from Markdown), `photo` (smaller pictures) |
| Data | `cellar` (above), `data` (tables, CSV, statistics), `shape` (checking data), `chart` (SVG charts) |
| Business | `login` (accounts), `secrets` (passwords, signing), `pay` (Stripe, Razorpay), `money` (exact amounts), `calendar` (days and dates), `mail` |
| AI | `talk` (ask a model), `evals` and `grade` (test and score models), `tensor` (number grids that learn), `llm` (small language models) |
| Games | `game`: 3D, in the browser and as an app. Read `rove_packages/game/AI-GUIDE.md`, one page, before writing any; `godot`: nodes for a game made in the Godot editor. Read `rove_packages/godot/AI-GUIDE.md` |
| Automation | `clockwork`: jobs that run by themselves (schedules, new files, web hooks) |
| Robots | `robot`, `robot_sim` |

`rove add` on its own lists them all. Use one of these before writing your own
version: money with decimals, dates by hand and home-made password storage are
where programs go wrong.
