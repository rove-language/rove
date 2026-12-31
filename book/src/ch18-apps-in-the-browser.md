# Apps in the Browser

Chapter 17 built a web server in Rove. The pages it sent were HTML, and
anything that happened in the page itself, without asking the server,
would normally be JavaScript, or TypeScript to keep large code bases in
order. This chapter replaces that half too. A Rove program can run inside
the page: the same language, the same checks before it runs, and the same
reports when it stops.

Building for the browser is part of Rove itself, and so is `js`, which
reaches anything JavaScript can. The rest are packages, added with
`rove add` like the ones in Chapter 17:

| Library | Where | For |
| --- | --- | --- |
| `js` | built in | anything JavaScript can do: the browser's own objects, and npm packages |
| `page` | package | what the page shows, and what happens on clicks, typing, keys and time |
| `wire` | package | asking servers for data, and keeping a line open to them |
| `kit` | package | ready-made pieces: tabs, dialogs, toasts, page numbers and more |
| `motion` | package | animation: tweens, springs, reveals and turning in 3D |
| `shape` | package | checking data from forms and servers, with clear messages |
| `markdown` | package | turning Markdown into HTML, safely |
| `chart` | package | bar, line, pie and spark charts |

## A first app

```rove check needs=page
use page

var count = 0

fn add():
    count += 1

fn reset():
    count = 0

fn view() = [
    page.heading("Clicks: {count}"),
    page.row([
        page.button("Add one", add) <look: primary>,
        page.button("Reset", reset) <look: subtle>,
    ]),
]

page.show(view)
```

Save it as `counter.rv`, add the page package to the folder it's in, and
try it:

```console
$ rove add page
$ rove web counter.rv
Serving counter.rv at http://localhost:8000
  It builds again, and the page reloads, when you save. Ctrl+C to stop.
```

Open the address and click. Change `"Clicks"` to `"Taps"` and save: the
page reloads with the change.

You don't need to install anything else for this: Rove turns the
program into JavaScript, which every browser already runs. (There is
also a WebAssembly build, `--wasm`, for programs that do a lot of
number crunching. It's the only part that needs more tools; see
"Faster, with WebAssembly" at the end of this chapter.)

## Describe the page; change variables

Look at what's *not* in that program: nothing finds the heading and
changes its text when `count` changes. That's the whole idea of `page`.

`view()` says what the page should look like *right now*, from your
variables. `page.show(view)` draws it (a list goes
one piece under another), and after anything your code does
(a click, a key, a timer, an answer from a server) it asks `view()` again
and changes only the parts of the page that are different. Your code
changes plain variables; the page follows. There is no second copy of
your data inside the page to keep in step, which is where most bugs in
browser code come from.

The pieces of a page are ordinary Rove values (dictionaries, as it
happens), made by functions like `page.heading`, `page.button` and
`page.row`. So building a page is just calling functions: `map` makes
one piece per item of a list, and a function can return different pieces
depending on an `if`. A list can hold text, numbers and `nothing` too,
and `nothing` is left out, which is what `page.when` uses:

```rove ignore
page.when(saving, page.muted("Saving..."))
```

And settings tags, from Chapter 5, are how you ask for something other
than the plain choice:

```rove ignore
page.button("Delete", remove) <look: danger>
page.heading("Details") <level: 2>
page.text_box(email, set_email) <hint: "you@example.com", kind: "email">
```

## How it looks

Every piece takes the same style settings, so an app needs no CSS.
They're words, not measurements, and a typo like `<gap: lage>` is caught
before the app runs:

```rove ignore
page.column([
    page.heading("Planets") <size: huge, color: "navy">,
    page.card(facts) <pad: large, round: large, shadow: soft, width: narrow>,
]) <gap: large, align: center>
```

