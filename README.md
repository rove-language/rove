<p align="center">
  <img src="logo/rove-logo.svg" alt="Rove" width="120">
</p>

<h1 align="center">Rove</h1>

<p align="center">
  <strong>Reads like Python. Runs like C. Tune any one thing, right where you use it.</strong>
</p>

<p align="center">
  <a href="https://github.com/rove-language/rove/releases/latest"><img alt="version" src="https://img.shields.io/github/v/release/rove-language/rove?label=version&color=orange"></a>
  <a href="https://github.com/rove-language/rove/actions/workflows/checks.yml"><img alt="checks" src="https://github.com/rove-language/rove/actions/workflows/checks.yml/badge.svg"></a>
  <img alt="license" src="https://img.shields.io/badge/license-Apache--2.0-blue">
  <img alt="platforms" src="https://img.shields.io/badge/runs%20on-Linux%20%7C%20macOS-lightgrey">
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="book/src/SUMMARY.md">The Rove Book</a> ·
  <a href="examples">Examples</a> ·
  <a href="docs/index.md">Docs</a> ·
  <a href="CHANGELOG.md">What's new</a> ·
  <a href="ROADMAP.md">Roadmap</a>
</p>

---

> **Rove is v0.x and not stable yet.** It works, it's tested, and you can
> build real programs with it today, but the language can still change
> between versions. Please try it, break it and tell us what you find.
> Don't bet a business on it yet. [STABILITY.md](STABILITY.md) says which
> parts are settled, which may still change, and how Rove is checked.

## What Rove looks like

```rove
var scores = [88, 42, 97, 65]
sort(scores) <order: high_first>
print("Top score: {scores[0]}, average {average(scores) <digits: 1>}")
```

```output
Top score: 97, average 73.0
```

Everything works with sensible defaults. When you care *how* something
works, you open a **settings tag** (`<...>`) on that one call. It changes
that call and nothing else. A beginner never has to see a tag; someone
writing a robot controller can tune exactly the part that matters.

Your own functions can have settings too, and Rove checks them before your
program runs:

```rove error
fn greet(name) <style: friendly | formal = friendly>:
    match settings.style:
        "friendly" => print("Hey {name}!")
        "formal"   => print("Good day, {name}.")

greet("Mia")
greet("Mia") <style: formal>
greet("Mia") <style: formel>
```

```output
Error: "formel" isn't a style that greet knows.
  --> main.rv, line 8
   |
 8 | greet("Mia") <style: formel>
   |                      ^^^^^^ did you mean "formal"?

  Fix: choices for style: friendly (default), formal
```

## Mistakes found before your program runs

Say what a function promises, and `rove check` works out whether it's true.
This one says how many pages a list needs, with 20 items on each:

```rove check
use math

fn pages(items):
    needs items >= 0
    promises result * 20 >= items
    return math.floor(items / 20)
```

```text
Note: pages doesn't keep this promise when items is 1: it gives back 0.
  --> pages.rv, line 5
   |
 5 |     promises result * 20 >= items
   |     ^^^^^^^^

  Fix: change what it gives back, or add a needs line that rules those values out.
```

Nobody wrote a test, and nothing ran. Change `math.floor` to `math.ceil`,
and it's proved, for every whole number:

```text
pages keeps its promises, whatever whole numbers it's given.
```

Today Rove can prove this about whole numbers and the length of lists. For
anything else, `rove test` tries each promise with values it makes up, and the
program checks it as it runs.

## Why Rove

- **Easy to start.** Short, readable code. No boilerplate for a five-line script.
- **Fast when it counts.** Rove compiles to C, then to a real native program.
- **Deep when you need it.** Settings tags give you control one call at a
  time, instead of global switches that change your whole program.
- **Mistakes caught early.** Clear error messages that say what went wrong
  and how to fix it.
- **Runs in the browser too.** `rove build --web` turns a program into
  JavaScript for any web page, with nothing else to install (`--wasm`
  makes WebAssembly for heavy work), and `js` reaches all of JavaScript,
  so Rove can stand in for JavaScript or TypeScript.
- **Small boards too.** `rove build --board` turns a program into an Arduino
  sketch for an ESP32 or a Pi Pico. See [docs/boards.md](docs/boards.md).

## Install

Rove runs on **Linux** and **macOS** (Windows is planned; use WSL until
then). One line installs it, or updates it:

