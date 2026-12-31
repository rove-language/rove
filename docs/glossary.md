# Glossary

**block**
: The indented lines under a line that ends in `:`. A block belongs to the
  line above it: an `if`, a loop, a function, a `match` case, a section.

**built-in**
: A function that's always there without `use`, like `print` or `sort`.
  See [Built-in functions](library/builtins.md).

**check, checker**
: The stage that reads your whole program before running it and reports
  mistakes with `Error:`. `rove check` runs only this stage.

**closure**
: A function that keeps hold of values from where it was made, even after
  that function has finished.

**default**
: The value a parameter or setting has when the caller doesn't give one.

**design**
: Rove's design document, which describes the whole language, including
  parts that aren't built yet. See [Status](status.md).

**field**
: A named part of a record, like `name` in `Player(name: "Zed")`.

**garbage collector**
: The part of a running Rove program that hands back memory no value uses
  any more.

**kind**
: What sort of value something is: `"number"`, `"text"`, `"list"`, and so
  on. `kind(x)` gives it.

**library**
: Code you bring in with `use`: built-in (`math`), the standard library
  written in Rove (`cli`), your own file, or a package.

**named section**
: A part of a program with a name, written `<name>:` with a block under
  it. See [Sections](reference/sections.md).

**nothing**
: The value that means "no value here".

**package**
: A library in its own folder, added to a project with `rove add`. See
  [Packages](packages/index.md).

**parameter**
: A name in a function's parentheses, for a value the caller gives.

**pipeline**
: A chain of calls joined with `|>`, where each value flows into the next
  call as its first value.

**record**
: A value made from a `type`, with named fields.

**result**
: `ok(value)` or `err(why)`: what a function that can fail gives back.

**settings tag**
: Angle brackets with `name: value` pairs after a call, a value in a text
  slot, or a `using`, which change how that one thing behaves:
  `sort(xs) <order: high_first>`. See [Settings](reference/settings.md).

**slot**
: Curly braces inside text, which show a value: `"Hi {name}"`.

**stop**
: What happens when a running program hits something impossible: it ends
  with a `Stopped:` report pointing at the line.

**standard library**
: The libraries written in Rove that come with it: `process`, `cli`,
  `compare` and `http`.
