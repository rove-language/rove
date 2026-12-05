# Contributing to Rove

Thank you for wanting to help! Rove is young, so every contribution makes a
real difference, and you don't need to be an expert. Fixing a confusing
sentence in the docs is just as welcome as a compiler change.

By taking part you agree to follow our [Code of Conduct](CODE_OF_CONDUCT.md).

## Ways to help

- **Try Rove and tell us what confused you.** Open an issue. "I expected X
  and got Y" is the most useful bug report there is.
- **Answer questions** in [Discussions](https://github.com/rove-language/rove/discussions).
- **Fix docs and examples.** The book and docs live in `book/` and `docs/`.
- **Pick up a `good first issue`.** These are small, well-described tasks
  with a mentor ready to help.
- **Build something in Rove** and share it in the "Show and tell"
  discussion. Real projects are the best way to find what's missing.

## Setting up

You need Rust (`cargo`) and a C compiler (`cc`, `clang` or `gcc`).

```console
$ git clone https://github.com/rove-language/rove
$ cd rove
$ cargo build --release
$ cargo test
$ ./target/release/rove test examples
```

If all of these pass, you're ready. `docs/compiler.md` is a guided tour of
the compiler, in the order that's easiest to read.

## Making a change

1. **Find or open an issue first** for anything bigger than a typo, and say
   you're working on it, so two people don't do the same work.
2. **Make a branch** from `main`.
3. **Add a test.** Every change needs one: a `test` block, a `.rv` file with
   a `.out` next to it, or a Rust test.
4. **Run the checks** above, plus `cargo fmt`.
5. **Open a pull request** that says what changed and why. Link the issue.
6. **Sign off your commits** with `git commit -s`. This adds a
   `Signed-off-by` line, which says you wrote the change (or have the right
   to send it) and agree to offer it under Rove's licenses. See the
   [Developer Certificate of Origin](https://developercertificate.org/).

A Maintainer will review your pull request, usually within a few days. It's
normal to be asked for changes; it isn't a judgement on you.

## Style

- **Error messages** say what went wrong, point at the exact spot, and end
  with a `Fix:` line. Write them for a student who has never seen Rove.
- **Docs** use plain English and short sentences. Every Rove example in the
  docs is run by the test script, and its output must be exactly what Rove
  prints.
- **Defaults** should be what most people want. Settings are for the rest.

## Proposing a language change

New syntax, new settings, new libraries and anything that breaks existing
code need a short proposal first. Open a Discussion in the **Proposals**
category with:

```markdown
## Summary
One paragraph: what you want to add or change.

## Example
Rove code before and after.

## Why
What problem does this solve? Who needs it?

## Settings and defaults
What's the default? Which parts can be tuned with a settings tag?

## What it breaks
Does any existing code stop working?

## Other ideas
What else did you consider?
```

A change that breaks code in a **settled** part of Rove (see
[STABILITY.md](STABILITY.md)) also needs a **Breaking** entry in the
changelog and a checker message for the old way, with a `Fix:` line. If
your change has to edit an existing `.out` file, or an output block in
the book or docs, it is breaking: say so.

Anyone can comment. The project's Guide makes the final decision and
writes down why. See [GOVERNANCE.md](GOVERNANCE.md).

## Credit

Every contributor is thanked by name in the release notes. Regular
contributors may be invited to become Reviewers, then Maintainers of an
area they care about.