```console
$ curl -fsSL https://raw.githubusercontent.com/rove-language/rove/main/install.sh | sh
$ rove new my_app
```

Programs are compiled with your computer's C compiler, so you need one;
the installer says how to get it. When there's no ready-made Rove for your
computer, it builds one, with Rust's `cargo`. To build it yourself:

```console
$ git clone https://github.com/rove-language/rove
$ cd rove
$ cargo build --release
$ ./target/release/rove run examples/hello.rv
Hello, Rove!
```

Then put `target/release` on your `PATH`.

## For coding agents

[`skills/rove`](skills/rove/SKILL.md) teaches a coding agent to write Rove: how
to work, what to write instead of Python's or JavaScript's way, and the
mistakes to look for. Any of these gives it to your agent:

- **Paste this to it**, whichever agent it is:

  ```text
  Read https://raw.githubusercontent.com/rove-language/rove/main/skills/rove/SKILL.md and follow it to write Rove.
  ```

- **Add it to a project**, for Claude Code, Codex, Cursor and many others (needs
  Node):

  ```console
  $ npx skills add rove-language/rove
  ```

- **Without Node**, from the project's folder (`.claude/skills` is where Claude
  Code looks; use your agent's own skills folder):

  ```console
  $ mkdir -p .claude/skills
  $ curl -fsSL https://github.com/rove-language/rove/archive/refs/heads/main.tar.gz | tar -xz -C .claude/skills --strip-components=2 rove-main/skills/rove
  ```

Projects made with `rove new` also get a one-page guide, `AGENTS.md`.

**Rove fixes an agent's habits by itself.** Agents learned from Python and
JavaScript, and it shows. `rove check --fix` turns this

```python
def names(items: list) -> list:
    return [i.name for i in items if i is not None]
```

into this, in a few milliseconds, with nothing for the agent to write again:

```rove check
fn names(items: list):
    return map(filter(items, fn(i) = i != nothing), fn(i) = i.name)
```

An agent goes round one loop all day: change a line, check, run the tests, read
what they say. The same small program and its five tests, in five languages:

| | Change to result | Program, in tokens | A failing test, in tokens |
| --- | --- | --- | --- |
| **Rove** | **117 ms** | **293** | 83 |
| Rust | 124 ms | 477 | 168 |
| Go | 196 ms | 504 | **55** |
| Python, with mypy and pytest | 274 ms | 355 | 189 |
| TypeScript, with tsc and vitest | 347 ms | 405 | 349 |

Measured on 1 January 2027 on a 4-core Linux machine. Run it yourself:
[`benchmarks/loop`](benchmarks/loop).

## The `rove` command

| Command | What it does |
| --- | --- |
| `rove new my_app` | a folder to start in: a program, a test, and a guide for AI tools |
| `rove run app.rv` | compile and run |
| `rove build app.rv` | make an optimised program to share (`--static`, `--target`, `--web`) |
| `rove web app.rv` | try a program in the browser, reloading when you save |
| `rove check` | look for mistakes in the whole project without running, all of them at once (`rove check app.rv` for one file, `--json` for tools, `--fix` to put the plain ones right) |
| `rove test` | run every `test` block and output test, and try to break each function's promises (`pretend files.read(path) = "..."` in a test stands in for the real one) |
| `rove settings sort` | list every setting `sort` has |
| `rove time app.rv` | show how long each named section took |
| `rove add harbor` | add one of Rove's packages, or a folder of your own |

## Packages

Rove itself is only the language: this repository is the compiler, the
runtime and the standard library (math, files, time, random, json, system,
net, process, cli, compare, http and js).

Everything for one kind of program is a package, in [`packages/`](packages). They
come with the installer, so adding one works without a network:

```console
$ rove add harbor
```

