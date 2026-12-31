# `js`: JavaScript, from a program in the browser

For programs built for the web (`rove build app.rv --web`, or tried with
`rove web app.rv`): the browser's own objects, like `document`, `Math`
and `Date`, and any JavaScript library, npm packages included. The
[`page`](../packages/page.md) and [`wire`](../packages/wire.md) packages are built on it.

```rove
use js
```

Values are copied across as JSON: numbers, text, `true`/`false`,
`nothing` (JavaScript's `null` and `undefined`), lists and dictionaries.
What can't be copied, like a `Date`, a canvas or a whole library, comes
back as a *handle*: a dictionary like `{"$js": 3}` to pass back to
`js.method`, `js.get` and the rest. A Rove function given to JavaScript
becomes a JavaScript function that calls it.

A *path* says what to reach: text like `"document.title"` or
`"Math.max"`, read from the page's global names, or a handle, or a list
that starts with a handle, like `[canvas, "width"]`.

When JavaScript throws an error, the program stops with its message,
like any other stop: `attempt(...)` turns it into `err(why)`.

Outside a browser (`rove run`), each of these stops with a report saying
to build for the web, except `js.in_browser`, which gives back `false`.

## Contents

### `js.call(path, values)`

Call a JavaScript function with a list of values, and give back what it
returns: `js.call("Math.max", [3, 9])` is `9`.

### `js.method(object, name, values)`

Call a method on a handle or a path:
`js.method(today, "toDateString", [])`.

### `js.get(path)`

Read a value: `js.get("navigator.language")`, `js.get([canvas, "width"])`.

### `js.set(path, value)`

Change a value: `js.set("document.title", "Hello")`.

### `js.new(path, values)`

Make a new object, like JavaScript's `new`, and give back its handle:
`js.new("Date", [])`, `js.new("Intl.NumberFormat", ["en-IN", {"style": "currency", "currency": "INR"}])`.

### `js.run(code, values)`

Run a few lines of JavaScript, which see the list of values as `values`,
and give back what they `return`:
`js.run("return values.map(w => w.toUpperCase())", ["a", "b"])`.

### `js.load(name, then)`

Load a JavaScript module, and call `then(ok(handle))` once it's ready, or
`then(err(why))`. `name` is an npm package's name, like
`"canvas-confetti"` (loaded from esm.sh), or a module's address, like
`"./chart.mjs"` or `"https://..."`.

```rove check
use js

fn loaded(result):
    match result:
        ok(confetti) => js.call(confetti, [])
        err(why) => print(why)

js.load("canvas-confetti", loaded)
```

A module whose main thing is one function (its default export, like
canvas-confetti) is called with `js.call(module, [...])`; its other
functions with `js.method(module, "name", [...])`.

### `js.free(object)`

Let go of a handle once it's not needed, so JavaScript can throw the
object away.

### `js.in_browser()`

`true` when the program is running in a web browser.
