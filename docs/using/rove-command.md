# The `rove` command

```text
rove new NAME                a folder to start a project in: a program, a test, a guide for AI tools
rove run FILE.rv [WORDS...]  compile and run a program (cached, so it starts instantly next time)
rove FILE.rv                 the same as rove run FILE.rv
rove build FILE.rv [-o OUT]  make a fully optimized program file
    --static                 with everything it needs inside, for computers without Rove
    --target KIND            for another kind of computer, like aarch64-linux-musl
    --web                    for web browsers: a folder for any web host
    --godot                  for a game made in Godot: node kinds, put in its project
rove web FILE.rv             try a program in the browser, building again when you save
rove check [FILE or FOLDER]  look for mistakes without running anything: in one file, or in the whole project
    --json                   the same as JSON, for programs and AI tools
rove test [FOLDER or FILE]   run test blocks, and every .rv with a .out next to it
rove test FILE.rv NAME       only tests with NAME in their name, or in a section like '<setup>'
    --all                    show every test, also those that pass in a folder's files
rove time FILE.rv            run, then show the time spent in each named section
rove settings [NAME...]      list the built-ins, or explain some: a built-in, an action or a library
rove guide [WORD...]         pages on the language and its packages, for AI tools, like: rove guide tasks
rove c FILE.rv               show the C code Rove makes
rove add [NAME or FOLDER]    list packages, or add one to this project (--update replaces it)
```

## `rove new`

`rove new my_app` makes a folder with a small program and its tests
(`main.rv`), and the language in one page for AI tools (`AGENTS.md`, which
`CLAUDE.md` points to). It never writes over anything: a folder with
files in it is refused.

## `rove run`

Checks the program, translates it to C, compiles it and runs it. Words
after the file name are the program's arguments (`system.args()`). The
compiled program is cached, so running an unchanged program again skips
straight to running.

## `rove check`

Runs only the checks: the program never starts. Prints
`No mistakes found in FILE.rv.` or every mistake, in the order they are in
the file. For a `main.rv`
holding:

```rove file=main.rv
print("hello")
```

```console tested
$ rove check main.rv
No mistakes found in main.rv.
```

On its own, `rove check` looks at the whole project: every Rove file in the
folder and in the folders inside it, except `rove_packages`. It ends with
how many files it looked at. `rove check FOLDER` does the same for another
folder. A mistake in a file that several others use is shown once. Checking
one file shows the mistakes in the files it uses too, but only its own
notes, so check the whole project before you say you're done.

A line starting with `Note:` is worth a look but doesn't stop the program:
a value that's made and never used, or given to a function that never uses
it. Start its name with `_` to keep it anyway. There are more notes for
what could stop the program later, or give a wrong answer:

- **a value that may be nothing**: a name holds what a lookup gave back,
  that lookup can give back `nothing`, and no line checks. Compare it with
  `nothing` first, or say that it has to be there:
  `let row = find(id) or else stop("there's no {id}")`.
- **a value in the wrong place**: `grid(shop, found)`, where the function's
  own lines go through the first value as a list and `shop` is a
  dictionary, or `move(to, from)` where it says `fn move(from, to)`. Nothing
  has to be written for this. When a value could be several things, nothing
  is said, so not every swap is noticed.
- **a mistyped key**: a name after a dot that's written once and is one slip
  away from another name in the file, like `row.prise` where the rest says
  `row.price`.
- **a misspelt column**: SQL given to [cellar](../packages/cellar.md) is
  tried on an empty database in memory with the project's own tables, from
  its `schema` folder or from the `CREATE TABLE` in the code. It follows
  functions of your own that pass SQL on.
- **a slip in a word that's only text**: a key that's made and never read,
  one letter away from one that is read; a state that's compared with and
  never made; a tag, an attribute or an event a page doesn't have; a class
  that no style sheet has. For these, `rove check` reads all the `.rv` and
  `.css` files in the program's folder. A word with nothing near it is left
  alone, and so is one that's written twice.
- **a dictionary without a key**: `rename({"title": "Tea"}, chat)`, where
  `fn rename(chat, title)` always reads `chat.id`.

