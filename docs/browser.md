# Rove in the browser

A Rove program can run inside a web page, in place of JavaScript or
TypeScript. It's the same language as everywhere else: the same checks
before it runs, and the same clear reports when something goes wrong.
Rove turns it into JavaScript, the way it turns a program into C on a
computer, so nothing else needs installing.

```console
$ rove web app.rv
Serving app.rv at http://localhost:8000
  It builds again, and the page reloads, when you save. Ctrl+C to stop.

$ rove build app.rv --web
Built app-web (29 KB of JavaScript)
```

The pieces:

| Piece | Where | What it does |
| --- | --- | --- |
| `rove build --web` | the `rove` command | a folder with the page, the program and `rove-web.js`, for any web host |
| `rove web` | the `rove` command | builds, serves on this computer, and builds again when you save |
| `js` | built in | any JavaScript: the browser's own objects, and npm packages |
| `page`, `wire` and more | packages | whole apps, servers and pieces of pages, added with `rove add` |

## 1. A first program

What a program prints shows on the page, so any program runs in a
browser:

```
print("Hello from the browser")
```

The `js` library reaches everything a page can do. Rove functions can be
given to JavaScript, which calls them like its own, so a button can run
Rove code ([examples/web/clicks.rv](../examples/web/clicks.rv)):

```
use js

var count = 0

let doc = js.get("document")
let heading = js.method(doc, "createElement", ["h1"])
let button = js.method(doc, "createElement", ["button"])

fn add():
    count += 1
    js.set([heading, "textContent"], "Clicks: {count}")

js.set([button, "textContent"], "Add one")
js.method(button, "addEventListener", ["click", add])
js.method(js.method(doc, "querySelector", ["#app"]), "append", [heading, button])
```

A package that calls C can work in a page too, if it brings the same
functions in JavaScript ([examples/calling_c_and_js](../examples/calling_c_and_js/main.rv)):

```
use c "sizes.h" <link: m, web: "sizes.js">
c fn sz_corner(width: double, height: double) -> double as corner
```

A computer calls the C in `sizes.h`; a page calls `sz_corner` in `sizes.js`,
a plain file of functions that needs no exports. Pointers stay on the
computer: a function that takes or gives one can't be used in a page.

## 2. Whole apps: packages

Writing the page by hand like that gets long. Rove's web packages do it
for you, each in its own folder:

