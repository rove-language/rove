# Apps in the browser

A Rove program can run in a web page, in place of JavaScript or
TypeScript. [`js`](../library/js.md), built in, reaches any JavaScript.
The [`page`](../packages/page.md) package draws the page and
[`wire`](../packages/wire.md) talks to servers; [`kit`](../packages/kit.md),
[`shape`](../packages/shape.md), [`markdown`](../packages/markdown.md) and
[`chart`](../packages/chart.md) add ready-made pieces. Add each with
`rove add`, like `rove add page`.

## `rove web`

```console
$ rove web todos.rv
Serving todos.rv at http://localhost:8000
  It builds again, and the page reloads, when you save. Ctrl+C to stop.
```

builds the program for the browser and serves it on this computer.
Saving any `.rv` or `.html` file in its folder builds it again and
reloads the page. A mistake found while building is shown on the page;
a stop while running shows its report at the bottom of the page, and the
app keeps going. Files next to the program, like pictures and CSS, are
served too. `--port N` picks the port (the next free one is used if
it's taken).

## `rove build --web`

```console
$ rove build todos.rv --web
Built todos-web (114 KB of JavaScript)
```

makes a folder for any web host (`-o FOLDER` names it):

```text
todos-web/
  index.html     the page
  todos.js       the program, as JavaScript
  todos.js.map   its source map: leads the browser back to your .rv lines
  rove-web.js    loads it, and draws what page describes
```

The source map is for the browser's developer tools: an error's stack,
and the Sources panel, show `todos.rv` and its line numbers instead of
the JavaScript, and you can stop the program on a line of Rove. Leave
the `.map` file out when you put the folder online if you'd rather not
publish the Rove code; the app works the same without it.

`test` blocks are left out, the app's own and its packages', along with
every function only they call. A page can't run them, so they'd only
make it slower to load. `rove test --js app.rv` runs them as JavaScript,
with node.

For your own page around the app, put `todos.html` next to `todos.rv`.
The program goes in its `<div id="app">`, or wherever
`page.show(view) <at: "#main">` says.

## What it needs

Nothing beyond Rove itself: the program becomes JavaScript, which every
browser runs.

## Faster, with `--wasm`

`rove build app.rv --web --wasm` (and `rove web app.rv --wasm`) makes
the program WebAssembly instead (`app.wasm`), for apps that do heavy
work in the page. Only this build needs more tools: clang and lld, which
turn the program's C into WebAssembly. On Ubuntu or Debian
`sudo apt install clang lld`; on macOS `brew install llvm lld`, then set
`ROVE_WEB_CC` to `$(brew --prefix llvm)/bin/clang` (Apple's clang can't
make WebAssembly). The first such build also downloads the WebAssembly C
library (about 65 MB) into `~/.rove`; set `ROVE_WASI_SYSROOT` to use one
you already have.

## What's different in a browser

- There are no files, other programs, `net` or `input()`. Use
  `page.save`/`page.load` to keep things, and `wire` for servers.
- `use c` can't run in a browser; use `js` instead.
- A [`server fn`](../reference/functions.md#functions-for-the-server) isn't
  in the page at all, so a server and its page can share a file.
- Recursion goes about 8,000 calls deep.
- Whole numbers past about 9 quadrillion lose precision on their way to
  JavaScript.
