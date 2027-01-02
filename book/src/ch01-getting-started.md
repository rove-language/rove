# Getting Started

In this chapter you will install Rove, write your first program, and meet
the `rove` tool that you will use for everything else in this book.

## Installation

Rove is built from source. The compiler is written in Rust, and the
programs it makes are compiled with a C compiler, so you need two things:

- **Rust's `cargo`**, to build the `rove` tool itself. Get it from
  [rustup.rs](https://rustup.rs).
- **A C compiler**: `cc`, `gcc` or `clang`. On Linux, install your
  distribution's `build-essential` or `gcc` package. On macOS, run
  `xcode-select --install`.

Then, in a copy of the Rove source code (the `rove-lang` repository):

```console
$ cargo build --release
$ ./target/release/rove run examples/hello.rv
Hello, Rove!
```

The `rove` program is now in `target/release/`. Put that folder on your
`PATH` so you can type `rove` from anywhere. On Linux and macOS you can add
a line like this to your `~/.bashrc` or `~/.zshrc`:

```console
$ export PATH="$HOME/rove-lang/target/release:$PATH"
```

Check that it worked:

```console
$ rove
```

You should see a list of the commands `rove` knows.

> **Note:** Rove runs on Linux and macOS today. Windows support is planned
> but not built yet. Until then, Windows users can use Rove inside WSL
> (the Windows Subsystem for Linux), which is a full Linux system.

### Running the tests

If you want to be sure your copy of Rove is healthy, `rove test` runs the
example programs that come with it and checks their output:

```console
$ rove test examples
```

## Hello, Rove!

It's a tradition to start a new language with a program that prints a
greeting. Make a folder for your Rove projects, and in it a file called
`main.rv`:

```rove
print("Hello, Rove!")
```

```output
Hello, Rove!
```

Run it:

```console
$ rove run main.rv
Hello, Rove!
```

That's a whole Rove program. There's no `main` function to write, no
imports, and nothing to configure. The lines at the top level of a file run
from top to bottom.

### What just happened

`print` is a built-in function. You call a function by writing its name
followed by parentheses, with the values you give it inside. The value here
is the *text* `"Hello, Rove!"`. Text goes between double quotes.

`print` can take several values. It puts a space between them, and a new
line at the end:

```rove
print("Two plus two is", 2 + 2)
print("Done")
```

```output
Two plus two is 4
Done
```

### File names

Every Rove file ends in `.rv` or `.rove`. The two mean exactly the same
thing; this book uses `.rv`. The `rove` tool refuses other names, so it's
always clear which files are Rove:

```console
$ rove run hello.txt
Error: Rove files end in .rv or .rove, but this is "hello.txt".

  Fix: did you mean hello.rv?
```

### Comments

A `#` starts a comment. Rove ignores everything from the `#` to the end of
the line, so comments are notes for the people reading your code:

```rove
# This program greets the world.
print("Hello!")   # a comment can also go after code
```

```output
Hello!
```

## The `rove` tool

One program, `rove`, does everything: runs your code, builds it, tests it,
checks it and adds packages to it. Here are the commands you will use most.

### `rove run`: compile and run

```console
$ rove run main.rv
```

`rove run` turns your program into C, compiles it with your C compiler and
runs it. The result is cached, so the second time you run an unchanged
program it starts instantly. You can even leave out the word `run`:
`rove main.rv` does the same thing.

### `rove check`: look for mistakes without running

```console
$ rove check main.rv
No mistakes found in main.rv.
```

Rove catches many mistakes *before* your program runs, and shows them all
at once: names you misspelled,
settings that don't exist, changing a value that isn't allowed to change,
calling a function with the wrong number of values, and more. `rove check`
also points out lines that would stop your program later, like asking for
item 9 of a list of three. `rove run`
looks for the mistakes too, but `rove check` is handy when a program is slow to
run, or does something you don't want to happen yet, like deleting files.

Used to Python or JavaScript? `rove check --fix` rewrites what your fingers
still type, like `None`, `elif` or `len(names)`, and shows you the new lines.

### `rove build`: make a program you can share

```console
$ rove build main.rv
Built main
$ ./main
Hello, Rove!
```

`rove build` makes a fully optimized program file. Unlike `rove run`, which
favors starting fast, `rove build` takes a little longer and makes the
fastest program it can. The file it makes runs on its own: the people you
give it to don't need Rove installed. Chapter 15 covers the extras, like
building one file with everything inside it (`--static`) and building for
other kinds of computers (`--target`).

### The others

There are a few more commands, and you'll meet each of them in the chapter
where it matters:

| Command | What it does | Chapter |
| --- | --- | --- |
| `rove settings sort` | lists every setting `sort` has | 5 |
| `rove test` | runs the tests in your code | 11 |
| `rove add robot` | adds a package to your project | 12 |
| `rove time main.rv` | runs, then shows how long each named section took | 9 and 15 |
| `rove c main.rv` | shows the C code Rove makes | 15 |

Appendix B lists every command and option in one place.

## Summary

You have Rove installed, you've run a program, and you know the commands
`rove run`, `rove check` and `rove build`. In the next chapter you'll write
a real, interactive program and meet a lot of Rove at once.
