# Statements

## `let` and `var`

> `let` *name* [`:` *kind* [`or nothing`]] `=` *expression*
> `var` *name* [`:` *kind* [`or nothing`]] `=` *expression*

Make a name. A `let` name can't be given a new value, and a container it
holds can't change (see [Values](values.md#let-var-and-sharing)). A `var`
name can. A name can be made only once in the same block; a block inside
can make its own name that hides an outer one.

A name can say what it holds, with the same [kinds](types.md#making-a-type)
as a type's field. It's seldom needed, since Rove works out most of it. It
helps when a value comes from outside, or when a `var` starts out as
`nothing`:

```rove
var best: number or nothing = nothing
for score in [12, 31, 7]:
    if best == nothing or score > best:
        best = score
print(best)
```

```output
31
```

A `var` that says what it holds keeps to it. Another kind of value is a
mistake before running where Rove can tell, and otherwise the program stops
there.

A name must be made before the line that uses it runs. Functions and
sections are the exception: they can be used above the line that makes
them.

## Assignment

> *target* `=` *expression*
> *target* `+=` *expression* (also `-=`, `*=`, `/=`)

*target* is a `var` name, a position `xs[i]`, a key `d[k]`, or a field
`p.name`. Rove has no multiple assignment (`a, b = b, a`).

## `if`

> `if` *condition* `:` *block*
> [`else if` *condition* `:` *block*] ...
> [`else` `:` *block*]

Runs the block of the first condition that is true (see
[Truth](values.md#truth)), or the `else` block. Writing `=` where `==` is
meant is reported.

## `for`

> `for` *name* `in` *expression* `:` *block*

Runs the block once for each item of a list (or range), each character of
a text, or each key of a dictionary, in order. Each time round gets its
own *name*, so functions made in the block keep their own value.

## `while`

> `while` *condition* `:` *block*

Runs the block as long as the condition is true.

## `break` and `continue`

`break` leaves the innermost loop. `continue` starts its next time round.
Either outside a loop is an error.

## `return`

> `return` [*expression*]

Ends the function (or [section](sections.md)) it's in, giving back the
value, or `nothing`. Outside a function or section it's an error.

## `match`

> `match` *expression* `:`
> &nbsp;&nbsp;&nbsp;&nbsp;*pattern* [`if` *condition*] `=>` *line* or *block*
> &nbsp;&nbsp;&nbsp;&nbsp;...

Tries each case from top to bottom and runs the first whose pattern fits
and whose `if` condition (if any) is true. If none fits, the program stops
with the value that didn't fit. `match` is a statement, not an
expression.

| Pattern | Fits |
| --- | --- |
| a number, text, `true`, `false` or `nothing` | a value equal to it |
| *a*`...`*b* | a number from *a* to *b*, inclusive |
| *p* `\|` *q* | anything either pattern fits |
| `_` | anything |
| *name* | anything, and names it (a new name, never a comparison) |
| `[`*p*`, `*q*`]` | a list of exactly that many items, each fitting its pattern |
| `[`*p*`, ...`*rest*`]` | a list with at least the items before `...`; *rest* names a list of the others (`...` alone names nothing) |
| *Type*`(`*field*`: `*p*`, ...)` | a record of that type whose named fields fit |
| *Type*`(`*field*`, ...)` | a record of that type, naming the listed fields |
| `ok(`*p*`)`, `err(`*p*`)` | a result of that kind whose value fits |

Mistakes caught before running include: a case after `_` or another
case that fits everything, the same value or name twice, a range whose
ends are reversed, a name that hides one already in use (write
`n if n == limit` to compare), and a pattern of the wrong kind for the
value.

```rove
type Point:
    x: number
    y: number

fn describe(v):
    match v:
        0 => return "zero"
        1...9 => return "small"
        "a" | "b" => return "early letter"
        [] => return "empty list"
        [first, ...rest] if rest.length > 1 => return "long list from {first}"
        [x, y] => return "pair {x},{y}"
        Point(x: 0) => return "on the y axis"
        Point(x, y) => return "point {x},{y}"
        ok(n) => return "ok {n}"
        n if n > 100 => return "big"
        _ => return "something else"

for v in [0, 5, "b", [], [1, 2, 3], [1, 2], Point(0, 4), Point(2, 3), ok(1), 500, 50]:
    print(describe(v))
```

```output
zero
small
early letter
empty list
long list from 1
pair 1,2
on the y axis
point 2,3
ok 1
big
something else
```

## `use`

> `use` *name*
> `use c` *"header.h"* [`<link: `*library*`>`]

Brings in a library. `use` lines go before any other code. See
[Libraries and packages](modules.md) and [Calling C](c.md).

## `using`

> `using` *function* *settings*
> `using` *function* *settings* `:` *block*
> `using` *function* *settings* `in <`*section*`>`

Sets settings for every call of *function* in the rest of the file, in the
block, or in the section. See [Settings](settings.md).

## `test` and `expect`

> `test` *"name"* `:` *block*
> `test` *"name"* `for any` *name*[`:` *kind*]`,` ... `:` *block*
> `expect` *condition*

A test block runs only under `rove test`. Each `expect` checks that its
condition is true; a false one fails the test and shows the values
involved. See [Testing](../using/testing.md).

With `for any`, the test is about every value the names can have. It may start
with `needs` lines, which leave values out. Rove proves it or tries it with
made-up values: see [Tests for any
values](../using/testing.md#tests-for-any-values).

## `pretend`

> `pretend` *function* `(` *parameters* `)` `:` *block* \
> `pretend` *function* `(` *parameters* `)` `=` *value*

Inside a test, makes *function* do something else from that line until the
test ends, wherever it's called from. *function* is one of a library or a
package, like `files.read`, one from the top level of the file, or `input`.
See [Testing](../using/testing.md#pretend).

## `needs` and `promises`

> `needs` *condition* \
> `promises` *condition*

Lines at the top of a function, before its other lines. A `needs`
condition is checked when the function is called, and can use the
parameters. A `promises` condition is checked when it gives back a value,
and can also use that value, as `result`.

```rove
fn sale_price(price, percent):
    needs price >= 0 and percent >= 0
    promises result <= price
    return price - price * percent / 100

print(sale_price(80, 25))
```

```output
60
```

A condition that isn't true stops the program. For `needs` the report
points at the call; for `promises`, at the promise. A condition with `and`
is checked, and reported, one part at a time.

An `err(...)` isn't held to the promises, and for `ok(value)` they're about
the value inside. In a function with promises, the parameters keep their
values, and none can be called `result`. A promise can't use the
function's `settings` or names made inside it.

Both words are ordinary names anywhere else. `rove test` looks for values
that break promises: see [Testing](../using/testing.md#needs-and-promises).

## Expression statements

Any call can be a statement on its own: `print(x)`, `items.add(1)`.
A named section's name on its own line runs it: `<setup>`.
