# Libraries and packages

## `use`

> `use` *name*

makes the library *name* available as *name*`.`*thing*. `use` lines come
before any other code in a file. A library can't be renamed, and two
libraries can't use each other in a circle.

## Where a library is found

1. A **built-in library**: `math`, `files`, `time`, `random`, `json`,
   `system`, `net`, and `js` and `board`, which only work in a browser and
   on a board.
2. The **standard library**, written in Rove and built into `rove`:
   `process`, `cli`, `compare`, `http`.
3. *name*`.rv` or *name*`.rove` **next to the file** that has the `use`.
   A file there with the name of a built-in library is an error.
4. `rove_packages/`*name*`/`*name*`.rv` in that folder, or in any folder
   above it.
5. The package's own folder, so a package's examples find it.
6. The folders listed in the `ROVE_PATH` environment variable.

## What a library offers

Everything at the top level of a library file can be used from outside:
functions, `let` and `var` values, and types (`shapes.Point(1, 2)`).
Names are checked before running. Each library keeps its own names, so
two libraries can each have a `load`.

A library's top-level code runs once, before the code of the file that
uses it, so it can set itself up.

## Packages

A package is a folder *name*`/` holding *name*`.rv` (and anything else it
needs). `rove add` copies one into `rove_packages/`:

```console
$ rove add harbor            # one of Rove's, from Rove's packages
$ rove add ../my_package     # one from a folder
$ rove add harbor --update   # replace with a fresh copy
```

See [Rove's packages](../packages/index.md).