The settings are `size` (small, normal, large, huge), `weight` (normal,
bold), `color` and `background` (a colour like "tomato" or "#1e90ff", or
the theme's own "accent", "soft", "danger"), `pad` and `gap` (none,
small, normal, large), `align` (start, center, end), `width` (narrow,
half, full), `round` (none, small, large) and `shadow` (none, soft,
strong). A few more help with fancier pages: `glow` (a colour), `glass`
(none, soft, strong) for see-through panels, `pin` (top, bottom, full)
to keep a piece in place while the page scrolls, and `stick` (top).
`background` also takes colours that fade into each other:

```rove ignore
page.card(facts) <background: page.fade(["#1e3a8a", "black"])>
page.grid(planets) <columns: 4, narrow: 1, gap: large>
page.layers([sky, orrery, words])
```

`page.grid` sets pieces in equal columns (`narrow:` is how many on a
phone), and `page.layers` puts pieces on top of each other, the first at
the back; `<place: bottom_left>` on a piece inside says where it sits
(top_left through bottom_right, or center). For text there's `caps`
(yes, no), `spacing` between letters (tight, normal, wide) and `line`
spacing (tight, normal, loose). And for things that move: `<loop: spin>`
(spin, pulse, float, twinkle or breathe, with `seconds:` for how long one
goes round), `<hover: lift>` (lift, grow, glow, brighten) and
`<smooth: 0.4>`, which eases every change to a piece in over that many
seconds. They all stop for people whose computer asks for less motion. `page.theme() <mode: dark, accent: "teal", font: "serif">` sets
the look of the whole app once; the font can also be the name of any
Google font, like `"Inter"`, which is loaded for you, and `titles:` sets
one for headings. For anything else,
`page.with_style(node, css)` still takes CSS.

## A to-do list

Here's a whole app: typing, adding with Enter, ticking things off,
filtering, and remembering the list between visits.

```rove check needs=page
use page

type Todo:
    id: number
    words: text
    done: bool = false

# What was saved last visit, if anything: they come back as Todos. From
# then on they're saved whenever they change.
var todos = page.load("todos", [])
page.keep("todos", fn() = todos)

fn add(words):
    todos.add(Todo(1 + max(map(todos, fn(t) = t.id) + [0]), words))

fn tick(todo):
    todo.done = not todo.done

fn clear_done():
    todos = filter(todos, fn(t) = not t.done)

# The filter is part of the address: #/active, #/done, or everything.
fn showing(todo) = page.route() == "/" or todo.done == (page.route() == "/done")

fn item(todo):
    return page.row([
        page.checkbox(todo.done, fn(d) = tick(todo), todo.words),
        page.button("×", fn() = todos.remove(todo)) <look: subtle>,
    ]) <align: start> |> page.with_key(todo.id)

fn view():
    let left = filter(todos, fn(t) = not t.done).length
    return page.column([
        page.heading("To do") <color: "accent">,
        page.entry("What needs doing?", add),
        page.column(map(filter(todos, showing), item)) <gap: small>,
        page.row([
            page.muted("{left} left"),
            page.link("All", "/"),
            page.link("Active", "/active"),
            page.link("Done", "/done"),
            page.when(left < todos.length, page.button("Clear done", clear_done) <look: subtle>),
        ]),
    ]) <width: narrow, pad: large>

page.show(view) <title: "To do">
page.focus("input[name=words]")
```

A few things to notice:

- **One box and a button.** `page.entry("What needs doing?", add)` is a
  small form. It calls `add` with what was typed, without the spaces
  around it, when Add is clicked or Enter pressed, and empties the box. An
  empty box doesn't call it.
- **Remembering.** `page.load` gets back what was saved on the last visit,
  and `page.keep("todos", fn() = todos)` saves the list whenever it has
  changed, so nothing else in the program has to think about saving. A
  record comes back as the same type it was saved as, so `todos` holds
  `Todo`s again.
