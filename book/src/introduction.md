# Introduction

Welcome to *The Rove Programming Language*, the official book about Rove.

Rove reads like Python and compiles to C. It has indentation instead of
curly braces, no semicolons, and a small set of keywords. Under the hood,
the `rove` tool turns your program into C and hands it to a C compiler, so
what you run is a real native program, not a script being read line by
line.

## Who Rove is for

- **Students and beginners.** The defaults are sensible, the error messages
  explain themselves in plain English, and the language is small enough to
  learn in a weekend.
- **People writing scripts and tools.** Reading files, running other
  programs, printing tables in color and talking JSON are all built in.
- **People building bigger things.** Types, pattern matching, tests next to
  the code, named sections you can time and test, and a way to call any C
  library.
- **People who need speed.** Programs compile to native code, and settings
  tags let you tune exactly the part that matters.

## Who this book is for

This book assumes you can open a terminal and type a command. It does not
assume you have programmed before. When an idea is new to beginners, the
book explains it. When an idea is something experienced programmers know
under another name, the book mentions that name so you can connect it to
what you already know.

## How to use this book

The chapters build on each other, so read them in order the first time.

- **Chapters 1 and 2** get Rove running and walk you through a small, real
  program, so you get a feel for the language before learning the details.
- **Chapters 3 and 4** cover the everyday basics: values, text, numbers,
  decisions, loops and functions.
- **Chapter 5** is the heart of Rove: settings tags.
- **Chapters 6 to 9** cover organizing data and code: lists, dictionaries,
  types, `match`, pipelines and named sections.
- **Chapters 10 and 11** are about writing programs you can trust: errors as
  values, and tests.
- **Chapters 12 and 13** open up the wider world: libraries, packages, files
  and the standard library.
- **Chapter 14** puts it all together in a complete command-line project.
- **Chapters 15 to 17** go deep: how Rove gets its speed, calling C, and the
  official packages for web apps, databases and robots.
- **Chapter 18** moves into the browser: apps that run in a web page,
  written in Rove instead of JavaScript or TypeScript.
- **Chapter 19** describes what is planned but not built yet.

The appendices are for looking things up.

## Reading the examples

Code in this book looks like this:

```rove
print("Hello from the book!")
```

When a program prints something, its output appears right after it, in a
box of its own:

```output
Hello from the book!
```

Some examples are *meant* to be wrong, to show you what Rove says when it
catches a mistake. Those are always pointed out in the text, so you never
have to guess whether an error is part of the lesson.

Commands you type in a terminal look like this, with a `$` in front (don't
type the `$`):

```console
$ rove run main.rv
```

Every example program in this book is tested against the Rove compiler.
The book's folder includes the script that does it,
`tools/test_examples.py`, so if you change an example you can check it
still works.

## Getting help and getting involved

Rove's source code, including the compiler, the standard library and the
official packages, is all readable. The standard library is written in
Rove itself, so when you want to know exactly how `compare.check` or
`cli.table` works, you can open the file and read it. Chapter 12 shows
where those files live.

Let's get started.