Which words are right can also be said: see
[Lists of words](../reference/functions.md#lists-of-words).

A line that's sure to stop the program when it runs is a mistake. With this
`days.rv`:

```rove error file=days.rv
let days = ["Mon", "Tue"]
for i in 0...days.length:
    print(days[i])
```

```console tested
$ rove check days.rv
Error: when this loop gets to its end, i is days.length, and days[i] is past the last item.
  --> days.rv, line 3
   |
 3 |     print(days[i])
   |               ^

  Fix: positions start at 0, and a range includes its end, so stop earlier:
           for i in 0...days.length - 1:
```

It does this for positions outside a list or text, dictionary keys that
aren't there, dividing by something that is 0, the biggest, smallest or
average of an empty list, calls that break a `needs` line, and a value of the
wrong kind, like text given to a function that does sums with it. It only says
so when it's certain, from what's written in the file, so silence doesn't mean
nothing can go wrong. `rove run` still runs such a program, because it may
never get to that line. When a line should stop, as in a test, hand it over in
a function with no name: `attempt(fn() = days[2])`.

### `rove check --fix`

Code that was written from memory of Python or JavaScript has the same few
mistakes again and again, and what they mean is never in doubt. `--fix` puts
those right in your files, shows the lines it changed, and then checks as
usual:

```console
$ rove check --fix shop.rv
Fixed in shop.rv:
   1 | type Item:
   2 |     name: text
   6 | fn names(items: list):
   7 |     return map(filter(items, fn(i) = i != nothing), fn(i) = i.name)

No mistakes found in shop.rv.
```

That file had `class Item:`, `name: str`, `def names(items: list) -> list:` and
`return [i.name for i in items if i is not None]`. It knows about 60 such habits:
other words (`None`, `elif`, `const`, `def`, `raise`), other signs (`&&`, `!x`,
`//`, `x ? a : b`), other calls (`len(x)`, `xs.append(x)`, `range(5)`,
`", ".join(xs)`), `'text'`, `f"{x:.2f}"`, `xs[1:3]`, `lambda`, and a `let` with
something new in it, like `[]`, that the program changes.

A line without a mistake is never touched, and a mistake that could mean two
things is told and left to you. `sorted(xs)` is one: it makes a copy, where
Rove's `sort(xs)` can change `xs` itself. `a * b // c` is another: in Python
it isn't `a * (b // c)`.

### `rove check --json`

`rove check main.rv --json` prints the same as JSON: `ok`, then `mistakes`
and `notes`, each a list of `file`, `line`, `column`, `length`, `message`,
`hint`, `fix` and `code` (the line of the program). A mistake that's made in
several places is there once, with the other lines in `also`. `fixed` has the
lines that `--fix` changed: their `file`, `line` and new `code`. It exits with 1 when
there are mistakes.

### Proved promises

For a function with [`needs` or `promises`](../reference/statements.md#needs-and-promises)
lines, `rove check` follows every way through it with the values left open.
The last line names the functions that keep their promises for every whole
number. A promise that can be broken is a mistake, shown with values that
break it:

```rove error file=bonus.rv
fn bonus(points):
    promises result >= 0
    if points == 4096:
        return -1
    return points * points

fn larger(x, y):
    promises result >= x and result >= y
    if x < y:
        return y
    return x

print(bonus(3), larger(2, 5))
```

```output
Error: bonus doesn't keep this promise when points is 4096: it gives back -1.
  --> bonus.rv, line 2
   |
 2 |     promises result >= 0
   |     ^^^^^^^^

  Fix: change what it gives back, or add a needs line that rules those values out.
```

Without the two lines about 4096:

```text
No mistakes found in bonus.rv.
bonus and larger keep their promises, whatever whole numbers they're given.
```

Both are certain, about whole numbers and how long lists are. It follows `if`, `match`, loops and
calls of functions in the same file, with `+`, `-`, `*`, `%`, comparisons,
`min`, `max`, `math.abs`, and divisions rounded with `math.floor(a / b)` or
`math.ceil(a / b)`. For lists it follows `.length`, `.add`, `.pop`,
`.remove`, `.slice`, `+`, `map`, `filter` and `for`, also when two names hold
the same list:

```rove
fn page(items: list, size):
    needs size >= 0
    promises result.length <= size
    var out = []
    for item in items:
        if out.length == size:
            break
        out.add(item)
    return out
```

In such a function a note shows when `xs[i]` can miss, and when a call can
stop because of what the called function needs:

```rove check
fn next(xs: list, i):
    needs i >= 0 and i < xs.length
    return xs[i + 1]
```

```output
Note: there's no item at xs[i + 1] when xs has 1 item and i is 0, so this can stop the program.
```

Write `xs: list` for this. Without a kind, `xs` could be a dictionary with
that key, so then only an empty one is shown.

An editor that uses `rove lsp` shows the same mistakes and notes while you
type. What's in a list, text, decimals and most products of two
unknown numbers are beyond it. Then it says so, and `rove test` tries values:

```text
Not proved, and not shown to break: area. rove test tries it with made-up values.
```

The promises are still checked while the program runs. A proof is
about what a function gives back, not about whether it ever finishes.

A [test for any values](testing.md#tests-for-any-values) is proved the same
way, and more strictly: nothing in it may stop, and it has to end.

```rove error
fn bigger(a, b):
    if a > b:
        return a
    return b

test "the order doesn't matter" for any a, b:
    expect bigger(a, b) == bigger(b, a)

test "it's the first" for any a, b:
    expect bigger(a, b) == a
```

```text
Error: this fails when a is -1 and b is 0.
```

With `--json`, the names are in `"proved"`, those of tests with quotes around
them, and in `"unproved"`.

## `rove settings`

```console tested
$ rove settings take split
take(list, n) <from>
  The first n items (or all of them, if there are fewer). <from: end>
  takes the last n. Given text, it takes letters: take("Rove", 2) is
  "Ro".
  from   start | end   default: start
         take from the start or from the end

t.split(sep): a list of the parts between each sep: "a,,b".split(",") is ["a", "", "b"]
```

It explains built-ins, actions and libraries, as many as you name.
`rove settings` alone lists all built-in functions and libraries;
`rove settings files` lists a library's functions, `rove settings math.floor`
shows one, and `rove settings process` lists a standard library's functions
with their descriptions.

It knows the packages of your project too: `rove settings game` lists what
the package has, `rove settings game.walk` shows one function with all its
settings, and a word that isn't a name, as in `rove settings game.camera`,
finds what's about it.

## `rove add`

See [Packages](../packages/index.md).

## `rove test`, `rove build`, `rove time`, `rove web`

See [Testing](testing.md), [Building](building.md) and
[Apps in the browser](web.md).

## `rove c`

Prints the whole C program Rove makes: Rove's runtime, then your program.
Useful for curiosity, and for checking what Rove does with your code.

## Environment variables

| Variable | Effect |
| --- | --- |
| `ROVE_PATH` | more folders where `use` looks for packages |
| `ROVE_CC` | the C compiler for `--target` builds |
| `NO_COLOR` | turns off colors in the `cli` library |

## Exit codes

`rove` and the programs it makes exit with 0 on success, and 1 for a
mistake found before running, a stop while running, or a failed test. A
program can choose its own with `system.exit(code)`.
