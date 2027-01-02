# Web apps in Rove

Rove can build a whole web app, the server and the pages, without
JavaScript or TypeScript. This guide builds one step by step.

The pieces, from the bottom up:

| Piece | Where | What it does |
| --- | --- | --- |
| `net` | built in | network connections: a server waits, a client connects, both send text |
| `http` | standard library | reads and writes HTTP, the text browsers and servers send each other; also fetches from other servers |
| `harbor` | package | a web app framework: routes, pages, forms, sessions, live pages |
| `page` | package | what pages show, made of Rove values: no HTML |
| `cellar` | package | a database in one file, with SQLite |

Each is written in Rove (except `net`, which is C inside the runtime),
so you can open any of them and read how it works.

This guide is about the server. For the part that runs in the browser,
in Rove too, see [page](https://github.com/rove-language/rove/tree/main/packages/page) for what
the page shows and [wire](https://github.com/rove-language/rove/tree/main/packages/wire) for
asking a harbor server for data.

## 1. Hello, web

```
rove add harbor
```

`hello.rv`:

```
use harbor

fn home(request) = harbor.html("<h1>Hello from Rove!</h1>")

harbor.serve({"/": home})
```

`rove run hello.rv`, then open http://localhost:8000. Each visit prints a
line like `200 GET / 0.3ms`. Settings change the rest:
`harbor.serve({"/": home}) <port: 3000, log: quiet>`.

The dictionary holds every route of the app. A route is a method, a path
and a function: `"/": home` answers visitors asking for a page (GET), and
`"POST /notes": add` answers a form. The function gets the request and gives back the answer.
`harbor.html(...)` is a page, plain text is shown as it is, and a
dictionary, list or record is JSON:

```
fn greet(request) = {"hello": request.query.get("name", "you")}

harbor.serve({
    "/": home,
    "/api/greet": greet,      # /api/greet?name=Mia
})
```

Parts of a path that start with `:` match anything and land in
`request.params`:

```
fn show(request) = "Note number {request.params["id"]}"
# its route: "/notes/:id": show
```

A part can have a slash in it, if the address writes it as `%2F`:
`/notes/a%2Fb` gives this route the id `a/b`. In `request.path` it stays
`%2F`, so a question asked with `harbor.before` can't take it for the
start of a new part. An id that could lead out of a folder, like
`../secret`, gets a 404.

You can also make the app first and add routes to it one at a time, which
is handy when another package adds some of them. Both ways are the same
app, and the rest of this guide uses whichever is shorter:

```
var app = harbor.app({"/": home})
harbor.get(app, "/notes/:id", show)
harbor.serve(app)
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
HTML you made yourself. [template.rv](template.rv)
lists every tag (`if`, `else`, `for`, `include`, comments).

### Pages without HTML

With the `page` package (`rove add page`), a page can be made of Rove
values instead, the same pieces and style tags an app in the browser
uses. A route gives them back, and the visitor gets a
whole page:

```
use harbor
use page

page.theme() <accent: "seagreen">

fn notes_page(request) = [
    page.heading("Notes"),
    page.bullets(map(notes, fn(note) = note.text)),
    page.form([
        page.field("text") <hint: "Something to remember">,
        page.button("Add") <look: primary>,
    ], "/notes"),
]

harbor.serve({"/": notes_page, "POST /notes": add_note}, page.reply)
```

`page.reply`, the last value there, is how harbor turns pieces into a
page: its first heading is the title in the browser's tab. For a page with
another title, or without the built-in look, answer with
`harbor.html(page.document(pieces) <title: "Notes">)` instead.

Every value is made safe here too, and a typo in a style is caught before
the server starts. Call `page.theme` and `page.style` once, as above, not
in a route. The page is plain HTML with no Rove running in it, so a button
can't call a function: forms go to an address, and the live attributes
from part 4 go on with `page.with`:

```
page.button("Like") |> page.with({"live-post": "/like/7", "live-target": "#likes"})
```

A route answering a live request gives back just the pieces that change,
and only those are sent.
[examples/shopping](examples/shopping/shopping.rv) is a whole app made
this way.

## 3. Forms

A plain HTML form sends its fields; they arrive in `request.form`:

```html
<form method="post" action="/notes">
  <input name="text"> <button>Add</button>
</form>
```

```
fn add(request):
    let sent = harbor.fields(request, ["text"])?   # 400 Bad Request if it's empty
    notes.add(Note(next_id, sent["text"]))
    return harbor.redirect("/")                    # back to the list

# its route: "POST /notes": add
```

`harbor.fields` gives you the words sent for each name you ask for,
without the spaces around them, and an `err` that says which one is
missing. It reads JSON sent to the route too, so the same function can
answer a form and a program.

Boxes to tick that share a name send it once for each. `request.form` has
only the last of those; `harbor.choices` gives a list of them all, and `[]`
when none was ticked:

```html
<input type="checkbox" name="topping" value="ham"> Ham
<input type="checkbox" name="topping" value="olives"> Olives
```

```
let toppings = harbor.choices(request, "topping")   # ["ham", "olives"]
```

It reads an address like `/find?tag=red&tag=blue` too.

### Files

A form can send files too, if it says so with `enctype`:

```
<form method="post" action="/photos" enctype="multipart/form-data">
  <input type="file" name="photo"> <button>Send</button>
</form>
```

They arrive in `request.files`, each with its `name`, `kind`, `content`
and `size`; the other boxes are in `request.form` as before:

```
fn add_photo(request):
    let photo = request.files.get("photo", nothing)
    if photo == nothing or photo.kind != "image/png":
        return err("choose a PNG picture")
    files.write("photos/{random.token(16)}.png", photo.content)
    return harbor.redirect("/photos")
```

The name and the kind are only what the visitor's browser says. Pick your
own name for the file you keep, as here. A whole request can be 10 MB.
Don't cut a picture's content up with `slice`: that counts characters,
and a picture isn't made of characters.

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
[live.rv](live.rv) has the whole list, and the small
script harbor adds to the page to make them work.

### Talking both ways: sockets

A live element asks and the server answers. For a chat, a game or a
dashboard, the server also needs to speak first, the moment something
happens. A socket route keeps a connection (a WebSocket) open to each
browser:

```
var said = []

fn line(name, words) = "<li><b>{harbor.escape(name)}</b> {harbor.escape(words)}</li>"

fn chat(event):
    if event.kind == "message":
        let words = event.form.get("words", "")
        said.add(words)
        harbor.send_all(event.socket, line(event.form.get("name", "someone"), words))

harbor.socket(app, "/chat", chat)
```

```html
<ul id="lines"></ul>
<form live-socket="/chat" live-target="#lines" live-swap="append">
  <input name="name"> <input name="words"> <button>Send</button>
</form>
```

`live-socket` opens the socket when the page loads (and again if it
drops, but not if the route hung up on purpose with
`harbor.close(event.socket)`). Sending the form sends its fields over the socket, which the
route sees as `event.form`; each message the server sends is HTML, put
where `live-target` and `live-swap` say. The route's function gets an
event for each thing that happens: `event.kind` is `"open"`,
`"message"` or `"close"`, and `event.socket.request` is the request
that opened it, with its cookies and session. `harbor.send_to(socket,
html)` answers one browser, `harbor.send_all(socket, html)` every
browser on that route. What you send is put in as HTML, so escape a
visitor's words, as `line` does. [examples/chat](examples/chat) is the
whole chat room.

A route can also hang up on a browser: `harbor.close(event.socket)`.
The browser is told the conversation is over, so `live-socket` doesn't
reconnect, and the route gets its `"close"` event as usual.

The page doesn't have to be HTML: a page written in Rove with the `page`
package can talk to a socket route through the `wire` package.
`wire.connect("/poll", heard, changed)` opens the socket, `heard` gets
each message (JSON comes back as a dictionary), `wire.say(socket,
{"vote": "tea"})` sends one (the route sees it as `event.form`), and
`changed` hears `"open"` and `"closed"`. [examples/poll](examples/poll)
is a live poll built that way, server and page both in Rove.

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

That waits for the answer, and while a server waits, its visitors wait
too. In a route, start the question with `http.start` and give harbor the
rest to do. Only the visitor who asked waits; everyone else is served:

```
fn weather(request):
    let going = http.start("GET", "https://api.example.com/weather?city=Pune")?
    return harbor.later(going, shown)

fn shown(answer):
    match answer:
        ok(response) => return harbor.html(harbor.escape(response.body))
        err(why) => return harbor.status(502, "No weather today: {why}")
```

`harbor.follow(going, hear)` is for an answer to show while it's still
being written: `hear` gets each piece as it arrives, to send on over a
socket.

### Slow routes

A route can simply take its time. While it waits, for `http.get`, a program
or `time.sleep`, the others go on, so one slow page doesn't hold up the
rest:

```
fn weather(request):
    let answer = http.get("https://api.example.com/pune")?
    return harbor.html(harbor.escape(answer.body))
```

Routes that **change something**, which is every method but GET, take turns:
one waits until the one before it is done. So this never sells the last
ticket twice, however long the bank takes:

```
fn buy(request):
    if left == 0:
        return "sold out"
    pay(request)?           # asks the bank, and waits
    left -= 1
    return "yours"
```

GET routes don't wait for anybody. One that waits in the middle may find
that another route has changed something meanwhile, so change things only in
routes with another method. `harbor.serve(app) <changes: together>` lets
every route go on at the same time; then check again after each wait. At
most 200 routes go on at once, and the next ones wait. Socket routes hear
their messages in order, in the same line as the changes.

Only waiting happens at the same time. A route that works something out for
a second still holds up everybody for that second.

## 9. Putting it online

harbor speaks plain HTTP. On the internet you want HTTPS, so nobody in
between can read what your visitors send. A program in front of your app,
called a proxy, does that part: visitors talk HTTPS to the proxy, and the
proxy passes each request to harbor on the same computer. You need a
computer that is always on, like a small rented server, and a domain
name pointing at it.

**1. Tell harbor about the proxy**, in the line that starts the app:

```
harbor.serve(app) <mode: production, proxy: https>
```

`mode: production` keeps error pages from showing what went wrong
inside. `proxy: https` does two things: cookies are marked Secure, so
browsers never send them over plain HTTP, and `request.ip` is the
visitor's address instead of the proxy's. (`request.secure` is true, if a
route wants to know.) Leave `proxy` out while you try the app on your own
computer: some browsers don't keep Secure cookies from an `http://`
address.

Keep `host` as it is, "localhost": then only the proxy can reach harbor,
and nobody can go around it.

**2. Run the proxy.** [Caddy](https://caddyserver.com) is the shortest
way, because it gets the HTTPS certificate and renews it by itself. After
installing it, this is the whole `/etc/caddy/Caddyfile`, with your own
domain:

```text
example.com {
    reverse_proxy localhost:8000
}
```

`sudo systemctl reload caddy`, and https://example.com is your app. Ports
80 and 443 must be open to the internet. Visitors who type `http://` are
sent to `https://`, and sockets (`harbor.socket`) work with nothing more
to set.

**3. Keep the app running** after you log out, and start it again if it
stops. Build it on the server with `rove build app.rv`, then write
`/etc/systemd/system/myapp.service`:

```text
[Unit]
Description=My Rove app
After=network.target

[Service]
User=myapp
WorkingDirectory=/srv/myapp
ExecStart=/srv/myapp/app
Restart=always

[Install]
WantedBy=multi-user.target
```

`User` is an account without special rights (`sudo useradd --system
myapp`), and `WorkingDirectory` is the folder that has your `pages` and
`public` folders in it. `sudo systemctl enable --now myapp` starts it, and
`journalctl -u myapp` shows the line harbor prints for each request.

### With nginx instead

If the server already runs nginx, this goes in its site file. The
certificate comes from a tool like certbot:

```text
server {
    listen 443 ssl;
    server_name example.com;
    ssl_certificate     /etc/letsencrypt/live/example.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/example.com/privkey.pem;

    client_max_body_size 10m;

    location / {
        proxy_pass http://localhost:8000;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $remote_addr;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_read_timeout 1h;
    }
}
```

The `Upgrade` and `Connection` lines are for sockets, and
`proxy_read_timeout` keeps a quiet one open for an hour instead of a
minute. `X-Forwarded-For` is where harbor finds the visitor's address.

harbor believes `X-Forwarded-For` only from a proxy on the same computer.
From anywhere else, `request.ip` is the address the connection came from:
a proxy on another computer, or in its own container, is the visitor as
far as `request.ip` goes.

## What's next

Bodies sent in chunks and Windows support for `net` aren't there yet.

The whole example app is in
[examples/notes](examples/notes/notes.rv).