| Package | For |
| --- | --- |
| [page](https://github.com/rove-language/rove/tree/main/packages/page) | apps built from plain values: a `view` function describes the page, and the page follows your variables |
| [wire](https://github.com/rove-language/rove/tree/main/packages/wire) | asking servers for data, and WebSockets |
| [kit](https://github.com/rove-language/rove/tree/main/packages/kit) | tabs, dialogs, toasts, page numbers and more, for page apps |
| [motion](https://github.com/rove-language/rove/tree/main/packages/motion) | animation for page apps: tweens, springs, reveals and turning in 3D |
| [shape](https://github.com/rove-language/rove/tree/main/packages/shape) | checking data from forms and servers, with clear messages |
| [markdown](https://github.com/rove-language/rove/tree/main/packages/markdown) | turning Markdown into HTML, safely |
| [chart](https://github.com/rove-language/rove/tree/main/packages/chart) | bar, line, pie and spark charts, as SVG |
| [harbor](https://github.com/rove-language/rove/tree/main/packages/harbor) | the server side: routes, pages, forms and sessions |

```console
$ rove add page
$ rove web counter.rv
```

```
use page

var count = 0

fn add():
    count += 1

fn view() = [
    page.heading("Clicks: {count}"),
    page.button("Add one", add) <look: primary>,
]

page.show(view)
```

## 3. JavaScript, when you want it

```
use js

let language = js.get("navigator.language")
let biggest = js.call("Math.max", [3, 9, 4])
let today = js.new("Date", [])
print(js.method(today, "toDateString", []))
js.set("document.title", "Hello")
```

Values are copied across as JSON. Things that can't be copied, like a
`Date`, a canvas or a whole library, come back as *handles*, to pass to
`js.method`, `js.get([handle, "width"])` and the rest.

Any npm package can be loaded by name (it comes from esm.sh), or any
module by its address:

```
fn loaded(result):
    match result:
        ok(confetti) => js.call(confetti, [])
        err(why) => print(why)

js.load("canvas-confetti", loaded)
```

A module whose main thing is one function (its default export, like
canvas-confetti) is called with `js.call(module, [...])`; its other
functions with `js.method(module, "name", [...])`.

And for the odd line that's simplest in JavaScript, `js.run` runs it,
with the values you pass as `values`:

```
js.run("return values.map(w => w.toUpperCase())", ["a", "b"])
```

When JavaScript throws an error, the Rove program stops with its message
like any other stop, so `attempt` catches it.
[examples/web/from_js.rv](../examples/web/from_js.rv) has each of these.

## 4. When something goes wrong

A mistake Rove finds before running, like a misspelled name, is shown
on the page while `rove web` is serving, the same report the terminal
shows, and the page reloads once it's fixed.

A stop while running, like a list position that isn't there, shows its
report at the bottom of the page, pointing at the line. The program keeps
going: one broken button doesn't take the page down. What `print` shows
goes to the browser's console, and also into an element with id
`rove-output` if the page has one (the page `rove build --web` makes
does).

## 5. Putting it online

`rove build app.rv --web` makes `app-web/`, holding `index.html`,
`app.js`, `app.js.map` and `rove-web.js`. The `.map` file is a source
map, so a browser's developer tools show the .rv file and its lines in a
stack and can stop on a line of Rove; the page works without it. Any
static host serves it as it is: GitHub
Pages, Netlify, a harbor app, or any web server. For your own page around
the program, put `app.html` next to `app.rv`, with a `<div id="app">`
where it goes.

## How it works

`rove build --web` turns the program into JavaScript: the runtime in
`library/runtime/rove.js` (the C runtime, rove.c, written again with the
same messages) followed by the program, translated by the translator's
`js.rs` the way `lib.rs` translates it into C. Only the parts of the
runtime the program uses go in (`js_trim.rs`): a piece of the runtime
stays if the program names it, or a piece that stays does, so "hello"
is about 29 KB of JavaScript instead of 153 KB. What stays is made
smaller (`js_small.rs`): comments and spaces go, and names keep their
spelling, so a report still makes sense. The same goes for the
program's libraries and packages: a top-level function stays only if
code that stays names it, and the copy of a library's source kept for
error reports keeps only the lines a report can point at (the others
are left empty, so line numbers don't change). `test` blocks are left
out of a build for a page, which can never run them, so a function only
tests call goes too (`Tests::LeaveOut`; a WebAssembly build does the
same). `rove js`, and so `rove test --js`, keeps them. `rove run --js app.rv`
runs that JavaScript with node, and `rove test --js` runs every test
that way, which is how the two are kept the same.

For the source map, js.rs puts a note of the .rv file, line and column
before the code of each statement and function. The notes are taken out
before the JavaScript is given back, so the code is the same as without
them, and where they were becomes the map (`translate_all_js_mapped`).
Only `rove build --web` and `rove web` write the map.

`library/web/rove-web.js` loads the program and answers its requests,
including the ones the page and wire packages make. Rove and the page
pass values as JSON; a Rove function given to the page is kept by number
until the page lets it go.

`--wasm` builds WebAssembly instead (`app.wasm`): the program's C,
compiled with clang and the WASI C library. The first such build
downloads the library (about 65 MB, into `~/.rove`); clang and lld must
be installed (`sudo apt install clang lld`, or on macOS
`brew install llvm lld` with `ROVE_WEB_CC` set to that clang).
`ROVE_WASI_SYSROOT` points at a library you already have. rove-web.js
runs either kind the same way.

What's different from a program on a computer:

- No files, no other programs, no `net` and no `input()`: the browser
  doesn't allow them. Using one stops with a report that says so.
- `use c` and `c fn` can't run in a browser; use `js` instead.
- A `server fn` stays out of the page, with all that only the server's
  functions use (values at the top of a file, tests, and C too). Their
  lines are empty in the page's source map and reports. Calling one from
  the page's own code is a mistake when it's built. The code is
  `tools/src/page_part.rs`.
- Recursion goes as deep as the browser allows (usually some thousands
  of calls) rather than 100,000; under node it's the same as C.
- Whole numbers are the same 64-bit numbers inside Rove, but ones past
  about 9 quadrillion lose precision on the way to JavaScript code
  (JavaScript's own numbers can't hold them).

To check the browser side after changing it:

```console
$ rove test --js examples                 # every example prints the same as JavaScript
$ node library/web/tests/same_output.js   # ... and in a page, as JavaScript and as WebAssembly
$ node library/web/tests/in_browser.js    # the web examples, clicked through in Chromium
```
