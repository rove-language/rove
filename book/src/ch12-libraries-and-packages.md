# Libraries, Files and Packages

Rove is a small language with a big toolbox. The language itself has only
a handful of keywords; nearly everything else, from square roots to web
servers, comes from *libraries*. This chapter shows how to use libraries,
how to split your own program into several files, and how packages work.

## `use`

`use` brings a library into your file. Everything the library has is then
available with the library's name and a dot:

```rove
use math

print(math.sqrt(16), math.floor(2.7), math.clamp(15, 0, 10))
print(math.pi)
```

```output
4 2 10
3.1415926536
```

`use` lines go at the top of a file, before any other code. A library's
functions are values like any other, and they take settings tags like any
other function:

```rove
use math

print(map([4, 9, 16], math.sqrt))
let root = math.sqrt
print(root(81))
```

```output
[2, 3, 4]
9
```

There are three places a library can come from.

### 1. Built-in libraries

These are part of Rove and need nothing installed: `math`, `files`, `time`,
`random`, `json`, `system` and `net`. They're written in C inside Rove's
runtime, so they're fast.

### 2. The standard library, written in Rove

These also come with Rove: `process`, `cli`, `compare` and `http`. They're
written in Rove itself, and built into the `rove` tool, so there's still
nothing to install. Because they're ordinary Rove code, they're also great
reading once you know the language: the files are in `library/std/` in the
Rove source.

`rove settings` followed by a library's name lists everything in it:

```console
$ rove settings random
The random library: random numbers and choices

  use random

  random.number(low, high)   a decimal from low up to (not including) high
  random.whole(low, high)    a whole number from low to high, both included
  random.pick(items)         one item of a list, chosen at random
  random.shuffle(items)      put a list in a random order (a let list gives back a shuffled copy)
  random.seed(n)             start the same random numbers every run, for tests
  random.token(bytes)        random text for secrets like session ids, from the system's secure source, as hex (2 letters a byte)
```

Chapter 13 tours all of them.

### 3. Your own files

`use shapes` also finds a file called `shapes.rv` next to your program.
That's how you split a program into several files. Here's a small library
of geometry helpers:

```rove file=shapes.rv
# shapes.rv: small geometry helpers.
use math

let unit = 1

fn area(r):
    return math.pi * r * r

fn hyp(a, b):
    return math.hypot(a, b)

fn label(x) <style: short | long = short>:
    if settings.style == "long":
        return "value is {x}"
    return "{x}"
```

And a program, `main.rv` in the same folder, that uses it:

```rove
use shapes

print("A circle of radius 2 has area {shapes.area(2) <digits: 3>}")
print(shapes.hyp(3, 4))
print(shapes.label(5))
print(shapes.label(5) <style: long>)
print(shapes.unit)
```

```output
A circle of radius 2 has area 12.566
5
5
value is 5
1
```

Everything at the top level of `shapes.rv` (functions, `let` and `var`
values, and types) can be used as `shapes.name`. The file's own top-level
code runs once, before your program's, so a library can set itself up.

Rove checks library names just like everything else:

```rove error
use shapes

print(shapes.aera(2))
```

```output
Error: shapes doesn't have anything called "aera".
  --> main.rv, line 3
   |
 3 | print(shapes.aera(2))
   |              ^^^^ did you mean "area"?
```

A few rules keep things predictable:

- A file can't have the same name as a built-in library. A `math.rv` next
  to your program is reported as a mistake rather than silently hiding
  Rove's `math`.
- Two libraries can't `use` each other in a circle.
- Each library's names are kept separate, so two libraries can both have a
  function called `load` without clashing.

## Packages

A *package* is a library that lives in its own folder, usually because it's
bigger than one file or shared between projects. `rove add` copies a
package into your project.

Rove itself is only the language and its standard library. Everything for
one kind of program, like web apps, databases or robots, is a package, and
each of Rove's packages is a folder of its own, in `packages/` at
`github.com/rove-language/rove`, so it can grow at its own pace. With no
name, `rove add` lists them, in groups by what you're making:

