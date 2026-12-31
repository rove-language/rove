# The Official Packages: harbor, cellar and robot

Rove keeps the language small and puts special areas in packages, each in
its own folder in `packages/` at `github.com/rove-language/rove`, ready to add with
`rove add`. This chapter covers four of them:

| Package | For |
| --- | --- |
| `harbor` | web apps: routes, pages, forms, sessions, JSON APIs, live pages |
| `cellar` | keeping data in a database file, with SQLite |
| `robot` | building blocks for robot programs: vectors, PID control, smoothing, paths |
| `robot_sim` | a simulated 2D robot, to try control code without hardware |

They're not built into the language: each is ordinary Rove code (plus a
little C for `cellar`) that you add to your project and can read, learn
from and change. This chapter gives a taste of each. Most packages have
examples, and `harbor`'s has a full guide, `GUIDE.md`.

## harbor: web apps

```console
$ rove add harbor
```

Here's a small but complete web app:

```rove check needs=harbor
use harbor

fn home(request) = harbor.html("<h1>Hello from Rove!</h1>")
fn greet(request) = {"hello": request.query.get("name", "you")}
fn show(request) = "Note number {request.params["id"]}"

harbor.serve({
    "/": home,
    "/api/greet": greet,
    "/notes/:id": show,
})
```

Run it and visit it, in a browser or with `curl`:

```console
$ rove run hello.rv
harbor is serving at http://localhost:8000  (Ctrl+C stops it)
  200 GET / 0.3ms
  200 GET /api/greet 0.1ms
  200 GET /notes/7 0.1ms
  404 GET /nope 0.1ms
```

```console
$ curl localhost:8000/
<h1>Hello from Rove!</h1>
$ curl "localhost:8000/api/greet?name=Mia"
{"hello":"Mia"}
$ curl localhost:8000/notes/7
Note number 7
```

The pieces:

- The dictionary holds the app's **routes**. A route is a method, a path and
  a function: `"/": home` answers a visitor asking for a page (GET), and
  `"POST /notes": add` answers a form. The function gets the request and
  gives back the answer. A folder's name in place of a function,
  `"/static": "public"`, serves the files in it.
- What a route gives back decides the answer: `harbor.html(...)` is a web
  page, a dictionary, list or record is sent as JSON, and plain text is
  sent as text. `err("why")` sends a 400 Bad Request.
- Parts of a path that start with `:` match anything and land in
  `request.params`. The part after `?` is in `request.query`, and form
  fields are in `request.form`.
- `harbor.serve(...)` starts the server. It takes settings, like
  `<port: 3000, log: quiet, mode: production>`.
- `var app = harbor.app({...})` makes the app without starting it, so more
  can be added: `harbor.get(app, "/about", about)`, `harbor.post`, and so
  on. Then `harbor.serve(app)` starts it.

### Pages from templates

Writing HTML inside Rove text gets messy fast, so harbor has templates:
HTML files with gaps, written with the same braces as Rove text.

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

```rove ignore
fn notes_page(request) = harbor.page("pages/notes.html", {"title": "Notes", "notes": notes})
```

Values are made safe for HTML on the way in, so a note that says
`<script>` shows as text and never runs. `{raw x}` skips that, for HTML
you made yourself.

### Pages without HTML

The `page` package from Chapter 18 builds pages in the browser out of
Rove values. A server can send the same pieces as a finished page, so
there's no HTML to write at all:

```rove check needs=harbor,page
use harbor
use page

var notes = ["Learn Rove", "Build a web app"]

fn home(request) = [
    page.heading("Notes") <color: "navy">,
    page.bullets(notes),
    page.form([page.field("words"), page.button("Add")], "/notes"),
]

fn add(request):
    let sent = harbor.fields(request, ["words"])?
    notes.add(sent["words"])
    return harbor.redirect("/")

harbor.serve({"/": home, "POST /notes": add}, page.reply)
```

`page.reply` is how harbor turns the pieces a route gives back into a whole
page, with every value made safe. `harbor.fields` gets the words sent for
each name, and an empty one is answered with "words is missing". No Rove runs in the page the visitor
gets, so a button there can't call a function: the form goes to an
address, `"/notes"`, and a route answers it. harbor's `examples/shopping`
is a whole app made this way.

