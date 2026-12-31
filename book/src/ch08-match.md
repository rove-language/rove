# Pattern Matching with `match`

A long chain of `if`/`else if` that compares one value against many
possibilities gets hard to read. `match` does the same job more clearly: it
checks a value against a list of *patterns*, and runs the first case that
fits. Patterns can do much more than compare, too: they can take lists and
records apart and give names to the pieces.

## The basics

```rove
fn advice(weather):
    match weather:
        "sun"           => return "Go outside"
        "rain" | "snow" => return "Take a coat"
        _               => return "Check the sky"

for w in ["sun", "snow", "fog"]:
    print("{w}: {advice(w)}")
```

```output
sun: Go outside
snow: Take a coat
fog: Check the sky
```

Each case is a pattern, then `=>`, then what to do. Rove tries the cases
from top to bottom and runs only the first one that fits.

- A value like `"sun"` fits when the value is equal to it.
- `|` lists several choices: `"rain" | "snow"` fits either.
- `_` fits anything. It's the "everything else" case, so it goes last.

A case can be followed by a single line, as above, or by an indented block:

```rove
let level = 3
match level:
    1 => print("easy")
    3 =>
        print("hard")
        print("good luck!")
    _ => print("medium")
```

```output
hard
good luck!
```

## When no case fits

If no case fits, the program stops and tells you which value slipped
through, so a forgotten case never goes unnoticed:

```rove stops
let day = "Sunday"
match day:
    "Saturday" => print("weekend")
    "Monday" => print("week")
```

```output
Stopped: no case in this match fits "Sunday".
  --> main.rv, line 2
   |
 2 | match day:
   | ^^^^^

  Fix: add a case for it, or one that fits everything else:  _ => ...
```

Rove also catches cases that could never run, like a case after `_`, before
the program starts.

## Ranges, names and conditions

A range fits any number between its two ends. A plain name fits anything,
and gives the value that name inside the case. `if` after a pattern adds a
condition:

```rove
fn grade(score):
    match score:
        90...100 => return "A"
        80...89  => return "B"
        n if n < 0 =>
            print("  (a score can't be below 0: {n})")
            return "?"
        _ => return "keep going"

print(map([95, 85, 40, -3], grade))
```

```output
  (a score can't be below 0: -3)
["A", "B", "keep going", "?"]
```

A name in a pattern always makes a *new* name. It never compares with an
existing one. Because that's an easy mistake to make, Rove points it out:

```rove error
let limit = 5
match 7:
    limit => print("over the limit")
```

```output
Error: "limit" already means something here, but a name on its own as a case fits everything and makes a new limit.
  --> main.rv, line 3
   |
 3 |     limit => print("over the limit")
   |     ^^^^^

  Fix: to compare with it, write:  n if n == limit => ...
```

## Taking lists apart

List patterns fit lists of a certain shape, and name their items:

```rove
fn summary(items):
    match items:
        []               => return "nothing"
        [one]            => return "just {one}"
        [first, ...rest] => return "{first} and {rest.length} more"

print(summary([]))
print(summary(["tea"]))
print(summary(["tea", "jam", "bread"]))
```

```output
nothing
just tea
tea and 2 more
```

- `[]` fits an empty list.
- `[one]` fits a list of exactly one item, and calls it `one`.
- `[first, ...rest]` fits a list of one or more: `first` is the first item,
  and `rest` is a list of the others. `...` on its own, without a name,
  means "and any number of other items".

Patterns can contain values and `_`, which makes `match` a neat way to
check several things at once. Here's FizzBuzz again, matching two
remainders together:

```rove
for i in 1...15:
    match [i % 3, i % 5]:
        [0, 0] => print("FizzBuzz") <end: space>
        [0, _] => print("Fizz") <end: space>
        [_, 0] => print("Buzz") <end: space>
        _      => print(i) <end: space>
print("")
```

```output
1 2 Fizz 4 Buzz Fizz 7 8 Fizz Buzz 11 Fizz 13 14 FizzBuzz
```

## Looking inside records

A pattern with a type's name fits records of that type, and can check or
name their fields:

```rove
type Point:
    x: number
    y: number

fn where_is(p):
    match p:
        Point(x: 0, y: 0)     => return "at the origin"
        Point(x: 0)           => return "on the y axis"
        Point(x, y) if x == y => return "on the diagonal, at {x}"
        Point(x, y)           => return "at ({x}, {y})"

for p in [Point(0, 0), Point(0, 7), Point(2, 2), Point(5, 1)]:
    print(where_is(p))
```

```output
at the origin
on the y axis
on the diagonal, at 2
at (5, 1)
```

`Point(x: 0)` fits any `Point` whose `x` is 0, whatever its `y` is.
`Point(x, y)` names both fields. A bare name in a record pattern must be
one of the type's field names, and Rove checks that it is. To give a field a
different name, write `field: new_name`, as `Rect(width: w, height: h)`
does below.

This is especially useful when a list holds records of different types:

```rove
type Circle:
    radius: number

type Rect:
    width: number
    height: number

fn area(shape):
    match shape:
        Circle(radius)              => return 3.14159 * radius * radius
        Rect(width: w, height: h)   => return w * h

for shape in [Circle(1), Rect(2, 3)]:
    print("{kind(shape)}: {area(shape) <digits: 2>}")
```

```output
Circle: 3.14
Rect: 6.00
```

## `match` on results

In Chapter 2 you saw `match` take apart the result of `attempt`. The
patterns `ok(value)` and `err(why)` fit the two kinds of result, and they
can have conditions like any other pattern:

```rove
fn check(result):
    match result:
        ok(n) if n > 100 => print("a big success: {n}")
        ok(n)            => print("success: {n}")
        err(why)         => print("failed: {why}")

check(ok(500))
check(ok(5))
check(err("no network"))
```

```output
a big success: 500
success: 5
failed: no network
```

Chapter 10 is all about results.

## `break`, `continue` and `return` in cases

Inside a loop, a case can `break` or `continue` the loop, and inside a
function, a case can `return`:

```rove
for v in [1, 2, 3, 4, 5]:
    match v:
        2 => continue
        4 => break
        n => print(n)
```

```output
1
3
```

## `match` or `if`?

Use `match` when you're asking "which of these shapes is this value?" and
`if` when you're checking conditions that aren't about one value. A good
sign you want `match` is an `if` chain where every line starts
`if x == ...`.

## Summary

`match` checks a value against patterns, top to bottom, and runs the first
that fits. Patterns can be values, choices with `|`, ranges, names, `_`,
lists with `...rest`, records with their fields, and `ok`/`err` results,
and any of them can add an `if` condition. When nothing fits, the program
stops and tells you.