```console
$ rove add
Rove's packages (add one with: rove add NAME)

Web: sites, servers and apps in the browser
  harbor     web apps and sites: routes, pages, forms, sessions and live pages
  page       web apps that run in the browser, built from plain values
  wire       ask servers for data from the browser, and WebSockets
  kit        tabs, dialogs, toasts and more, for page apps
  motion     animation for page apps: tweens, springs, reveals and turning in 3D
  markdown   turn Markdown into HTML, safely
  web        websites from folders of Markdown, with a sidebar and search
  photo      smaller copies of pictures, the right way up and without where they were taken

Data: keeping it, reading it, checking it and drawing it
  cellar     keep data in a database file, with SQLite
  data       numbers and tables: statistics, CSV files, grouping, lines of best fit and grids
  shape      check that data has the shape you expect, with clear messages
  chart      bar, line, pie and spark charts, drawn as SVG

Business: accounts, money, dates and email
  login      accounts for harbor apps: sign up, sign in, roles and members-only pages
  secrets    keep passwords safely, and sign messages
  pay        take payments in a harbor app, with Stripe or Razorpay
  money      exact amounts of money: prices, tax, discounts and splitting a bill
  calendar   days and dates: due dates, bookings, rotas and ages
  mail       send email: plain or styled, with files, and a practice box for tests

AI: asking models, testing them and training them
  talk       ask AI models: answers word by word, pictures, and functions of yours a model may call
  evals      ask a model many questions, and get a score only when no answer is missing
  grade      score an AI's work, with graders that prove themselves first
  tensor     fast number arrays that can learn: what neural networks are made of
  llm        small language models: train one on your own text, and let it write

Games: 3D games, in the browser and as apps
  game       3D games from one file, for the browser and as an app: physics, cars, people, roads, weather and sound
  godot      your game's code in Rove, in a project made with the Godot editor: nodes, signals, settings in the inspector

Automation: jobs that run by themselves
  clockwork  jobs that run by themselves: on a schedule, when files arrive, or when a service calls

Robots: robot programs, and a place to try them
  robot      building blocks for robot programs
  robot_sim  a simulated 2D robot to try robot programs on

Each is a folder in https://github.com/rove-language/rove/tree/main/packages.
```

Add one by name, and Rove downloads it (with git):

```console
$ rove add harbor
Getting harbor from https://github.com/rove-language/rove/tree/main/packages/harbor...
Added harbor in rove_packages/harbor.
Use it in a program with:  use harbor
```

A package that uses another of Rove's packages brings it along: `rove add
kit` adds `page` too.

The package is copied into a folder called `rove_packages` in your project.
It's a real copy: you can open it, read it, and even change it. To replace
it with a fresh copy later, use `--update`:

```console
$ rove add harbor --update
```

Chapter 17 covers harbor, cellar and robot, and Chapter 18 the packages
for apps in the browser.

### Making your own package

A package is just a folder holding a Rove file with the same name as the
folder: `greetings/greetings.rv`. It can have other files beside it, which
it uses with `use` like any other library.

```console
$ ls greetings
greetings.rv
$ cd my_app
$ rove add ../greetings
Added greetings in rove_packages/greetings.
Use it in a program with:  use greetings
```

Now any program in `my_app` can say `use greetings`.

### Where Rove looks

When you write `use NAME`, Rove looks for it in this order:

1. a built-in or standard library called `NAME`
2. `NAME.rv` (or `NAME.rove`) next to the file that uses it
3. `rove_packages/NAME/` in that folder, or in any folder above it
4. the folders listed in the `ROVE_PATH` environment variable

Searching the folders above means a program in a subfolder of your project
still finds the project's packages. `ROVE_PATH` is handy for packages you
want in every project on your computer.

> **Coming later:** a package registry on the web, so that `rove add` can
> download packages other people have published by name. Today, `rove add`
> downloads Rove's own packages, or adds a package from a folder on your
> computer. See Chapter 19.

## A typical project

There's no required layout, but this one works well as a project grows:

```text
my_app/
  main.rv              the program: what runs
  report.rv            a library of your own: use report
  storage.rv           another one: use storage
  rove_packages/       packages added with rove add
    harbor/
  tests/
    totals.rv          a test program...
    totals.out         ...and what it must print
```

Run it with `rove run main.rv`, test everything with `rove test`, and
build it with `rove build main.rv`.

## Summary

`use` brings in a library: built-in ones (`math`, `files`, ...), the
standard library written in Rove (`process`, `cli`, ...), a `.rv` file next
to your program, or a package added with `rove add`. Everything at a
library's top level is used with its name and a dot, and Rove checks those
names before running.