### And more

- **Forms:** `harbor.fields(request, ["text"])?` reads the fields that have
  to be there, and `request.form` holds them all;
  `harbor.redirect("/")` sends the browser somewhere else.
- **Sessions and cookies:** `request.session` is a dictionary kept for each
  visitor; `harbor.set_cookie` and `request.cookies` for your own cookies.
- **JSON APIs:** `harbor.json_body(request)?` reads a JSON body as a
  result; `harbor.as_json(value, 201)` answers with a status.
- **Files:** `harbor.folder(app, "/static", "public")` serves a folder of
  pictures, CSS and so on.
- **Live pages, without JavaScript:** add attributes like
  `live-post="/like"` and `live-target="#notes"` to HTML, and only that
  part of the page updates. harbor adds the small script that makes it
  work.
- **Sockets, for chats and live numbers:** `harbor.socket(app, "/chat",
  chat)` keeps a connection open to each browser. `chat` gets an event
  when a browser connects, sends a message, or leaves, and
  `harbor.send_all(event.socket, html)` tells every browser at once. In
  the page, `<form live-socket="/chat" live-target="#lines"
  live-swap="append">` is all it takes. harbor's `examples/chat` is a
  whole chat room. `harbor.close(event.socket)` hangs up on a browser,
  and a page written in Rove can use a socket route too, through the
  `wire` package (`examples/poll`, a live poll).

harbor reads many requests at once, so a slow visitor doesn't hold up the
others, and neither does a route that waits, for another website or a
program: each one is a task (Chapter 15). Routes that change something,
which is every method but GET, wait for each other, so two visitors can't
both buy the last ticket.

To put an app on the internet, serve it with `<mode: production, proxy:
https>` and run a program that does HTTPS, like Caddy or nginx, in front
of it. Cookies are then only sent over HTTPS, and `request.ip` is the
visitor's address, not that program's. harbor's `GUIDE.md` has the whole
setup, under "Putting it online".

## cellar: a database in a file

```console
$ rove add cellar
```

`cellar` keeps data in an SQLite database: one file, no server to run.
It needs SQLite's C library on your computer (on Debian or Ubuntu,
`sudo apt install libsqlite3-dev`).

```rove needs=cellar
use cellar

let db = cellar.open(":memory:")
cellar.run(db, "CREATE TABLE books (id INTEGER PRIMARY KEY, title TEXT, year INTEGER)")

cellar.insert(db, "books", {"title": "Dune", "year": 1965})
let id = cellar.insert(db, "books", {"title": "Neuromancer", "year": 1984})
print("added #{id}")

for book in cellar.query(db, "SELECT * FROM books WHERE year > ? ORDER BY year", [1960]):
    print("{book["title"]} ({book["year"]})")

print(cellar.value(db, "SELECT COUNT(*) FROM books"))
print(cellar.first(db, "SELECT title FROM books WHERE id = ?", [1]))

cellar.update(db, "books", {"year": 1966}, "title = ?", ["Dune"])
cellar.delete(db, "books", "id = ?", [2])
print(cellar.query(db, "SELECT title, year FROM books"))
```

```output
added #2
Dune (1965)
Neuromancer (1984)
2
{"title": "Dune"}
[{"title": "Dune", "year": 1966}]
```

- `cellar.open(path)` opens a database file, making it if needed.
  `":memory:"` makes one that lives only while the program runs, which is
  handy for tests.
- `cellar.query` gives back rows as dictionaries; `cellar.first` gives the
  first row (or `nothing`), and `cellar.value` the first value of the
  first row.
- `cellar.insert` gives back the new row's id; `cellar.update` and
  `cellar.delete` give back how many rows changed.
- **Values always go in through `?`s**, as a list after the SQL. Never
  build SQL by putting values into the text with `{}`: values passed
  through `?`s can't change your SQL, which is what keeps a program safe
  from *SQL injection*, one of the most common security holes on the web.
- `cellar.together(db, fn() = ...)` makes several changes all or nothing:
  if anything inside stops, every change it made is undone.

## robot and robot_sim: control code

```console
$ rove add robot robot_sim
```