- **Functions that need a value.** The checkbox's `on_change` is called
  with `true` or `false`, but `tick` needs to know *which* to-do.
  `fn(d) = tick(todo)` is a small function that remembers `todo`
  (Chapter 4's closures).
- **Keys.** `page.with_key(todo.id)` tells the items apart when the list
  changes, so removing the first one doesn't leave the second showing the
  first one's tick. It takes a piece and gives back a changed copy, so it
  reads left to right after `|>`.
- **Pages within the app.** `page.link("Done", "/done")` changes the end of
  the address to `#/done`, `page.route()` gives back `"/done"`, and the
  page is drawn again. The browser's back button works too.

This is `examples/todos.rv` in the page package's repository, next to
`gallery.rv`, which shows every piece `page` has.

## Boxes and forms

`page.edit` ties a box to a dictionary of yours, by a key. There's no
function to write: typing changes the dictionary, and the page follows.

```rove check needs=page
use page

let TOWNS = ["Agra", "Delhi", "Goa", "Pune"]
var find = {"words": "", "short": false}

fn fits(town):
    if find["short"] and town.length > 4:
        return false
    return town.lower().contains(find["words"].lower())

fn view() = [
    page.edit(find, "words") <hint: "Search">,
    page.edit(find, "short", "Only short names"),
    page.bullets(filter(TOWNS, fits)),
]

page.show(view)
```

What's in the dictionary decides the kind of box: text gets a box to type
in, `true` or `false` a box to tick, and a number a box for numbers.

When several boxes are sent together, use a form. Its function gets a
dictionary with a value for each `page.field`. If something is wrong,
give back an `err`: the form shows the words, and keeps what was typed.

```rove check needs=page
use page

var joined = ""

fn join_up(fields):
    if not fields["email"].contains("@"):
        return err("That email needs an @")
    joined = fields["email"]

fn view():
    if joined != "":
        return page.heading("Welcome, {joined}!")
    return page.form([
        page.field("email", "Email"),
        page.button("Join"),
    ], join_up)

page.show(view)
```

For everything in between there's `page.text_box(value, on_change)`,
which shows a value and calls your function on every key.

## Talking to a server

Asking a server for something takes time, and the page mustn't freeze
while it waits. So `wire.ask` returns at once, with an *answer* that fills
in when the server has sent it. It's a package too: `rove add wire`.

```rove check needs=page,wire
use page
use wire

var messages = wire.ask("/api/messages")

fn add(words):
    wire.post("/api/messages", {"words": words}, messages)

fn view() = [
    page.heading("Messages"),
    wire.show(messages, fn(list) = page.bullets(map(list, fn(m) = m["words"]))),
    page.entry("Say something", add),
]

page.show(view)
```

`wire.show` says "Loading..." until the answer is there, then shows what
your function makes of it. If the server says no, like `404 Not Found`, or
can't be reached, it says that instead. `wire.post(address, data, messages)`
sends a dictionary as JSON and puts what comes back in the same answer.
`wire.again(messages)` asks again, to see what's new. JSON arrives as
lists and dictionaries.

To do something else with an answer, give a function in its place. It's
called with `ok(data)` or `err(why)`, the same results as Chapter 10:
`wire.get("/api/messages", got)`. `wire.put`, `wire.delete` and
`wire.send` cover the rest.

With a harbor server from Chapter 17, both ends are Rove: the dictionary
a route gives back is the dictionary the page gets. The guestbook in the
wire package's `examples/guestbook` is both halves, the server in
`server.rv` and the page in `client.rv`:

```console
$ rove add page
$ rove add wire
$ rove add harbor
$ rove build client.rv --web -o site
$ rove run server.rv
```

`server.rv` serves the `site` folder with `"/": "site"`, next to its
`/api/messages` routes.

### One file for both ends

The page and the server often need the same things: which fields a message
has, or how long a title may be. Put those in a file that both `use`, and
write `server fn` for what only the server does:

```rove
let limit = 12

fn title_ok(title) = title.length <= limit

var saved = []

server fn save(title):
    if not title_ok(title):
        return err("Keep it under {limit + 1} letters.")
    saved.add(title)
    return ok(saved.length)

print(save("Milk"))
print(save("A very long title"))
```

```output
ok(1)
err("Keep it under 13 letters.")
```

On the server, `save` is a function like any other. A page built with
`--web` can use `title_ok`, but gets none of the code of `save`, nor of
what only the server's functions use, like a password or
`let db = cellar.open("notes.db")`. If the page's own code calls `save`,
the build stops and says where. To save from the page, give `save` an
address on the server, and ask for that with `wire.post`.

## Time, keys and drawing

```rove ignore
page.after(2, hide_message)        # once, in 2 seconds
page.every(1, tick)                # every second
page.every_frame(step)             # before each frame, about 60 a second: step(seconds)
page.on_key(key)                   # keys pressed anywhere but in a box
page.draw("board", [["clear"], ["fill", "tomato"], ["circle", x, y, 10]])
```

Each timer gives back a number for `page.cancel`. With a
`page.canvas("board", 480, 320)` in the view, that's enough for small
games: the page package's `examples/bounce.rv` is one, in 60 lines.

## Ready-made pieces

Four more packages save writing the same things in every app. `kit` has
pieces most apps need, like tabs, dialogs and toasts. `shape` checks what
a form or a server sent. `markdown` turns what people write into HTML,
and `chart` draws numbers.

```console
$ rove add kit
$ rove add shape
$ rove add markdown
$ rove add chart
```

Like everything in `page`, they show what your variables say. Here's a
sign-up form that checks what's typed, asks before saving, and says when
it's done:

```rove check needs=page,kit,shape
use page
use kit
use shape

let SIGNUP = shape.dict({
    "name": shape.string() |> shape.filled(),
    "email": shape.email(),
    "age": shape.numeric() <whole: yes> |> shape.between(13, 120),
})

var problems = []
var waiting = {}
var asking = false

fn sent(fields):
    match shape.form(fields, SIGNUP):
        ok(clean) =>
            problems = []
            waiting = clean
            asking = true
        err(why) => problems = why

fn confirm():
    asking = false
    kit.toast("Welcome, {waiting["name"]}!") <look: good>

fn close():
    asking = false

fn view():
    return page.column([
        kit.problems(problems) <title: "Please check these:">,
        page.form([
            page.field("name", "Name"),
            page.field("email", "Email"),
            page.field("age", "Age"),
            page.button("Sign up") <look: primary>,
        ], sent),
        kit.dialog(asking, "Sign up?", [
            page.button("Yes", confirm) <look: primary>,
        ], close),
        kit.toasts(),
    ])

page.show(view)
```

`shape.form` reads a form's text the way you'd expect: `"31"` counts as
a number, and an empty box as missing. When something's wrong, each
problem says where and what, like `age: should be from 13 to 120, but
it's 9`, ready to show. A shape works anywhere, so a harbor server can
check the same data again with the same `SIGNUP`.

`markdown.html(text)` gives back HTML, and `page.html` shows it. Any HTML
in the text is shown as text rather than run, so it's safe for what
visitors write. `chart.bar(values, labels)`, `chart.line`, `chart.pie` and
`chart.spark` give back SVG pictures for `page.html` too:

```rove ignore
page.html(markdown.html(note))
page.html(chart.bar([12, 19, 7], ["Jan", "Feb", "Mar"]) <title: "Sales">)
```

The kit package's `examples/showcase.rv` uses all four together: a
dashboard, notes in Markdown, and this sign-up form.

## Using JavaScript

Sometimes the thing you need is already written in JavaScript: a chart
library, a date picker, the browser's own clipboard. The `js` library
reaches all of it.

```rove check
use js

let language = js.get("navigator.language")
let biggest = js.call("Math.max", [3, 9, 4])
let today = js.new("Date", [])
print(js.method(today, "toDateString", []))
js.set("document.title", "Hello from Rove")
```

Values are copied across as JSON. What can't be copied, like that `Date`,
comes back as a *handle* to pass to `js.method` and the others. Rove
functions can be given to JavaScript, which calls them like its own.

Any npm package loads by its name, from esm.sh:

```rove check
use js

fn loaded(result):
    match result:
        ok(confetti) => js.call(confetti, [])
        err(why) => print("No confetti today: {why}")

js.load("canvas-confetti", loaded)
```

A package that is mostly one function, like this one, is called as it
is: `js.call(confetti, [])`. A package with many functions is used with
`js.method(library, "name", [...])`. You don't need to know how the
package was written in JavaScript; Rove finds the function either way.

When JavaScript throws an error, the Rove program stops with its message
like any other stop, so `attempt` catches it.

## When something goes wrong

Make a mistake on purpose: in the counter, change `count += 1` to
`count += [1][count]`, and save. The first click works; the second asks
for position 1 of a list with one item, and the bottom of the page shows:

```text
Stopped: there's no item at position 1. It has 1 item, at position 0.
  --> counter.rv, line 6
   |
 6 |     count += [1][count]
   |                 ^

  Fix: positions start at 0, so the only item is at 0.
```

It's the same report `rove run` prints. The app keeps going: Reset still
works, so one broken button doesn't take down the page. Misspell `count`
instead, and the report Rove gives before running shows on the page in
place of the app, until you fix it and save.

`print` still works: what it prints goes to the browser's console (and
into the page, for a program that doesn't call `page.show`).

## Putting it online

```console
$ rove build todos.rv --web
Built todos-web (114 KB of JavaScript)
```

`todos-web/` holds four files: `index.html`, `todos.js`,
`todos.js.map` and `rove-web.js`. The `.map` file is a source map: with
it, the browser's developer tools show `todos.rv` and its lines in an
error's stack, and can stop the app on a line of Rove. The app works
without it, so leave it out if you'd rather not publish your code. The
`test` blocks in your app and its packages stay out of the build, so
write as many as you like: they don't make the page bigger. Any web host serves them as they are: GitHub Pages,
Netlify, your own harbor app. For your own page around the app, put
`todos.html` next to `todos.rv`, with a `<div id="app">` where the app
goes.

## What a browser can't do

A program in a browser is boxed in, for the safety of whoever opens the
page. There are no files (keep things with `page.save`), no other
programs, no `net` and no `input()`. `use c` can't run there either:
`js` is the way out. Recursion goes about 8,000 calls deep instead of
100,000. Each of these stops with a report that says so, rather than
doing something strange.

## Faster, with WebAssembly

For an app that does heavy work in the page (big tables, simulations,
image work), `--wasm` builds the program as WebAssembly instead, which
runs at the speed of compiled code:

```console
$ rove build todos.rv --web --wasm
Built todos-web (585 KB of WebAssembly)
```

Nothing else about the app changes. This build goes through C, so it
needs clang and lld: on Ubuntu, `sudo apt install clang lld`; on macOS,
`brew install llvm lld` and set `ROVE_WEB_CC` to that clang. The first
such build downloads the C library WebAssembly needs (about 65 MB) into
`~/.rove`. `rove web app.rv --wasm` tries it the same way.

## Summary

- `rove web app.rv` tries an app in the browser and reloads on save;
  `rove build app.rv --web` makes a folder for any web host. Nothing
  needs installing beyond Rove; `--wasm` (which needs clang) is only for
  speed.
- `page.show(view)`: describe the page from your variables, and change
  the variables. The page is drawn again after everything your code does.
- Pieces like `page.button(...) <look: primary>` are plain values; `map`,
  `if`, pipelines and settings tags build pages from them.
- The same pieces can come from a server as finished HTML, with
  `page.reply` (Chapter 17).
- `wire.ask` gets data from a server, and `wire.show` shows it, or what
  went wrong.
- `server fn` keeps a function, and what only it uses, out of the page, so
  a server and its page can share a file.
- `kit`, `shape`, `markdown` and `chart` are ready-made pieces, checks,
  text and pictures for apps.
- `js` is built in, and reaches any JavaScript and any npm package.
- Everything but `js` is a package: `rove add page`, and so on.

The next chapter looks ahead, at what Rove doesn't have yet.
