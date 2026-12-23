# Rove

Rove reads like Python and runs like C. Everything works with sensible
defaults; when you need more control, you change one setting on one thing,
right where you use it, with a settings tag:

```
var scores = [88, 42, 97, 65]
sort(scores) <order: high_first, method: merge>
print("Top score: {scores[0]}, average {average(scores) <digits: 1>}")
```

This repository is the Rove compiler, written in Rust. It turns a `.rv` file
into C, then into a real program with your C compiler (clang or gcc).

## Try it

Every Rove file ends in `.rv` or `.rove` (they mean the same):
programs, libraries and packages alike. The tools refuse any other name,
so it's always clear which files are Rove. `use helper` finds
`helper.rv` or `helper.rove`.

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
| `rove test [folder or file] [filter]` | runs every `test` block, and every `.rv` that has a `.out` next to it (a filter like `adding` or `'<section>'` picks tests) |
| `rove check app.rv` | looks for mistakes without running anything |
| `rove settings sort` | lists every setting `sort` has, with its choices and default |
| `rove c app.rv` | shows the C code Rove makes |
| `rove time app.rv` | runs it, then shows how long each named section took |
| `rove add robot` | adds a package to this project (`rove add` on its own lists them) |

`rove build app.rv --static` makes one program file with everything it
needs inside, to copy to computers without Rove. `--target
aarch64-linux-musl` (or any other kind of computer) builds for another
computer, using `zig cc` or the compiler in `ROVE_CC`.

## Libraries and packages

Rove is a general-purpose language. Like Python, the language stays small and
special areas come from libraries. `use` brings one in:

```
use math
use robot

var steer = robot.pid(2.0, 0.1, 0.4)
let turn = robot.update(steer, robot.turn_to(90, 135), 0.1)
print("{math.sqrt(2) <digits: 3>}, turn {turn <digits: 1>}")
```

- **Built-in libraries** need nothing installed:
  - `math`: `sqrt`, `sin`, `atan2`, `hypot`, `clamp`, `pi` and more
  - `files`: `read`, `lines`, `write`, `append`, `exists`, `delete`, `list`,
    `is_folder`, `make_folder`, `copy`, `move`, `delete_folder`, `size`,
    `modified`, `temp_folder`, `wait_for_change` (a simple file watcher)
  - `time`: `now` (seconds since the program started), `sleep`, `seconds`
  - `random`: `number`, `whole`, `pick`, `shuffle`, `seed`, and `token`
    for secrets like session ids

  - `json`: `parse` JSON text into dictionaries and lists, `text` and
    `pretty` to write any value (records too) as JSON
  - `system`: `run` another program, `run_all` for several at once, `args`,
    `env`, `exit`, `is_terminal`
  - `net`: connections over the network (TCP): `listen`, `accept`,
    `connect`, `send`, `send_file`, `receive`, `ready` (wait for any of
    several), `close`, `port`, `peer`
