# reader

The reader turns Rove source code into a syntax tree. It's the first stage
of the compiler: everything after it (checker, settings, translator) works
on the tree, never on raw text.

```
cargo run --bin rove-read -- examples/report.rv
cargo run --bin rove-read -- --tokens examples/hello.rv
cargo test
```

`rove-read` prints the tree back as Rove with every operator in brackets,
so you can see how a line was understood:

```
$ cat sum.rv
print(1 + 2 * 3)
$ cargo run -q --bin rove-read -- sum.rv
print((1 + (2 * 3)))
```

## Where things are

Roughly in the order the code runs:

| File | What it does |
| --- | --- |
| `src/lexer.rs` | Splits text into tokens. Turns indentation into `Indent`/`Dedent`. |
| `src/token.rs` | The token type and the list of keywords. |
| `src/parser.rs` | Builds the tree from tokens. One method per statement and per precedence level. |
| `src/parser/text.rs` | Text in quotes: escapes and `{slots}`. |
| `src/ast.rs` | The tree itself. Start here if you're writing a later stage. |
| `src/show.rs` | Prints a tree back as Rove. |
| `src/error.rs` | Error reports and the "did you mean" helper. |
| `src/tags.rs` | The brackets around settings tags. |

## Settings tags

A tag is `<name: value, ...>` after a call or value: `sort(x) <order: high_first>`.
The parser stores it as `ExprKind::Tagged`. A function declares its own
settings with `fn greet(name) <style: friendly | formal = friendly>:`, and
`using sort <method: quick>` sets one for a whole file or block.

The bracket style isn't final. Both brackets are constants in `src/tags.rs`,
and nothing else in the reader spells them out, so trying `[ ]` or `#{ }`
means changing two lines.

## Errors

Errors are meant to be read by beginners. Each one has a plain sentence,
the line and column, and where possible a fix or a "did you mean":

```
Error: I don't know what "retrun" means at the start of this line.
  --> area.rv, line 2
   |
 2 |     retrun w * h
   |     ^^^^^^ did you mean "return"?
```

If you hit a confusing message, that's a bug worth fixing.

## Adding syntax

1. If it needs a new keyword or symbol, add it in `token.rs` or `lexer.rs`.
2. Add a node to `ast.rs`.
3. Parse it in `parser.rs`, at the right precedence level.
4. Print it in `show.rs`.
5. Add a test in `src/parser/tests.rs`. The `shown(...)` helper reads code and
   prints it back, so most tests are one line.

## Not yet

From the design doc: named sections (`<name>:`), `set`, `match`, types,
maybe-values, `spawn`/`await`, tests, imports, and units like `5s`.

For what happens after reading, see [docs/compiler.md](../docs/compiler.md).
