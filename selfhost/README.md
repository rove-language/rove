# The Rove compiler, written in Rove

This folder is a second Rove compiler, written in Rove itself. The one in
the rest of the repository is written in Rust. The goal is a compiler
that can compile its own code: then Rove no longer needs Rust to build
Rove. That is called **self-hosting**, and the step where the compiler
first builds itself is called **bootstrapping**.

It is built in stages. Each stage works on its own and is checked
against the Rust compiler on every Rove file we have, so the two always
agree.

| Stage | What it does | Rust original | Checked by | State |
| --- | --- | --- | --- | --- |
| 1a. tokens | text to tokens | `reader/src/lexer.rs` | `rove-read --tokens` gives the same output | done |
| 1b. parser | tokens to a syntax tree | `reader/src/parser/`, `show.rs` | `rove-read` prints the same tree | done |
| 1c. sections | named sections become functions | `reader/src/lower.rs` | `rove-read --lowered` prints the same tree | done |
| 2. checker | finds mistakes before running | `checker/`, `tools/src/load.rs` | `rove check` gives the same messages | done |
| 3. C output | tree to C, with the same runtime | `settings/`, `translator/` | `rove c` gives the same C, byte for byte | done |
| 4. bootstrapping | the compiler compiles itself | | stages 1, 2 and 3 write the same C as the Rust compiler | done |

## The files

| File | What it is |
| --- | --- |
| `problems.rv` | mistakes, the `Error:` report with `^` marks, and "did you mean" |
| `tokens.rv` | the tokenizer |
| `parser.rv` | the shapes of the syntax tree, and the parser that builds it |
| `show.rv` | prints a tree back out as fully bracketed Rove |
| `lower.rv` | turns named sections into functions |
| `promises.rv` | turns what functions need and promise into checks |
| `catalog.rv` | every built-in, its settings and the methods on values; made from `library/src/catalog.rs` by `library/examples/catalog_rv.rs`, never by hand |
| `checker.rv` | finds mistakes in a tree before it runs: unknown names, wrong settings, `let` values changed, calls with the wrong arguments, and the rest of what `rove check` reports |
| `load.rv` | reads a file and every module it uses, in order, and checks each one; finds libraries the way `rove` does |
| `settings.rv` | works out the settings of every call: from its tag, a `using` line, or the default |
| `captures.rv` | finds the variables a function written inside another one uses, which then live in heap cells |
| `numbers.rv` | finds the functions that only take and give back numbers and bools, which are written with plain C numbers |
| `likely.rv` | guesses which type a field belongs to, to read it from its place |
| `looks.rv` | finds loops that can't change a list, which look their lists up once |
| `ccode.rv` | small helpers for writing C: quoted text, safe names, indented lines |
| `certain.rv` | finds lines that would stop the program whenever they run, for the notes of `rove check` |
| `proofs.rv` | proves what functions promise for every whole number, or finds values that break it, for `rove check` |
| `project.rv` | the notes that need a whole project: its SQL, what its keys hold, and what the next five find |
| `looking.rv` | what those share: going through every expression, text that's written out |
| `database.rv`, `sqlite.h` | an empty SQLite database with the project's tables, to ask whether its SQL fits them |
| `words.rv` | slips of the finger in keys, states, tags, attributes, events and classes |
| `reads.rv` | the keys a function always reads from what it's given |
| `rows.rv` | the columns that the rows of a query have |
| `tries.rv` | says whether `rove test` can safely call a function with made-up values |
| `translate.rv` | turns checked programs into one C file, runtime included |
| `read.rv` | the `read` program, the Rove twin of `rove-read` |
| `check.rv` | the `check` program, the Rove twin of `rove check`, for one file or a whole project (without `--json`) |
| `compile.rv` | the `compile` program, the Rove twin of `rove c` and `rove build`: prints a program's C, or builds it |
| `cbuild.rv` | hands the C to the computer's C compiler, with the same flags as `rove build` |
| `embedded.rv` | the runtime's C and the standard library written in Rove, inside the compiler; made by `embed.rv`, never by hand |
| `embed.rv` | makes `embedded.rv` from `library/runtime/rove.c` and `library/std/` |
| `bootstrap.rv` | the compiler builds itself, three times over, and checks every stage writes the same C |
| `compare.rv` | runs both readers on many files and lists any that differ |
| `samples/` | small programs, most with a mistake in them, to compare the error reports: `tokens/` for the tokenizer, `parser/` for the parser, `lower/` for sections, `checker/` for the checker (taken from the Rust parser's and checker's tests, plus one for every other message) |

## Trying it

From the top of the repository:

