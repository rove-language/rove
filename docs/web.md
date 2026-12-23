# Web apps in Rove

Rove can build a whole web app, the server and the pages, without
JavaScript or TypeScript. This guide builds one step by step.

The pieces, from the bottom up:

| Piece | Where | What it does |
| --- | --- | --- |
| `net` | built in | network connections: a server waits, a client connects, both send text |
| `http` | standard library | reads and writes HTTP, the text browsers and servers send each other; also fetches from other servers |
| `harbor` | package | a web app framework: routes, pages, forms, sessions, live pages |
| `cellar` | package | a database in one file, with SQLite |

Each is written in Rove (except `net`, which is C inside the runtime),
so you can open any of them and read how it works.

## 1. Hello, web

```
rove add harbor
```

`hello.rv`:

```
use harbor

fn home(request) = harbor.html("<h1>Hello from Rove!</h1>")

var app = harbor.app()
harbor.get(app, "/", home)
harbor.serve(app)
```

`rove run hello.rv`, then open http://localhost:8000. Each visit prints a
line like `200 GET / 0.3ms`. Settings change the rest:
`harbor.serve(app) <port: 3000, log: quiet>`.

The app is made with `var`, because adding routes changes it.

A route is a method (`get`, `post`, `put`, `patch`, `delete`), a path and
a function. The function gets the request and gives back the answer.
`harbor.html(...)` is a page, plain text is shown as it is, and a
dictionary, list or record is JSON:

```
fn greet(request) = {"hello": request.query.get("name", "you")}
harbor.get(app, "/api/greet", greet)      # /api/greet?name=Mia
```

Parts of a path that start with `:` match anything and land in
`request.params`:

```
fn show(request) = "Note number {request.params["id"]}"
harbor.get(app, "/notes/:id", show)
```

## 2. Pages from templates

Writing HTML inside Rove text gets messy fast. Templates are HTML files
with gaps, written with the same braces as Rove text:

`pages/notes.html`:

```html
<h1>{title}</h1>
<ul>
  {for note in notes}
  <li>{note.text} ({note.likes} likes)</li>
  {else}
  <li>Nothing yet.</li>
  {end}
</ul>
```

```
fn notes_page(request) = harbor.page("pages/notes.html", {"title": "Notes", "notes": notes})
```

Values are made safe for HTML on the way in: a note saying
`<script>` shows as that text and doesn't run. That's also why plain
text from a route is never sent as HTML: if it holds something a visitor
typed, it can't become a script on your page. `{raw x}` skips that, for
HTML you made yourself. [template.rv](../packages/harbor/template.rv)
lists every tag (`if`, `else`, `for`, `include`, comments).

## 3. Forms

A plain HTML form sends its fields; they arrive in `request.form`:

```html
<form method="post" action="/notes">
  <input name="text"> <button>Add</button>
</form>
```

```
fn add(request):
    let words = request.form.get("text", "").trim()
    if words == "":
        return err("a note needs some text")      # 400 Bad Request
    notes.add(Note(next_id, words))
    return harbor.redirect("/")                    # back to the list

harbor.post(app, "/notes", add)
```

## 4. Live pages, still without JavaScript

Add attributes, and only part of the page changes:

```html
<form method="post" action="/notes"
      live-post="/notes" live-target="#notes" live-error="#problem">
  <input name="text"> <button>Add</button>
</form>
<p id="problem"></p>
<ul id="notes">{include "list.html"}</ul>
```

The route answers with just the list when the request is live:

```
fn add(request):
    ...
    if request.live:
        return harbor.page("pages/list.html", {"notes": notes})
    return harbor.redirect("/")
```

Other things live attributes do: `live-get` to load something, `live-trigger="every 2s"` to refresh
a number, `live-trigger="input"` to search while typing, `live-swap="append"`
to add to a list, `live-confirm="Delete it?"` to ask first.
[live.rv](../packages/harbor/live.rv) has the whole list, and the small
script harbor adds to the page to make them work.

## 5. Remembering visitors

`request.session` is a dictionary kept for each visitor between
requests:

```
fn sign_in(request):
    request.session["name"] = request.form["name"]
    return harbor.redirect("/")

fn sign_out(request):
    harbor.end_session(request)
    return harbor.redirect("/")
```

Sessions live in memory, so a restart signs everyone out. For your own
cookies: `harbor.set_cookie(request, "theme", "dark", 30)` and
`request.cookies["theme"]`.

## 6. Keeping data in a database

```
rove add cellar
```

```
use cellar

let db = cellar.open("notes.db")
cellar.run(db, "CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY, text TEXT, likes INTEGER DEFAULT 0)")

fn list(request) = cellar.query(db, "SELECT * FROM notes ORDER BY id DESC")

fn add(request):
    let sent = harbor.json_body(request)?
    let id = cellar.insert(db, "notes", {"text": sent["text"]})
    return harbor.as_json({"id": id}, 201)
```

Values always go in through `?`s (`"... WHERE id = ?", [id]`), so what
visitors type can't change your SQL.

## 7. Pictures, CSS and other files

```
harbor.folder(app, "/static", "public")
```

serves `public/logo.png` at `/static/logo.png`, with the right type for
each file.

## 8. Asking other servers

```
use http

match http.get_json("https://api.example.com/weather?city=Pune"):
    ok(weather) => print(weather["temperature"])
    err(why) => print("no weather today: {why}")
```

## What's next

harbor reads many requests at once (with `net.ready`), so a slow visitor
doesn't hold up the others, but it runs routes one at a time. A route
that takes a long time, like one fetching from a slow server, makes the
others wait. Running routes side by side will come when Rove has
`spawn`. Uploading files from forms, bodies sent in chunks, and Windows
support for `net` aren't there yet either.

The whole example app is in
[packages/harbor/examples/notes](../packages/harbor/examples/notes/notes.rv).