`robot` is a set of building blocks for robot programs, not a ready-made
robot: vectors and angles, a PID controller, ways to shape and smooth
signals, timers, and paths. `robot_sim` is a simulated robot on a flat
floor, built on `robot`, so you can try control code without hardware.

Here, a simulated robot drives a delivery route three times, with the same
control loop tuned three ways by a settings tag:

```rove needs=robot,robot_sim
use robot_sim

let route = [[4, 1], [6, 4], [2, 5], [0, 2]]

fn report(name, trip):
    let seconds = (trip.length - 1) * 0.1
    print("{name}: {seconds <digits: 1>}s, {robot_sim.trip_length(trip) <digits: 2>}m driven")

var a = robot_sim.new(0, 0)
report("smooth", robot_sim.follow(a, route) <log: quiet>)
var b = robot_sim.new(0, 0)
report("fast", robot_sim.follow(b, route) <tuning: fast, log: quiet>)
var c = robot_sim.new(0, 0)
report("precise", robot_sim.follow(c, route) <tuning: precise, log: quiet>)

print("")
var bot = robot_sim.new(0, 0)
let trip = robot_sim.follow(bot, route) <tuning: fast>
robot_sim.draw(trip, route)
```

```output
smooth: 22.0s, 15.37m driven
fast: 13.7s, 15.36m driven
precise: 32.6s, 15.27m driven

  reached (4, 1) at 3.4s
  reached (6, 4) at 6.6s
  reached (2, 5) at 10.4s
  reached (0, 2) at 13.7s
|       .o.....
|     ..       .........
|    ..                 .o
|   ..                 ..
|  ..                 ..
| .                  ..
|o.                 ..
|                 ...
|             ...o.
|      .......
|S.....
```

This is settings tags doing exactly what they were designed for:
`<tuning: fast>` changes how `follow` drives, on this one call, and
everything else stays the same.

### Building your own controller

The building blocks are just as easy to use directly. A *PID controller*
is the classic way to steer something towards a target: it looks at how
far off you are now (P), how far off you've been over time (I), and how
fast that's changing (D). Here's a simulated drone holding its height at
10 meters with one:

```rove needs=robot
use robot

let target = 10.0      # meters
let dt = 0.05          # seconds per step: a 20 Hz control loop
let gravity = 9.8

var height = 0.0
var climb = 0.0        # meters per second, up is positive
var throttle = 0.0     # 0 to 1; 0.5 just holds the drone up

var hold = robot.pid(0.05, 0.01, 0.12, 0.5)
var sensor = robot.smoother(0.3)  # the height sensor is noisy

for step in 1...400:
    let noise = [0.3, -0.2, 0.1, -0.4, 0.25][step % 5]
    let measured = robot.smooth(sensor, height + noise)
    let wanted = 0.5 + robot.update(hold, target - measured, dt)
    throttle = robot.ramp(throttle, wanted, 0.05)
    climb += (throttle * 2 * gravity - gravity) * dt
    height = max([height + climb * dt, 0])
    if step % 80 == 0:
        print("{step * dt <digits: 1, width: 4, align: right>}s  height {height <digits: 2, width: 5, align: right>}m")
```

```output
 4.0s  height 10.86m
 8.0s  height 12.05m
12.0s  height 10.96m
16.0s  height 10.16m
20.0s  height  9.93m
```

The drone overshoots at first, then settles towards 10 meters, which is
what a PID controller with these gains does. Try changing the three
numbers in `robot.pid` and watch how the flight changes.

- `robot.pid(kp, ki, kd, limit)` makes a controller, and
  `robot.update(controller, error, dt)` gives the correction for one step.
- `robot.smoother(weight)` and `robot.smooth` calm a noisy sensor.
- `robot.ramp(current, target, step)` stops a motor from jumping too fast.

Real hardware (pins, motors, a Raspberry Pi) will come as packages built
on calling C (Chapter 16), with these same building blocks on top.

## Summary

`harbor` builds web apps from routes, templates, forms and sessions,
without JavaScript. `cellar` keeps data in an SQLite file, with values
always passed safely through `?`s. `robot` gives building blocks for
control code, and `robot_sim` a simulated robot to try it on. All of them
are added with `rove add`, and all of them are Rove code you can read.
