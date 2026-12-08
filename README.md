# Rove

Rove reads like Python and runs like C. Everything works with sensible
defaults; when you need more control, you change one setting on one thing,
right where you use it, with a settings tag:

```
let scores = [88, 42, 97, 65]
sort(scores) <order: high_first, method: merge>
print("Top score: {scores[0]}, average {average(scores) <digits: 1>}")
```

This repository is the Rove compiler, written in Rust. It turns a `.rv` file
into C, then into a real program with your C compiler (clang or gcc).

## Try it

You need Rust (`cargo`) and a C compiler (`cc`, `clang` or `gcc`).

```
cargo build --release
./target/release/rove run examples/hello.rv
./target/release/rove test examples
```

| Command | What it does |
| --- | --- |
| `rove run app.rv` | compiles and runs (the build is cached, so the second run starts instantly) |
| `rove build app.rv` | makes a fully optimised program file you can share |
| `rove test [folder]` | runs every `.rv` that has a `.out` next to it and compares the output |
| `rove check app.rv` | looks for mistakes without running anything |
| `rove settings sort` | lists every setting `sort` has, with its choices and default |
| `rove c app.rv` | shows the C code Rove makes |

## How it works

```
 app.rv ─► reader ─► checker ─► settings ─► translator ─► C compiler ─► program
            tree     mistakes    each call's    C code       (clang/gcc)
                     before      full settings  + runtime
                     running
```

| Folder | What it is |
| --- | --- |
| [`reader/`](reader/) | text to syntax tree, with beginner-friendly errors |
| [`checker/`](checker/) | catches mistakes before anything runs: unknown names, setting typos, changing a `let`, wrong number of values, sure type errors |
| [`settings/`](settings/) | works out every call's settings: tag, then `using` block, then `using` line, then default |
| [`translator/`](translator/) | writes the C program |
| [`library/`](library/) | the built-ins: their settings (in Rust) and the C runtime that runs them |
| [`tools/`](tools/) | the `rove` command |
| [`examples/`](examples/) | example programs, each with the exact output it must print |
| [`docs/`](docs/) | the [language design](docs/design.md) and [how the compiler works](docs/compiler.md) |

## What works today

`let`/`var`, numbers (whole numbers that never silently overflow, and
decimals), text with `{slots}`, lists, `if`/`else if`/`else`, `for` over
lists, ranges and text, `while`, `break`/`continue`, functions with default
values and their own settings, functions with no name that capture the
values around them, pipelines (`|>`), settings tags on calls and in text, and
`using` for a block or the rest of a file.

Built-ins: `print`, `sort`, `average`, `sum`, `min`, `max`, `round`,
`filter`, `map`, `take`, `join`, `text`, `number`, `input`, plus `.length`,
`.add()`, `.contains()`, `.upper()` and `.lower()`.

Not yet (see the design doc): `match`, `type`, maybe-values (`?`), errors as
values (`!`), named sections, `set`, `spawn`/`await`, `test` blocks, imports,
and the `owned`/`manual` choices of the `memory` setting. Memory is cleaned
up automatically by a garbage collector.