- **The standard library written in Rove**, built into the `rove` command
  so there's nothing to install, and [readable](library/std/) like any other
  Rove code:
  - `process`: `run(command, input, seconds, options)` gives back what it
    printed, its errors, its exit code, how long it took, its peak memory,
    how much input it read and, if it timed out, whether it was waiting
    for input or still busy. Options pick its folder, environment and
    memory limit. `run_all` runs several at once; `summary` says in one
    sentence how a run ended; `output`, `succeeds`
  - `cli`: colors and styles (`paint("Done", "bold green")`, named colors,
    `#ff8800`, 256-color numbers, backgrounds), markup
    (`show("[bold red]Error:[/] missing file")`), `success`/`failure` lines
    with ✓ and ✗, `table`, `box`, `rule`, `progress`, live `status` lines
    with a `spinner`, `args`. Colors show only
    in a terminal, and respect `NO_COLOR`.
  - `compare`: `check(name, expected, actual)` prints ✓, or ✗ with the lines
    that differ and why; `explain` gives the reasons in plain words (a
    missing new line at the end, Windows line endings, spaces at the end,
    tabs, case); `first_difference` gives the line, column and a ^ pointer;
    `visible` shows tabs, `\r` and other invisible characters; `diff` and
    `differences` for your own reports

  - `http`: the language of the web. `get`, `post`, `get_json` and
    `post_json` fetch from other servers (`https://` through the curl
    program); `read_request`, `write_response` and `response_head` for
    servers (and `parse_request`, for reading many at once); `encode`, `decode`, `parse_query`, `make_query`, `parse_url`
    and `status_text`

  `rove settings files` (or any library's name) lists what it has.
  [examples/checker.rv](examples/checker.rv) builds a small program checker
  from `process`, `compare` and `cli`.
- **Your own files**: `use shapes` reads `shapes.rv` next to your program.
  Everything at its top level is `shapes.name`.
- **Packages**: `rove add robot` copies a package into `rove_packages/robot/`
  (`--update` replaces an existing copy)
  in your project; `rove add ../my_lib` adds one from a folder. Rove looks for
  `rove_packages` in your program's folder and every folder above it, then in
  the folders listed in `$ROVE_PATH`.

Four packages come with Rove:

- [`robot`](packages/robot/robot.rv): building blocks for robot programs,
  not a ready-made robot. Vectors and angles, a PID controller, shaping
  (`deadband`, `ramp`, `map_range`), sensor smoothing (`smoother`, moving
  average and median windows), timing (`timer`, `every` for a fixed-rate
  control loop) and paths (`path_length`, `point_along`, `route` and
  `next_goal`). [Its example](packages/robot/examples/altitude.rv) builds a
  drone's height controller from them.
- [`robot_sim`](packages/robot_sim/robot_sim.rv): a simulated 2D robot built
  on `robot`, to try control code without hardware. It drives to waypoints,
  tuned with a settings tag (`<tuning: smooth | fast | precise>`), and draws
  its path as a text map ([example](packages/robot_sim/examples/waypoints.rv)).
  `rove add robot_sim` adds `robot` too.

- [`harbor`](packages/harbor/harbor.rv): web apps, without JavaScript.
  Routes (`harbor.get(app, "/notes/:id", show_note)`), pages from
  templates written with Rove's own `{name}` braces
  ([template.rv](packages/harbor/template.rv)), forms, cookies,
  sessions, JSON APIs, folders of files, and live pages: parts of a page
  that update when clicked or typed in, described with attributes like
  `live-post="/like"` ([live.rv](packages/harbor/live.rv)). Its
  [example](packages/harbor/examples/notes/notes.rv) is a small notes app.
- [`cellar`](packages/cellar/cellar.rv): data kept in a database file,
  with SQLite. `query` gives rows back as dictionaries; `insert`,
  `update`, `delete` and `together` (all or nothing) for changes; values
  always go in through `?`s. [Its example](packages/cellar/examples/todo.rv)
  is a to-do list that remembers.

[docs/web.md](docs/web.md) walks through building a web app with them.

Hardware (pins, motors, a Raspberry Pi) will come as packages built on
calling C, below.

## Calling C

Any C library can be used from Rove, which is how packages reach hardware,
graphics or anything else written in C:

```
use c "math.h" <link: m>
c fn cbrt(x: double) -> double

print(cbrt(27))
```

`use c` names a header (looked for next to your file first) and the
libraries to link. Each `c fn` line gives the C types (`int`, `long`,
`int64`, `uint`, `uint8`, `double`, `float`, `bool`, `text`, `pointer`), so
Rove can check every value on the way in: a number too big for an `int`
stops with a clear message instead of wrapping around. A C `pointer` comes
back as a value you can only pass to C again; a NULL pointer or text comes
back as `nothing`. Without a header, Rove declares the function itself from
its `c fn` line. A C function whose name Rove already uses gets another
name with `as`: `c fn round(x: double) -> double as c_round`. See
[the example](examples/calling_c/main.rv).

The usual shape is a small Rove file that wraps the C functions in Rove ones,
so the code that uses it never sees C.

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
| [`packages/`](packages/) | packages that come with Rove, for `rove add` |
| [`examples/`](examples/) | example programs, each with the exact output it must print |
| [`docs/`](docs/) | the [language design](docs/design.md) and [how the compiler works](docs/compiler.md) |

## What works today

`let`/`var`, numbers (whole numbers that never silently overflow, and
decimals), text with `{slots}` (and `\u{2713}` for any character), lists,
dictionaries (`{"Mia": 12}`), `if`/`else if`/`else`, `for` over
lists, ranges, text and dictionaries (their keys), `while`, `break`/`continue`, functions with default
values and their own settings, functions with no name that capture the
values around them, pipelines (`|>`), settings tags on calls and in text, and
`using` for a block or the rest of a file, `use` for libraries and
packages, `match` with values, ranges, lists (`[first, ...rest]`),
`|` for several choices, names and `if` conditions, and `type` for records
(fields with kinds and defaults, made with `Player(name: "Zed")`, matched
with `Player(name: n)`), and named sections (`<setup>:` names a part of
the program; `<setup>` runs it again, `data |> <step>` uses it in a
pipeline, `using ... in <section>` aims settings at it, and reports and
`rove time` name it), and tests next to the code (`test "name":` blocks
with `expect` lines, run by `rove test`), and calling C (`use c` and
`c fn`).

Built-ins: `print`, `sort`, `average`, `sum`, `min`, `max`, `round`,
`filter`, `map`, `take`, `join`, `text`, `number`, `character`, `input`,
`stop`, `kind` (what kind of value: `"number"`, `"text"`, `"list"`, `"dict"`,
a type's name...), plus `.length`.

Text has `.upper()`, `.lower()`, `.contains()`, `.starts_with()`,
`.ends_with()`, `.find()`, `.slice(from, to)`, `.replace(old, new)`,
`.trim()`, `.split(separator)`, `.words()`, `.lines()`, `.repeat(n)` and
`.code()` (a character's number; `character(n)` goes the other way),
`.matches(pattern)` (does all of it fit a pattern, like `"[0-9]+"`) and
`.find_all(pattern)`. Lists have
`.add()`, `.contains()`, `.pop()`, `.remove()`, `.find()` and `.slice()`.
`.find()` gives a position counted from 0, or `nothing`; `.slice()` takes
positions counted from 0 (negative ones count from the end) and stops at
either end.

Dictionaries keep keys in the order they were added. Keys are text,
numbers, `true`/`false` or `nothing`. `ages["Mia"]` reads a value (a
missing key stops the program and lists the keys), `ages["Mia"] = 13`
sets one, and they have `.get(key, default)`, `.contains()`, `.keys()`,
`.values()`, `.items()` (as `[key, value]` lists) and `.remove()`. A
field can be declared `dict`.

Errors are values: a function that can fail gives back `ok(value)` or
`err(why)`, `match` takes them apart with `ok(v) =>` and `err(e) =>`, and
`value?` takes the value out of an `ok`, or gives an `err` (or `nothing`)
straight back to the caller. `attempt(fn() = ...)` turns any stop inside
it into `err(why)`. See [examples/results.rv](examples/results.rv).

Not yet (see the design doc): `?` in type names (like `text?`), `set`,
`spawn`/`await` (`system.run_all` runs programs side by side), a package
registry on the web, and the `owned`/`manual` choices of the `memory`
setting. Memory is cleaned up automatically by a garbage collector.