```sh
cargo build --release
target/release/rove build selfhost/read.rv -o target/selfhost-read
target/selfhost-read examples/match.rv
target/selfhost-read --tokens examples/hello.rv
target/release/rove run selfhost/compare.rv examples selfhost
target/release/rove run selfhost/compare.rv --tokens examples selfhost
target/release/rove build selfhost/check.rv -o target/selfhost-check
target/release/rove run selfhost/compare.rv --check examples selfhost
ROVE_SELFHOST_CHECK=$PWD/target/selfhost-check cargo test -p rove --test project
target/release/rove build selfhost/compile.rv -o target/selfhost-c
target/selfhost-c examples/hello.rv > hello.c
target/release/rove run selfhost/compare.rv --c examples selfhost
target/selfhost-c build examples/hello.rv -o hello
target/release/rove run selfhost/bootstrap.rv
target/release/rove test selfhost/show.rv
```

## What Rove was missing

Writing a compiler is a big program, and it shows where Rove is
awkward. Each of these is noted here when found, and fixed in Rove when
the fix is clear.

- **Counting up to a number that might be smaller.** `for i in 1...n`
  counted *down* when `n` was 0, so loops that may run zero times use
  `while`. **Fixed**: a range only counts up, and is empty when its end
  is smaller; `5...1` written out is a checker mistake.
- **Taking a list apart in `let`.** `let [a, b] = pair` isn't allowed,
  so pairs are read with `pair[0]` and `pair[1]`. (Noted.)
- **Checking fields of records from another file.** The checker only
  accepts `part.name` on a value it can't pin down if some type it can
  see has a `name` field, so `show.rv` needs `use parser` to see the
  tree's types. That is reasonable, just surprising at first. (Noted.)
- **The full path of a file.** Finding libraries needs to know when two
  paths are the same file, which Rust does with `canonicalize`. Rove had
  no way to ask. **Fixed**: `files.full_path(path)` gives the full path
  with links followed, or `nothing` if the file isn't there.
- **Reading text by position is slow.** `line[i]` counts characters from
  the start every time, so the tokenizer turns each line into a list of
  characters first. (Noted.)
- **The order a folder lists its files in.** The Rust compiler took the
  disk's order when suggesting a module name, so two equally close
  names could give different suggestions on different computers.
  `files.list` sorts by name. **Fixed** in the Rust compiler, which now
  sorts too. Found because the two compilers disagreed.
- **Sections inside tests.** The Rust compiler crashed on a named
  section written inside a `test` block. **Fixed** in both, found while
  comparing the checkers.
- **Showing a decimal with all its digits.** `text(3.141592653589793)`
  gives `3.1415926536`, so Rove can't write a decimal exactly the way
  the C needs it. The catalog now carries each library constant written
  out as well (`math.pi` as `"3.141592653589793"`), and decimals in a
  program keep the digits they were written with. (Noted.)
- **A tag inside \{ \} in text.** In `"\{join(xs) <with: ", ">\}"` the
  tag belongs to the slot, as a format setting, not to `join`. The
  checker says so, but it's easy to write. Such values are worked out
  on a line of their own first. (Noted.)
- **Names that are taken.** A function can't be called `take` or
  `expect` (one is a built-in, the other a keyword), so the C helpers
  use `take_text` and `expect_statement`. The checker's messages made
  that quick to fix. (Noted, nothing to change.)
- **The C++ mark in a program's own code.** `rove build` cut the C in
  two where the program's code mentioned the line that starts the C++
  part, because the C holds every line of the program for its reports.
  `translate.rv` has that line in it. **Fixed** in the Rust compiler: the
  mark only counts on a line of its own.
- **Putting a file inside a program.** The Rust compiler carries the
  runtime with `include_str!`. Rove has no way to put a file's text into
  a program when it's built, so `embed.rv` writes the runtime and the
  standard library out as Rove code, in `embedded.rv`. It must be made
  again when they change; `compare.rv --c` notices if it wasn't, since
  the C would differ. (Noted.)
- **Building big programs takes a while.** The compiler's own C is 3.4
  MB, and the C compiler takes about half a minute on it at `-O2`.
  (Noted.)

## Bootstrapping

`bootstrap.rv` does it in three stages. The Rust compiler builds
`compile.rv` (stage 1). Stage 1 builds `compile.rv` again (stage 2), a
Rove compiler made by a Rove compiler. Stage 2 builds it once more
(stage 3). Each stage then writes the C for `compile.rv`, and all three
are the same, byte for byte, as the Rust compiler's. Building the
compiler with itself changes nothing, so from here on Rove can be built
without Rust: keep a stage 1 (or just its C file) and it builds the
rest.
- **Keeping a part of something big in a `let` copied all of it.**
  `let checked = file.checked` makes sure nothing else can change what it
  holds, so each time around a loop it copied everything inside, which took
  most of the time of a whole check. **Fixed**: the copy is remembered, and
  used again until something in it changes.
