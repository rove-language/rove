---
name: rove
description: Write, fix, test and run programs in the Rove programming language (.rv and .rove files, the `rove` command). Use when a project has .rv files or a rove_packages folder, or when someone asks for Rove code, a Rove command-line tool, script, web app or server, or a program moved to Rove from Python, JavaScript or another language.
license: Apache-2.0
compatibility: Linux or macOS (or WSL), with the `rove` command and a C compiler. Written for Rove 0.7.
---

# Writing Rove

Rove reads like Python, is checked before it runs, and compiles to C (or to
JavaScript for browsers). It is young, so **don't write it from memory of
other languages**: it looks like Python and differs in the ways below.

## How to work

1. Look for the command: `rove version`. If it's missing, install it (ask
   first if you need permission to install things):
   `curl -fsSL https://raw.githubusercontent.com/rove-language/rove/main/install.sh | sh`
2. New project: `rove new NAME`. It writes an `AGENTS.md` that matches the
   installed version. If that file and this skill disagree, trust the file.
3. Write a small piece, then run `rove check`. It lists **every** mistake in
   the project at once, nearly always with a `Fix:` line. Do what the `Fix:`
   says, also on the lines named in `The same on lines ...`.
   `rove check --json` gives the same as data.
4. `rove test` runs the project's tests. A file that passes takes one line,
   and failures are shown whole, so read all of it. `rove run app.rv words
   here` runs the program.
5. Not sure something exists? Ask, don't guess: `rove settings` lists the
   built-ins and libraries, `rove settings sort` one built-in's settings,
   `rove settings files` one library's functions. For a package, read
   `rove_packages/NAME/README.md`.

You're done when `rove check` finds no mistakes, `rove test` passes, and
you've run the program and seen the right output.

## A whole program

Put the work in functions that give back `ok(...)` or `err(why)`, and keep
printing, arguments and exit codes in a small main file. This is `spend.rv`:

```rove
# spend: add up what was spent, from lines like "food,12.50".

type Spend:
    what: text
    cost: number

# One line as a Spend: ok(spend) or err(why).
fn read_line(line: text):
    let parts = line.split(",")
    if parts.length != 2:
        return err("expected what,cost but got \"{line}\"")
    let cost = attempt(fn() = number(parts[1]))?
    return ok(Spend(what: parts[0].trim(), cost: cost))

fn read_all(lines: list of text):
    var found = []
    for i in 0...lines.length - 1:
        if lines[i].trim() == "":
            continue
        match read_line(lines[i]):
            ok(spend) => found.add(spend)
            err(why) => return err("line {i + 1}: {why}")
    return ok(found)

# What was spent on each thing, the most first: [["food", 20], ...].
fn totals(spends: list of Spend):
    var by_name = {}
    for spend in spends:
        by_name[spend.what] = by_name.get(spend.what, 0) + spend.cost
    return by_name.items() |> sort() <by: fn(pair) = pair[1], order: high_first>

test "adds up each thing":
    let spends = read_all(["food,12.50", "", "bus,3", "food,2"])?
    expect totals(spends) == [["food", 14.5], ["bus", 3]]

test "says which line is wrong":
    expect read_all(["food,1", "oops"]) == err("line 2: expected what,cost but got \"oops\"")
```

And `main.rv`, next to it:

```text
use files
use spend
use system

fn main():
    let args = system.args()
    if args.length != 1:
        return err("usage: rove run main.rv FILE")
    if not files.exists(args[0]):
        return err("there's no file called {args[0]}")
    let spends = spend.read_all(files.lines(args[0]))?
    for pair in spend.totals(spends):
        print("{pair[0] <width: 12>}{pair[1] <digits: 2, width: 10, align: right>}")
    return ok(nothing)

match main():
    ok(_) => system.exit(0)
    err(why) =>
        print("Error: {why}") <to: errors>
        system.exit(1)
```

Tests go in the library file, not the main file: a file's top-level code runs
when it's tested, so a `main.rv` that exits or starts a server ends the test
run early.

## What to write instead

