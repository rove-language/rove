# Errors

Rove has three kinds of problem, and keeps them apart.

## Mistakes found before running: `Error:`

Before running, Rove reads and checks the whole program and all the
libraries it uses. If it finds a mistake, it prints a report starting with
`Error:` and runs nothing. The exit code is 1. Reports show the file, line
and column, the line itself with `^` under the spot, and usually a `Fix:`
or a "did you mean".

```rove error
let fruits = ["apple", "kiwi"]
for fruit in fruits:
    print(frut)
```

```output
Error: I don't know anything called "frut".
  --> main.rv, line 3
   |
 3 |     print(frut)
   |           ^^^^ did you mean "fruit"?
```

The checks cover the shape of the code (indentation, colons, brackets,
`=` for `==`), names (unknown, made twice, keywords and built-in names),
`let` values that are changed, the number of values in calls, settings,
record fields, `match` cases, `break`/`continue`/`return`/`?` in the wrong
place, `use` lines, and type mistakes Rove can be sure of, like adding
text to a number.

## Stops while running: `Stopped:`

When a running program meets something impossible, it stops with a report
starting with `Stopped:`, pointing at the line (and the section, if it's
in one), and exits with code 1. What it printed before is kept.

Things that stop a program include: a list position or text position out
of range, a missing dictionary key, a whole number too big, dividing by
zero, `number()` on text that isn't a number, changing a `let` container
through another name, a `match` that no case fits, a function that calls
itself without end, a name used before the line that makes it has run, a
file that can't be read, a C value that doesn't fit its C type, and
`stop(message)`.

```rove stops
let colours = ["red", "green", "blue"]
print(colours[3])
```

```output
Stopped: there's no item at position 3. It has 3 items, at positions 0 to 2.
  --> main.rv, line 2
   |
 2 | print(colours[3])
   |              ^

  Fix: positions start at 0, so the last one is length - 1.
```

## Errors as values: results

A function that can fail in an expected way gives back a *result*:
`ok(`*value*`)` or `err(`*why*`)`. *why* can be any value; text is usual.

- `match` takes a result apart with `ok(v) =>` and `err(e) =>`.
- `?` after a result gives the value of an `ok`, or returns the `err` from
  the current function. It also returns `nothing` when the value is
  `nothing`. See [Expressions](expressions.md#section).
- `attempt(f)` runs the function `f`. If it stops, `attempt` gives back
  `err(`*the stop's message*`)`. If it returns a result, `attempt` gives
  back that result as it is; any other value `v` comes back as `ok(v)`. `attempt(f) <place: shown>` ends
  the message with the file and line where it stopped.
- A result that can be `err(...)` can't be thrown away. A line that only
  calls a function that can fail is a mistake found before running, and so
  is keeping its result in a name nothing reads. `let _ = f()` ignores it on
  purpose. A function can fail when it returns `err(...)`, or the result of
  a function that can, or passes one on with `?`. When the checker can't
  know which function is called, the program stops there if the result is
  an `err(...)`.
- Results compare with `==`, so tests can `expect f() == err("...")`.

```rove
fn half(n):
    if n % 2 != 0:
        return err("{n} is odd")
    return ok(n / 2)

fn quarter(n):
    let h = half(n)?
    return half(h)

print(quarter(8), quarter(6))
print(attempt(fn() = number("x")), attempt(fn() = half(3)), attempt(fn() = 5))
```

```output
ok(2) err("3 is odd")
err("\"x\" is not a number.") err("3 is odd") ok(5)
```

There are no exceptions in Rove.
