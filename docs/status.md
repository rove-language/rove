# Status: what's built and what's coming

Rove compiles to C and runs on **Linux and macOS**. This page is the one
place that says which parts of the design are built today.

## Built today

| Area | What works |
| --- | --- |
| Basics | `let`/`var`, numbers (64-bit whole numbers that never silently overflow, and decimals), text with `{slots}`, `true`/`false`/`nothing`, lists, dictionaries |
| Control | `if`/`else if`/`else`, `for` over lists, ranges, text and dictionaries, `while`, `break`, `continue` |
| Functions | defaults, functions without names, closures, recursion, functions as values, functions' own settings |
| Settings | tags on calls and in text slots, `using` blocks, `using` lines, `using ... in <section>` |
| Data | `type` records with field kinds and defaults; `match` with values, ranges, `\|`, names, `if`, lists, records, `ok`/`err` |
| Organizing | pipelines (`\|>`), named sections, `use` for libraries and your own files, packages with `rove add` |
| Safety | errors as values (`ok`, `err`, `?`, `attempt`), checks before running (every mistake at once, and a failure nobody looks at is one), clear stop reports |
| Tasks | `spawn`, `await` and `await first`: several things that wait, like web pages and programs, at the same time |
| Testing | `test` blocks with `expect`, `pretend` to stand in for files, the clock or the network, tests `for any` values, proved for whole numbers when they can be, `needs` and `promises` lines tried with made-up values, `.out` output tests, `rove test` |
| C | `use c` and `c fn` |
| Libraries | math, files, time, random, json, system, net, process, cli, compare, http, js |
| Packages | each in its own folder, added with `rove add`: harbor (web), cellar (SQLite), clockwork (jobs that run by themselves), page, wire, kit, motion, shape, markdown, chart (browser apps), tensor and llm (AI), robot, robot_sim |
| Browser | programs built as WebAssembly (`rove build --web`, `rove web`), and any JavaScript and npm package through `js` |
| Tools | `rove new`, `run`, `build` (`--static`, `--target`, `--web`), `web`, `check`, `test`, `time`, `settings`, `c`, `add` |

## Coming later

These are in the [design](glossary.md) but not built yet. Code
using them won't run today.

| Planned | What it is |
| --- | --- |
| More for tasks | channels, a limit on how many run at once, and `<parallel: yes>` loops that use every processor core |
| Windows | the `rove` tool and the programs it builds, on Windows (use WSL until then) |
| Package registry | publishing packages and adding them by name from the web |
| `T!` types | saying that a call may fail, checked before running (`text or nothing` already says a value may be missing) |
| Type annotations on `let` | `let price: number = 9.99` |
| `memory` setting | `owned` (freed by its one owner) and `manual` (freed by you); today memory is garbage collected |
| More settings | on lists (`growth`, `size`, `keep_last`), numbers (`size`, `overflow`), loops (`bounds`, `simd`), types (`layout`); live settings with `set` |
| `set` | a collection of unique values |
| `import c` / `import python` | reading C headers directly, and using Python libraries |
| More tools | `rove new`, `rove fmt`, `rove fix`, a `rove` playground, editor support |