| You may want to write | In Rove |
| --- | --- |
| `import json`, `from files import read` | `use json`, then `json.parse(x)`; `use` lines come first, no renaming |
| `x = 5`, `const x`, `let x` that changes | `let x = 5` never changes; `var x = 5` can. Then `x = 6`, `x += 1` |
| `None`, `null`, `x is None` | `nothing`, `x == nothing` |
| `True`, `&&`, `\|\|`, `!x` | `true`, `and`, `or`, `not x` |
| `elif` | `else if` |
| `a if c else b`, `c ? a : b` | `if c: a else: b` (one line, always with `else`) |
| `def f(a: int) -> str:` | `fn f(a: number):`, with no return type |
| `lambda x: x * 2`, `x => x * 2` | `fn(x) = x * 2`, one expression only. For more, name a function (it can be inside another) |
| `class Dog:` with methods | `type Dog:` with fields only; write `fn bark(dog: Dog):` |
| `try:` / `except:` / `raise` | `attempt(fn() = work())` gives `ok` or `err`; `return err("why")`; `stop("why")` |
| `f"{x:.2f}"`, `f"{n:,}"`, `f"{s:>8}"` | `"{x <digits: 2>}"`, `"{n <commas: yes>}"`, `"{s <width: 8, align: right>}"` |
| `'text'`, `"""long"""` | `"text"` on one line, with `\n`; join a list for long text |
| `"a" + 1` | `"a{1}"` or `"a" + text(1)` |
| `"ab" * 2` | `"ab".repeat(2)` |
| `len(x)`, `x.size()` | `x.length`, no brackets |
| `xs.append(x)`, `xs.push(x)` | `xs.add(x)` |
| `xs[1:3]`, `xs[:3]`, `xs[-3:]` | `xs.slice(1, 3)`, `take(xs, 3)`, `take(xs, 3) <from: end>` |
| `x in xs`, `key in d` | `xs.contains(x)`, `d.contains(key)` |
| `xs.filter(f)`, `[f(x) for x in xs]` | `filter(xs, f)`, `map(xs, f)` |
| `any(f(x) for x in xs)` | `filter(xs, f).length > 0` |
| `sorted(xs, key=f, reverse=True)` | `sort(xs) <by: f, order: high_first>` |
| `", ".join(xs)` | `join(xs) <with: ", ">` |
| `range(5)`, `range(1, 6)` | `0...4`, `1...5`: both ends are included |
| `for i, x in enumerate(xs)` | `for i in 0...xs.length - 1:`, then `xs[i]` |
| `for k, v in d.items()` | `for k in d:`, then `d[k]` |
| `a, b = b, a`, `return a, b` | one name a line; `return [a, b]` or a `type` |
| `d.get(k)` | `d.get(k, nothing)`: the second value is always needed |
| `{name: "x"}` | `{"name": "x"}`: a bare `name` is a variable |
| `//`, `**`, `math.trunc` | `math.floor(a / b)`, `math.pow(a, b)` |
| `0xff`, `1_000`, `5 & 3`, `x << 1` | `255`, `1000`; there are no bit operators |
| `case 1 \| 2:` | one line for each case; `3...9 =>` is a range, `_ =>` the rest |
| `async def`, `Promise.all`, threads | `spawn f(x)`, `await tasks`: see below |
| `pass`, and `;` at the end of a line | `return` or `continue`, and no `;` |
| `if x: go()` on one line | the block goes on the next line, indented 4 spaces |
| `print(x, end="")`, `file=sys.stderr` | `print(x) <end: nothing>`, `print(x) <to: errors>` |

## Mistakes the checker can't see

These run without a complaint and give a wrong answer, so read your code for
them before you say it works:

- **A function gives back only what `return` says.** The last line's value
  isn't handed back, and `"a" => "one"` in a `match` does nothing with
  `"one"`. Write `"a" => return "one"`. Otherwise you get `nothing`.
- **`sort` changes a `var` list in place** (and gives it back). A `let` list
  stays as it was and you get a sorted copy.
- **`var b = a` is the same list, not a copy.** `let b = a` is a locked copy.
  A list or dictionary given to a function is shared too.
- **`join(xs)` puts `", "` between the items.** For none:
  `join(xs) <with: "">`.
- **`value or 5` replaces `0`, `""`, `false` and `[]` too.** `value or else 5`
  replaces only `nothing` and `err`.
- **`7 / 2` is `3.5`.** Use `math.floor(7 / 2)` for a whole number.
- **`.matches(p)` must match all of the text.** To look inside it, use
  `.find_all(p).length > 0`.
- **`.find(x)` gives `nothing` when it isn't there, not -1,** and `0` counts
  as false: write `if at == nothing:`, never `if at:`.

## Failures

```rove
use json

# ? hands an err straight back to whoever called.
fn port(raw: text):
    let n = attempt(fn() = number(raw))?
    if n < 1 or n > 65535:
        return err("a port is from 1 to 65535, not {n}")
    return ok(n)

match port("80"):
    ok(n) => print("port {n}")
    err(why) => print("no: {why}")

print(port("0"))
print(port("x") or else 8000)
print(attempt(fn() = json.parse("[1")) or else [])
```

