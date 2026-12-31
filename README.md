<p align="center">
  <img src="logo/rove-logo.svg" alt="Rove" width="120">
</p>

<h1 align="center">Rove</h1>

<p align="center">
  <strong>Reads like Python. Runs like C. Tune any one thing, right where you use it.</strong>
</p>

<p align="center">
  <img alt="version" src="https://img.shields.io/badge/version-0.1-orange">
  <img alt="license" src="https://img.shields.io/badge/license-Apache--2.0-blue">
  <img alt="platforms" src="https://img.shields.io/badge/runs%20on-Linux%20%7C%20macOS-lightgrey">
</p>

<p align="center">
  <a href="https://rove-lang.org">Website</a> ·
  <a href="https://rove-lang.org/book/">The Rove Book</a> ·
  <a href="https://rove-lang.org/docs/">Docs</a> ·
  <a href="https://rove-lang.org/play/">Playground</a> ·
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

```rove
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
  --> hello.rv, line 9
   |
 9 | greet("Mia") <style: formel>
   |                      ^^^^^^ did you mean "formal"?

  Fix: choices for style: friendly (default), formal
```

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
- **Made for things that move.** The official `robot` and `robot_sim`
  packages, and `rove build --target` for small boards, make Rove a good fit
  for robotics, smart devices and student projects.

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

Then put `target/release` on your `PATH`. Full steps are in the
[install guide](https://rove-lang.org/docs/using/install.html).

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

## The `rove` command

| Command | What it does |
| --- | --- |
| `rove new my_app` | a folder to start in: a program, a test, and a guide for AI tools |
| `rove run app.rv` | compile and run |
| `rove build app.rv` | make an optimised program to share (`--static`, `--target`, `--web`) |
| `rove web app.rv` | try a program in the browser, reloading when you save |
| `rove check` | look for mistakes in the whole project without running, all of them at once (`rove check app.rv` for one file, `--json` for tools) |
| `rove test` | run every `test` block and output test, and try to break each function's promises |
| `rove settings sort` | list every setting `sort` has |
| `rove time app.rv` | show how long each named section took |
| `rove add harbor` | add one of Rove's packages |

## Packages

Rove itself is only the language: this repository is the compiler, the
runtime and the standard library. Everything for one kind of program is a
package, in its own repository, added to a project with `rove add`:

| Package | For |
| --- | --- |
| [harbor](https://github.com/rove-language/harbor) | web apps and sites: routes, pages, forms, sessions and live pages |
| [clockwork](https://github.com/rove-language/clockwork) | jobs that run by themselves: on a schedule, when files arrive, or when a service calls |
| [cellar](https://github.com/rove-language/cellar) | keeping data in a database file, with SQLite |
| [calendar](https://github.com/rove-language/calendar) | days and dates: due dates, bookings, rotas and ages |
| [grade](https://github.com/rove-language/grade) | score an AI's work with graders that prove themselves first, and try known cheats on the graders you have |
| [evals](https://github.com/rove-language/evals) | ask a model many questions, and get a score only when no answer is missing |
| [llm](https://github.com/rove-language/llm) | small language models: train one on your own text, and let it write |
| [login](https://github.com/rove-language/login) | accounts for harbor apps: sign up, sign in, roles and members-only pages |
| [mail](https://github.com/rove-language/mail) | send email: plain or styled, with files, and a practice box for tests |
| [money](https://github.com/rove-language/money) | exact amounts of money: prices, tax, discounts and splitting a bill |
| [pay](https://github.com/rove-language/pay) | take payments in a harbor app, with Stripe or Razorpay |
| [secrets](https://github.com/rove-language/secrets) | keep passwords safely, and sign messages |
| [talk](https://github.com/rove-language/talk) | ask AI models: answers word by word, pictures, and functions of yours a model may call |
| [tensor](https://github.com/rove-language/tensor) | fast number arrays that can learn: what neural networks are made of |
| [page](https://github.com/rove-language/page) | web apps that run in the browser, built from plain values |
| [wire](https://github.com/rove-language/wire) | asking servers for data from the browser, and WebSockets |
| [kit](https://github.com/rove-language/kit) | tabs, dialogs, toasts and more, for page apps |
| [motion](https://github.com/rove-language/motion) | animation for page apps: tweens, springs, reveals and turning in 3D |
| [shape](https://github.com/rove-language/shape) | checking that data has the shape you expect |
| [markdown](https://github.com/rove-language/markdown) | turning Markdown into HTML, safely |
| [chart](https://github.com/rove-language/chart) | bar, line, pie and spark charts, as SVG |
| [photo](https://github.com/rove-language/photo) | smaller copies of pictures, the right way up and without where they were taken |
| [data](https://github.com/rove-language/data) | numbers and tables: statistics, CSV files, grouping, lines of best fit |
| [robot](https://github.com/rove-language/robot) | building blocks for robot programs |
| [robot_sim](https://github.com/rove-language/robot_sim) | a simulated 2D robot to try them on |

## Learn Rove

- **[The Rove Book](https://rove-lang.org/book/)**: from your first program to calling C.
- **[Docs](https://rove-lang.org/docs/)**: the language and library reference.
- **[Playground](https://rove-lang.org/play/)**: try Rove in your browser.
- **[Status](https://rove-lang.org/docs/status.html)**: what's built today and what isn't yet.

## Get involved

Rove is built in the open and contributions are welcome, from typo fixes to
new library functions.

- Read [CONTRIBUTING.md](CONTRIBUTING.md) to get started. Issues labelled
  `good first issue` are a good place to begin.
- Ask questions and share what you've built in
  [Discussions](https://github.com/rove-language/rove/discussions).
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
