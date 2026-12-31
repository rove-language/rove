# Appendix A: Keywords and Operators

## Keywords

These words have special meanings in Rove, so they can't be used as names.

| Keyword | Meaning | Chapter |
| --- | --- | --- |
| `let` | make a name whose value stays the same | 3 |
| `var` | make a name whose value can change | 3 |
| `fn` | make a function, named or not | 4 |
| `return` | end a function (or section) and give back a value | 4 |
| `if`, `else` | decide which code runs (`else if` for more choices) | 3 |
| `for`, `in` | run code once for each item | 3 |
| `while` | run code as long as something is true | 3 |
| `break` | leave a loop now | 3 |
| `continue` | skip to the next time round a loop | 3 |
| `and`, `or`, `not` | combine true/false values | 3 |
| `true`, `false` | the two true/false values | 3 |
| `nothing` | the value meaning "no value" | 3, 10 |
| `match` | pick the first pattern that fits a value | 8 |
| `type` | describe the shape of a record | 7 |
| `using` | set a setting for a block, the rest of a file, or a section | 5, 9 |
| `use` | bring in a library or package; `use c` for C headers | 12, 16 |
| `test` | a test block, run by `rove test` | 11 |
| `for any` | after a test's name: a test about whatever values these are | 11 |
| `expect` | a check inside a test | 11 |
| `pretend` | in a test, gives a function another job until the test ends | 11 |
| `it` | the incoming value in a pipeline section | 9 |
| `settings` | a function's own settings, as `settings.name` | 5 |
| `c` | in `use c` and `c fn`, for calling C | 16 |
| `server` | in `server fn`, a function whose code a page never gets | 18 |
| `spawn` | starts a call as a task, and goes on | 15 |
| `await` | waits for a task, or a list of them | 15 |
| `as` | gives a C function another name in Rove | 16 |

This word is saved for a part of Rove that is planned but not built
yet, so it can't be used as a name either. Saving it now means a
program written today won't break when it arrives.

| Saved word | Kept for |
| --- | --- |
| `import` | reading C headers and Python libraries directly |

The names of built-in functions (`print`, `sort`, `average`, ...) can't be
used for your own functions either, so that a reader always knows what they
mean. Appendix C lists them.

## Operators and symbols

| Symbol | Meaning | Example |
| --- | --- | --- |
| `+` | add numbers; join text, lists or dictionaries | `a + b`, `"a" + "b"` |
| `-` | subtract; negative | `a - b`, `-x` |
| `*` | multiply | `a * b` |
| `/` | divide (gives a decimal when needed) | `7 / 2` is `3.5` |
| `%` | remainder | `7 % 3` is `1` |
| `==`, `!=` | equal, not equal | `a == b` |
| `<`, `<=`, `>`, `>=` | comparisons | `age >= 18` |
| `or else` | another value, when the first failed or is `nothing` | `half(7) or else 0` |
| `=` | store a value | `var x = 1` |
| `+=`, `-=`, `*=`, `/=` | update a `var` | `count += 1` |
| `...` | a range, both ends included; in patterns, "the rest" | `1...10`, `[first, ...rest]` |
| `\|>` | pipe a value into the next call as its first value | `xs \|> sort()` |
| `=>` | separates a pattern from its code in `match` | `0 => "zero"` |
| `\|` | several choices in a pattern or a setting | `"a" \| "b"` |
| `_` | a pattern that fits anything | `_ => ...` |
| `?` | take the value out of `ok`, or pass `err`/`nothing` up | `read(path)?` |
| `<name: value>` | a settings tag | `sort(xs) <order: high_first>` |
| `<name>:` | names the section under it | `<setup>:` |
| `<name>` | runs a section, or uses it as a pipeline step | `<setup>` |
| `{ }` in text | a slot that shows a value | `"Hi {name}"` |
| `{ }` elsewhere | a dictionary | `{"a": 1}` |
| `[ ]` | a list, or a position or key | `[1, 2]`, `xs[0]`, `d["a"]` |
| `.` | a field, a method, or a library's name | `p.name`, `s.trim()`, `math.pi` |
| `:` | starts a block; separates a field from its kind | `if x:`, `name: text` |
| `->` | the C type a `c fn` gives back | `c fn f(x: int) -> int` |
| `#` | a comment to the end of the line | `# note` |

## Order of operations

From first to last:

1. calls, `[ ]`, `.` and `?`
2. `-x` (negative)
3. `*`, `/`, `%`
4. `+`, `-`
5. `...` (ranges), so `0...n - 1` means `0...(n - 1)`
6. comparisons: `==`, `!=`, `<`, `<=`, `>`, `>=` (which can't be chained)
7. `not`, so `not a == b` means `not (a == b)`
8. `and`
9. `or`

A `|>` pipeline step takes the value of everything before it.

Parentheses change the order, and are always a good idea when a reader
might wonder.

## Text escapes

| Write | To get |
| --- | --- |
| `\n` | a new line |
| `\t` | a tab |
| `\r` | a carriage return |
| `\"` | a double quote |
| `\\` | a backslash |
| `\{`, `\}` | real curly braces |
| `\u{2713}` | the character with that Unicode number (hexadecimal) |