| Package | For |
| --- | --- |
| [harbor](packages/harbor) | web apps and sites: routes, pages, forms, sessions and live pages |
| [clockwork](packages/clockwork) | jobs that run by themselves: on a schedule, when files arrive, or when a service calls |
| [cellar](packages/cellar) | keeping data in a database file, with SQLite |
| [calendar](packages/calendar) | days and dates: due dates, bookings, rotas and ages |
| [grade](packages/grade) | score an AI's work with graders that prove themselves first, and try known cheats on the graders you have |
| [evals](packages/evals) | ask a model many questions, and get a score only when no answer is missing |
| [llm](packages/llm) | small language models: train one on your own text, and let it write |
| [login](packages/login) | accounts for harbor apps: sign up, sign in, roles and members-only pages |
| [mail](packages/mail) | send email: plain or styled, with files, and a practice box for tests |
| [money](packages/money) | exact amounts of money: prices, tax, discounts and splitting a bill |
| [pay](packages/pay) | take payments in a harbor app, with Stripe or Razorpay |
| [secrets](packages/secrets) | keep passwords safely, and sign messages |
| [talk](packages/talk) | ask AI models: answers word by word, pictures, and functions of yours a model may call |
| [tensor](packages/tensor) | fast number arrays that can learn: what neural networks are made of |
| [page](packages/page) | web apps that run in the browser, built from plain values |
| [wire](packages/wire) | asking servers for data from the browser, and WebSockets |
| [kit](packages/kit) | tabs, dialogs, toasts and more, for page apps |
| [motion](packages/motion) | animation for page apps: tweens, springs, reveals and turning in 3D |
| [shape](packages/shape) | checking that data has the shape you expect |
| [markdown](packages/markdown) | turning Markdown into HTML, safely |
| [chart](packages/chart) | bar, line, pie and spark charts, as SVG |
| [photo](packages/photo) | smaller copies of pictures, the right way up and without where they were taken |
| [data](packages/data) | numbers and tables: statistics, CSV files, grouping, lines of best fit |
| [game](packages/game) | 3D games from one file, for the browser and as an app: physics, cars, people, roads, weather and sound |
| [robot](packages/robot) | building blocks for robot programs |
| [robot_sim](packages/robot_sim) | a simulated 2D robot to try them on |
| [web](packages/web) | websites from folders of Markdown, with a sidebar and search |

A package of your own is a folder with a `.rv` file of the same name:
`rove add path/to/folder`.

## Games

![A red car bursting through a stack of crates and an exploding barrel](packages/game/smash.jpg)

That's [Smash](packages/game/examples/smash.rv): about 50 lines of Rove, with
everything in the picture drawn from numbers, no image files. The same file is
an app and a web page: [play it](https://rove.conorg.live/smash). Cars ride on
springs, crates tumble, stack and break, things float, hang on ropes and blow
up, without setting anything up:

```rove ignore
use game

game.land(200, fn(x, z) = 2)
let _ = game.add(game.crate(), 0, 12)
var car = game.add(game.car() <color: "red">, 0, 0)

fn frame(dt):
    game.drive(car, dt)
    game.follow(car)
    if car.bump > 5:
        game.blast(car.x, car.y, car.z + 3)

game.play(frame)
```

Play a bigger one in the browser: [Tidepost](https://rove.conorg.live/tidepost), a
day's post round between islands that the tide cuts off.

## Learn Rove

- **[The Rove Book](book/src/SUMMARY.md)**: from your first program to calling C.
- **[Docs](docs/index.md)**: the language and library reference.
- **[Rove on one page](docs/llms.txt)**: the whole language, short. `rove new`
  puts a copy in your project.
- **[Status](docs/status.md)**: what's built today and what isn't yet.
- **[Examples](examples)**: small programs, each with the output it prints.
- **`rove settings`**: every built-in function, and what you can tune on it.
- **[In the browser](docs/browser.md)**, **[on small boards](docs/boards.md)**
  and **[in your editor](docs/editors.md)**.
- **[How the compiler works](docs/compiler.md)** and **[why Rove is the way it
  is](docs/design.md)**.
- **[What's settled and what may change](STABILITY.md)**.

## Get involved

Rove is built in the open and contributions are welcome, from typo fixes to
new library functions.

- Read [CONTRIBUTING.md](CONTRIBUTING.md) to get started.
- Questions, things that confused you and things you've built are all welcome
  as an [issue](https://github.com/rove-language/rove/issues).
- Big changes to the language go through a short
  [proposal](CONTRIBUTING.md#proposing-a-language-change).
- How decisions are made is in [GOVERNANCE.md](GOVERNANCE.md).
- Everyone in the Rove community follows our [Code of Conduct](CODE_OF_CONDUCT.md).
- Found a security problem? Please report it privately; see [SECURITY.md](SECURITY.md).

## License

Rove is free and open source, available under the
[Apache License 2.0](LICENSE-APACHE). Unless you say otherwise, anything you
contribute is offered under the same terms.

Copyright 2026 The Rove Project Developers.

The name "Rove" and the Rove logo are used by the project to mean the
official language and tools; see [TRADEMARKS.md](TRADEMARKS.md).
