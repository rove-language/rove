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
| 3. C output | tree to C, with the same runtime | `translator/` | every example prints its `.out` | next |
| 4. bootstrapping | the compiler compiles itself | | building it twice gives the same C | |

## The files

| File | What it is |
| --- | --- |
| `problems.rv` | mistakes, the `Error:` report with `^` marks, and "did you mean" |
| `tokens.rv` | the tokenizer |
| `parser.rv` | the shapes of the syntax tree, and the parser that builds it |
| `show.rv` | prints a tree back out as fully bracketed Rove |
| `lower.rv` | turns named sections into functions |
| `catalog.rv` | every built-in, its settings and the methods on values; made from `library/src/catalog.rs` by `library/examples/catalog_rv.rs`, never by hand |
| `checker.rv` | finds mistakes in a tree before it runs: unknown names, wrong settings, `let` values changed, calls with the wrong arguments, and the rest of what `rove check` reports |
| `load.rv` | reads a file and every module it uses, in order, and checks each one; finds libraries the way `rove` does |
| `read.rv` | the `read` program, the Rove twin of `rove-read` |
| `check.rv` | the `check` program, the Rove twin of `rove check` |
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
target/release/rove test selfhost/show.rv
```

## What Rove was missing

Writing a compiler is a big program, and it shows where Rove is
awkward. Each of these is noted here when found, and fixed in Rove when
the fix is clear.

- **Counting up to a number that might be smaller.** `for i in 1...n`
  counts *down* when `n` is 0, so loops that may run zero times use
  `while`. (Noted, not changed yet.)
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
