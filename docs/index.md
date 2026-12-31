# Rove documentation

Welcome to the documentation for **Rove**, the language that reads like
Python and runs like C. Everything works with sensible defaults, and when
you need more control, you change one setting on one thing with a
*settings tag*:

```rove
var scores = [88, 42, 97, 65]
sort(scores) <order: high_first>
print("Top score: {scores[0]}, average {average(scores) <digits: 1>}")
```

```output
Top score: 97, average 73.0
```

## Where to start

| | |
| --- | --- |
| **[The Rove Book](using/book.md)** | Learn Rove from your first program to calling C. Start here if you're new. |
| **[Language Reference](reference/index.md)** | The exact rules of the language: syntax, values, statements, settings. |
| **[Library Reference](library/index.md)** | Every built-in function and every library that comes with Rove. Keep this one open while you code. |
| **[Packages](packages/index.md)** | Rove's packages, each in its own folder, added with `rove add`: harbor, cellar, clockwork, page, wire, kit, motion, shape, markdown, chart, robot and robot_sim. |
| **[Using Rove](using/index.md)** | Installing Rove, and the `rove` command: run, build, check, test, time, add. |
| **[Status](status.md)** | What's built today and what's coming next. |
| **[Glossary](glossary.md)** | The words these docs use, in plain English. |

## Quick links

- [Built-in functions](library/builtins.md): `print`, `sort`, `map`, `filter`, ...
- [Text, lists and dictionaries](library/types.md): every method
- [Settings tags](reference/settings.md): how settings are found, closest first
- [Patterns in `match`](reference/statements.md#match)
- [Errors and results](reference/errors.md)
- [The `rove` command](using/rove-command.md)

## About these docs

Every Rove example in these docs is compiled and run with the current Rove
compiler, and the output shown is exactly what it printed. The script that
checks them is `tools/test_examples.py` in the docs folder.

Rove is young. Pages say clearly when something is planned but not built
yet, and [Status](status.md) lists those things in one place.
