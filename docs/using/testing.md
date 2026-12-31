# Testing

## Test blocks

```rove test
fn add(a, b) = a + b

test "adding works":
    expect add(2, 3) == 5
    expect add(-1, 1) == 0
```

```output
main.rv
  ok      adding works

1 passed, 0 failed
```

A `test` block holds ordinary code; its `expect` lines must be true. Tests
are skipped by `rove run`, and run by `rove test` at the point in the file
where they're written, so they can use anything made above them. Output
printed during tests is shown only for tests that fail.

A `test` with no `expect` is a mistake, because it would pass whatever the
code did. If running without stopping is the whole test, end it with
`expect true`.

A failing `expect` shows the values of both sides and the line:

```rove test exit=1
fn add(a, b) = a + b + 1

test "adding works":
    expect add(2, 3) == 5
```

```output
main.rv
  FAILED  adding works
          expected add(2, 3) == 5
            add(2, 3) is 6
          --> main.rv, line 4

0 passed, 1 failed
```

A test that stops fails with the stop's message; the others still run. To
check that something stops, use `attempt` and expect an `err`.

## Needs and promises

```rove test exit=1
fn larger(x, y):
    promises result >= x and result >= y
    if x < 10:
        return y
    return x
```

```output
main.rv
  FAILED  larger keeps its promises
          called as larger(0, -1)
          larger promises result >= x, but result is -1 and x is 0.
          --> main.rv, line 2

0 passed, 1 failed
```

[`needs` and `promises`](../reference/statements.md#needs-and-promises)
lines say what a function needs and what it gives back. `rove test` calls
each such function at the top level of the file up to 200 times with
made-up values: whole numbers, text, `true` or `false`, and lists of
numbers or text. It works out which kind each parameter takes, keeps to
what the function needs, and shows the smallest values that break a
promise, stop with a crash, or never finish. The values are the same on
every run.

A function is skipped, with the reason, if it or anything it calls can
reach outside the program (any library but `math` and `json`, `input`, C),
uses a top-level `var`, or takes more than four values.

Trying values can miss some. [`rove check`](rove-command.md#proved-promises)
proves the promises of many functions on whole numbers and lists instead, and
shows the exact values that break one.

## Output tests

`NAME.out` next to `NAME.rv` makes `rove test` run the program and check
that it prints exactly what the `.out` file holds.

## Running tests

| Command | Runs |
| --- | --- |
| `rove test` | everything in the current folder and below |
| `rove test FOLDER` | everything in a folder and below |
| `rove test FILE.rv` | that file's own tests, not those of the files and packages it uses |
| `rove test FILE.rv WORD` | tests with WORD in their name |
| `rove test FILE.rv '<section>'` | tests inside a named section |

`rove test` exits with 1 if any test fails.
