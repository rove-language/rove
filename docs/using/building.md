# Building and sharing programs

## `rove build`

```console
$ rove build main.rv
Built main
$ rove build main.rv -o tracker
Built tracker
```

makes a fully optimized program file. It runs without Rove, on computers
like the one it was built on.

- `--static` puts everything the program needs in the one file, so it runs
  on other Linux computers without any libraries installed.
- `--target KIND` builds for another kind of computer, like
  `aarch64-linux-musl` for a 64-bit Raspberry Pi. It uses `zig cc`, or the
  C compiler named in `ROVE_CC`.
- `--web` makes a folder for web browsers instead: see
  [Apps in the browser](web.md).
- `--godot` makes a part of a game made in Godot, and puts it in the Godot
  project the file is in, or the one `-o` names: see
  [the package `godot`](../packages/godot.md).

## How a program is made

```text
 main.rv ─► reader ─► checker ─► settings ─► translator ─► C compiler ─► program
```

The reader reads the text, the checker finds mistakes, the settings stage
works out every call's settings, the translator writes C, and your C
compiler compiles it. `rove c main.rv` shows the C.

## `rove time`

```console
$ rove time main.rv
78498 primes up to 1000000

Time in each section:
  <sieve>                      89.037 ms         1 run   (line 4)
  <count>                      23.830 ms         1 run   (line 16)
```

runs the program, then lists the time spent in each
[named section](../reference/sections.md) and how many times each ran.