```output
port 80
err("a port is from 1 to 65535, not 0")
8000
[]
```

- `ok(5)` isn't `5`: take it out with `match`, `?` or `or else` before using it.
- Leaving out what happens on failure is a mistake `rove check` finds. Only
  when ignoring it is right: `let _ = save(x)`.
- What *stops* the program, and so needs `attempt` to carry on: `number("x")`,
  `json.parse` on bad text, `files.read` on a missing file, `xs[99]`,
  `d["missing"]`, `max([])`, dividing by zero.
- What gives `ok`/`err` by itself: `http.get` and the other `http` calls,
  `Name.from(value)`. What gives `nothing`: `.find`, `system.env`.
- Never hide a failure to make a test or a run look good.

## Types and data from outside

```rove
use json

# type: for values the program makes. Fields can have defaults.
type Player:
    name: text
    score: number = 0
    state: waiting | playing = waiting

var mia = Player(name: "Mia")
mia.score += 10
print(mia.name, mia.score, mia.state == "waiting")

# dict: for rows, JSON and other data that comes as dictionaries.
dict Order:
    table: number
    dishes: list of text
    note: text or nothing

fn read_order(raw: text):
    let sent = attempt(fn() = json.parse(raw))?
    return Order.from(sent)

print(read_order("\{\"table\": 4, \"dishes\": [\"soup\"]\}"))
print(read_order("\{\"dishes\": []\}"))
```

```output
Mia 10 true
ok({"table": 4, "dishes": ["soup"], "note": nothing})
err("table is missing")
```

The kinds are `number`, `text`, `bool`, `list`, `dict`, `function`, `any`, a
type's name, `list of KIND`, `KIND or nothing`, and words like `a | b`. Say
the kinds of a function's values: `rove check` then finds mix-ups. In text,
write a real brace as `\{` and `\}`.

## Settings tags

A tag after a call changes one choice for that call. Your own functions can
have them too:

```rove
fn greet(name: text) <loud: yes | no = no>:
    let words = "Hello, {name}"
    return if settings.loud == "yes": words.upper() else: words

print(greet("Ada"))
print(greet("Ada") <loud: yes>)
```

```output
Hello, Ada
HELLO, ADA
```

## Tests and promises

`test` blocks sit next to the code, and each needs an `expect`. A function
can also say what it needs and promises: `rove check` tries to prove it, and
`rove test` calls the function with made-up values to break it.

```rove
fn share(total: number, people: number):
    needs total >= 0 and people > 0
    promises result <= total
    return total / people

test "a fair share":
    expect share(10, 4) == 2.5
```

Test what should fail too: `expect port("x") == err("\"x\" is not a number.")`
checks the reason. For code that stops, compare `attempt(fn() = work())` the
same way.

Never let a test touch a real file, clock, network or payment: `pretend` makes
a function do something else until the test ends, wherever it's called from.
`for any` makes a test about every value, not only the ones you picked:

```rove
use files

fn page_size():
    let words = attempt(fn() = files.read("size.txt")) or else ""
    return if words == "": 25 else: number(words)

test "the size comes from a file":
    pretend files.read(path) = "50"
    expect page_size() == 50

test "25 when there's no file":
    pretend files.read(path):
        stop("there's no file called {path}")
    expect page_size() == 25

fn bigger(a, b) = if a > b: a else: b

test "the order doesn't matter" for any a, b:
    expect bigger(a, b) == bigger(b, a)
```

## Several slow things at once

`spawn` starts a call and goes on; `await` waits for its answer. Only waiting
overlaps (network, other programs, `time.sleep`), so no locks are needed.

```rove
use time

fn load(name: text):
    time.sleep(0.01)
    return "the {name} page"

print(await map(["shop", "about"], fn(name) = spawn load(name)))
print(await first([spawn load("near"), spawn time.sleep(5)]))
```

```output
["the shop page", "the about page"]
the near page
```

`await first(tasks)` cancels the others. Don't `return spawn ...`: a function
waits for its tasks before it ends, so spawn where it's called.

## Read more when you need it

(Reading this from a web address? The two files are next to it, in
`https://raw.githubusercontent.com/rove-language/rove/main/skills/rove/references/`.)

- [references/library.md](references/library.md): lists, text, dictionaries,
  files, JSON, running programs, HTTP, time, random, terminal output. Read it
  before writing anything that touches files, the network or other programs.
- [references/web.md](references/web.md): web pages, servers and databases
  with the `page`, `harbor`, `cellar` and `wire` packages, and what every
  other package is for. Read it before any web app.
