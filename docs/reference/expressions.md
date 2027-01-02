# Expressions

## Precedence

Operators, from tightest to loosest:

| Level | Operators | Notes |
| --- | --- | --- |
| 1 | calls `f(...)`, positions `x[i]`, `.` fields and methods, `?` | |
| 2 | `-x` | negation |
| 3 | `*` `/` `%` | |
| 4 | `+` `-` | |
| 5 | `...` | ranges: `0...n - 1` is `0...(n - 1)` |
| 6 | `==` `!=` `<` `<=` `>` `>=` | can't be chained |
| 7 | `not` | `not a == b` is `not (a == b)` |
| 8 | `and` | |
| 9 | `or` | |
| 10 | `\|>` | see [Pipelines](#pipelines) |
| 11 | `or else` | see [`or else`](#or-else) |

A `|>` pipeline step takes the whole expression before it. Parentheses
group as usual.

## Arithmetic

| Operator | Meaning |
| --- | --- |
| `a + b` | add numbers; join two texts; join two lists into a new list; join two dictionaries into a new one (the second one's values win) |
| `a - b` | subtract |
| `a * b` | multiply (numbers only) |
| `a / b` | divide; whole when exact, otherwise a decimal |
| `a % b` | remainder, with the sign of `b`: `-7 % 3` is `2` |
| `-a` | negate |

A [type](types.md) can say what these do to its records.

`+` between text and a number is an error; put the number in a slot
instead. There is no `**`, `//`, `++` or unary `+`.

```rove
print(2 + 3 * 4, (2 + 3) * 4, 7 % 3, -7 % 3, "ab" + "cd", [1] + [2])
```

```output
14 20 1 2 abcd [1, 2]
```

## Comparisons and logic

`==`, `!=`, `<`, `<=`, `>` and `>=` give `true` or `false`; see
[Equality and order](values.md#equality-and-order). Writing `a < b < c` is
an error; write `a < b and b < c`.

`and` and `or` stop as soon as the answer is known, and give back one of
their two values, as in Python: `a or b` is `a` if `a` counts as true,
and `b` otherwise; `a and b` is `a` if `a` counts as false, and `b`
otherwise. That makes `or` a handy way to give a default. `not` always
gives `true` or `false`.

```rove
let nickname = nothing
print(nickname or "unknown", 5 or 0, 0 and 3, not 0)
```

```output
unknown 5 0 true
```

## Ranges

*a*`...`*b* is a list of the whole numbers from *a* to *b*, both included.
A range only counts up: when *b* is smaller than *a* it is empty, so
`for i in 0...n - 1` runs no times when `n` is 0. A range written with two
numbers that can never count up, like `3...1`, is a mistake the checker
reports. To count down, sort a range high first.

```rove
let n = 0
print(1...5, 0...0, 0...n - 1)
print(sort(1...3) <order: high_first>)
```

```output
[1, 2, 3, 4, 5] [0] []
[3, 2, 1]
```

## Positions and keys

`list[i]` and `text[i]` read the item or character at position `i`,
counted from 0; negative positions count from the end. A position outside
the list stops the program. `dict[key]` reads a value; a missing key
stops the program (use `.get(key, default)`).

## Calls

*f*`(`*a*`, `*b*`, ...)` [*settings*] calls a function with values given in
order. Records and functions made with `fn` also take them by name
(`Point(x: 1, y: 2)`).
The number of values is checked before running: too many is an error, too
few is an error unless the rest have defaults.

A settings tag after the closing parenthesis applies to this call only.
See [Settings](settings.md).

Methods are called with a dot: `name.upper()`, `items.add(4)`.
`.length` has no parentheses.

## Text slots

Inside text, `{`*expression*`}` is replaced by the value as text. A slot
can end with a settings tag for the `text` formatting settings
(`digits`, `width`, `align`): `"{price <digits: 2>}"`. On a call, a
setting the call takes goes to the call, like `digits` in
`"{round(x) <digits: 2>}"`, and the rest format the result. Text shown inside
a slot is shown plain; text inside a list or dictionary is shown with
quotes.

```rove
let names = ["Ava", "Leo"]
print("{names[0]} and {names}")
```

```output
Ava and ["Ava", "Leo"]
```

## Functions without names

`fn(`*parameters*`) = `*expression* is a function value. It can use the
names around it (see [Closures](functions.md#closures)). It is always a
single expression.

## Pipelines

*value* `|>` *f*`(`*a*`, ...)` is the call *f*`(`*value*`, `*a*`, ...)`.
The step on the right must be a call (written with parentheses) or a named
section used as a step. Settings tags apply to the step they follow.

```rove
let top = [5, 3, 9, 1]
    |> sort() <order: high_first>
    |> take(2)
print(top)
```

```output
[9, 5]
```

*value* `|> <`*section*`>` runs a section that uses `it`, with the value
as `it`, and gives back the section's last line. See
[Named sections](sections.md).

## `if` as a value

`if` *condition*`:` *a* `else:` *b* on one line is *a* when the condition is
true and *b* when it isn't. Only the side that's picked runs. The `else` is
required, and `else if` adds more questions. It goes anywhere a value goes;
inside a longer sum, put it in parentheses.

```rove
let marks = 72
let grade = if marks >= 90: "A" else if marks >= 60: "B" else: "C"
print("{grade}, {if marks >= 40: "passed" else: "failed"}")
```

```output
B, passed
```

When a side has more than one step, use the [`if` statement](statements.md#if).

## `or else`

*a* `or else` *b* is *b* when *a* is `err(...)` or `nothing`. Otherwise it is
*a*, taken out of its `ok(...)` if it has one. *b* runs only when it's needed.
Values like `0`, `""` and `false` are kept, which is the difference from `or`.

```rove
fn half(n) = if n % 2 == 0: ok(n / 2) else: err("{n} is odd")

print(half(8) or else 0, half(7) or else 0)
print({"tea": 20}.get("jam", nothing) or else "not sold")
```

```output
4 0
not sold
```

It is an error when *a* can never be a failure or `nothing`. If *b* can fail
too, the whole can: `(half(n) or else half(n + 1))?`. When *a* works, the
result is the value itself, not `ok(...)`, so a function that others `match`
on still has to give back `ok(`*value*`)`.

## `?`

*expression*`?` is allowed only inside a function. If the value is
`ok(v)`, it gives `v`. If it is `err(e)`, the function returns `err(e)`.
If it is `nothing`, the function returns `nothing`. Any other value is
given back unchanged. See [Errors](errors.md).
