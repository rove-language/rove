# Values and kinds

Every value has a *kind*. `kind(x)` gives it as text.

| Kind | Values | Written |
| --- | --- | --- |
| `number` | whole numbers and decimals | `42`, `2.5` |
| `text` | a sequence of Unicode characters | `"hi"` |
| `bool` | `true` and `false` | `true` |
| `nothing` | only `nothing` | `nothing` |
| `list` | an ordered sequence of values | `[1, "a"]` |
| `dict` | keys and values, in the order added | `{"a": 1}` |
| *a type's name* | a record made from a `type` | `Point(1, 2)` |
| `function` | a function, built-in or your own | `fn(x) = x` |
| `result` | `ok(value)` or `err(why)` | `ok(5)` |
| `pointer` | a pointer from C | (from a `c fn`) |

```rove
type Point:
    x: number
    y: number
print(kind(1), kind("a"), kind(true), kind(nothing), kind([]), kind({}))
print(kind(Point(0, 0)), kind(print), kind(ok(1)))
```

```output
number text bool nothing list dict
Point function result
```

## Numbers

A number is either a **whole number** (a 64-bit signed integer, from
-9223372036854775808 to 9223372036854775807) or a **decimal** (a 64-bit
IEEE 754 floating point number). Which one is decided automatically:

- Whole numbers stay whole under `+`, `-`, `*` and `%`.
- `/` gives a whole number when the division is exact, and a decimal
  otherwise: `8 / 2` is `4`, `7 / 2` is `3.5`.
- Any calculation with a decimal gives a decimal.
- A whole-number calculation whose answer doesn't fit stops the program;
  it never wraps around.
- Dividing by zero stops the program.

Whole numbers and decimals compare by value: `1 == 1.0` is `true`.

**Display.** A whole number prints all its digits. A decimal is rounded to
10 decimal places and then shown as briefly as possible; a decimal that is
whole prints without a point. A decimal below 0.0001 shows its first 10
digits instead, so it never looks like 0. Very large or small decimals use
exponent form, like `9.223372036854776e+19` or `1e-11`, which can be written
in a program too. The `digits` setting fixes the number
of places (see [Text formatting](../library/text-format.md)).

```rove
print(7 / 2, 8 / 2, 0.1 + 0.2, 1 / 3, 2.5 * 2)
```

```output
3.5 4 0.3 0.3333333333 5
```

## Text

Text is immutable: methods give back new text. Positions count
*characters* (Unicode code points) from 0, so `"héllo".length` is 5.
`t[n]` is a one-character text; negative positions count from the end.

## Truth

Where a condition is needed (`if`, `while`, `and`, `or`, `not`), the values
`false`, `nothing`, `0`, `""`, `[]`, `{}` and every `err(...)` count as false.
Every other value counts as true, also `ok(0)`.

## Equality and order

`==` compares by value, deeply: two lists are equal when they have equal
items in the same order; two dictionaries when they have the same keys
with equal values; two records when they are the same type with equal
fields; two results when they are both `ok` (or both `err`) with equal
values. Values of different kinds are never equal: `0 == false` and
`1 == "1"` are `false`.

`<`, `<=`, `>` and `>=` compare numbers by value, text by character
codes (so `"B" < "a"`), and lists item by item.

## `let`, `var` and sharing

Lists, dictionaries and records are *containers*: values with parts that
can change. Rove passes containers around without copying them, and uses
`let` and `var` to keep that safe:

1. A container held by a `let` name never changes, including its parts and
   the containers inside it. Changing it is an error before running when
   Rove can see it, and a stop when it can't. Giving it to a function that
   always changes it is a mistake too; when the function only sometimes
   does, `rove check` shows a note.
2. `var b = a`, where `a` is a `var` container, makes `b` the *same*
   container. Changes through either name are seen by both.
3. `let b = a`, where `a` is a `var` container, makes `b` a locked copy of
   `a` as it is now. Later changes to `a` don't reach `b`.
4. `var b = a`, where `a` is a `let` container, makes `b` a new, unlocked
   copy, all the way down. So does `b = a`, and making a record straight
   into a `var`, like `var team = Team(a)`.
5. Passing a container to a function shares it. The function can change it
   only if it was `var`.
6. `sort` changes a `var` list in place, and gives back a sorted copy of a
   `let` list. On a line of its own it can only mean the first, so there a
   `let` list stops the program.

```rove
var live = [1, [2]]
let snap = live
var same = live
same.add(3)
live[1].add(9)
print(live, snap, same)

let fixed = [[1], [2]]
var mine = fixed
mine[0].add(7)
print(fixed, mine)
```

```output
[1, [2, 9], 3] [1, [2]] [1, [2, 9], 3]
[[1], [2]] [[1, 7], [2]]
```

A copy takes longer the bigger the container is. To put a big list aside and
take it back later, over and over, hold it with `var` (`var saved = live`):
then nothing is copied.

## Memory

Memory is managed by a garbage collector: values live as long as something
can reach them. (Other choices per value are planned; see
[Status](../status.md).)
