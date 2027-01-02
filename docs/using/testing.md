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

## Pretend

A test shouldn't need a real file, wait for a real clock or call a real
server. `pretend` makes a function do something else until the test ends:

```rove test
use files
use time

fn page_size():
    let text = files.read("page_size.txt").trim()
    if text == "":
        return 25
    return number(text)

test "the page size comes from a file":
    pretend files.read(path) = "50\n"
    expect page_size() == 50

test "an empty file means 25":
    pretend files.read(path) = ""
    expect page_size() == 25

fn remind(people):
    for person in people:
        print("Dear {person}, your book is due.")
        time.sleep(60)

test "a minute between two reminders":
    var waited = 0
    pretend time.sleep(seconds):
        waited += seconds
    remind(["Asha", "Ravi"])
    expect waited == 120
```

```output
main.rv
  ok      the page size comes from a file
  ok      an empty file means 25
  ok      a minute between two reminders

3 passed, 0 failed
```

It counts wherever the function is called from: this file, a package, or as a
value, like `map(paths, files.read)`. After the test the real function is
back.

To see how your code takes a failure, let the stand-in fail:

```rove test
use files

fn first_line(path):
    match attempt(fn() = files.read(path)):
        ok(text) => return text.split("\n")[0]
        err(_) => return "(no such file)"

test "a missing file":
    pretend files.read(path):
        stop("there's no file called {path}")
    expect first_line("notes.txt") == "(no such file)"
```

```output
main.rv
  ok      a missing file

1 passed, 0 failed
```

- Inside a stand-in, the name means the real function, so
  `pretend files.read(path) = files.read("tests/" + path)` works.
- It may take fewer parameters than the real function, not more. One the call
  leaves out is its default, or `nothing`.
- A stand-in for a function that comes with Rove has to give back the same
  kind of value: `files.read` gives text, so a number stops the test.
- It can't stand in for `math`, for what's part of the language (`print`,
  `sort`), or for C functions. Put the call in a function of your own and
  pretend that one.

## Tests for any values

A test with values you picked shows that those work. `for any` makes it about
all of them:

```rove test exit=1
use math

fn boxes(eggs, size):
    needs eggs >= 0 and size > 0
    return math.floor(eggs / size) + 1

test "every egg has a box" for any eggs:
    needs eggs >= 0
    expect boxes(eggs, 6) * 6 >= eggs

test "no box is empty" for any eggs:
    needs eggs >= 0
    expect (boxes(eggs, 6) - 1) * 6 <= eggs - 1

test "sorting again changes nothing" for any xs: list of number:
    expect sort(sort(xs)) == sort(xs)
```

```output
main.rv
  ok      boxes works with what it needs (tried 200 calls)
  ok      every egg has a box (proved for whole numbers)
  FAILED  no box is empty
          when eggs is 0:
          expected ((boxes(eggs, 6) - 1) * 6) <= (eggs - 1)
            ((boxes(eggs, 6) - 1) * 6) is 0
            (eggs - 1) is -1
          --> main.rv, line 13
  ok      sorting again changes nothing (tried 200 times)

3 passed, 1 failed
```

There are three ways it can go:

- **proved**: it passes for every whole number, and lists of every length.
  [`rove check`](rove-command.md#proved-promises) says so too, without running
  anything.
- **tried 200 times**: Rove couldn't prove it, so it made up values. That can
  miss some.
- **FAILED**, with the smallest values it fails for. When the proof finds
  numbers that go wrong, those are tried first, so one wrong number in a
  million is found.

A test is only proved when nothing in it can stop, and when it's certain to
end: one with a `while` in it, or that calls a function with one, is tried
instead. Numbers so big that a sum no longer fits a whole number (over nine
quintillion) are left out of the proof: there the program stops and says so.

- A function with [settings](../reference/settings.md) is called with its
  usual ones.
- `needs` lines at the start leave values out.
- Up to four names. Say the kind of one that isn't a number: `text`, `bool`,
  `list of number` or `list of text`. Without a kind, Rove looks for one that
  works, starting with numbers. Other kinds can't be made up yet, and nor can
  decimals.
- What it calls has to stay inside the program: no files, network, clock,
  `input`, C, or top-level `var`. `pretend` doesn't work in it.
- It goes at the top level of the file.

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
numbers or text, most of them short and some up to 100 items long. It works out which kind each parameter takes, keeps to
what the function needs, and shows the smallest values that break a
promise, stop with a crash, or never finish. The values are the same on
every run.

A function is skipped, with the reason, if it or anything it calls can
reach outside the program (any library but `math` and `json`, `input`, C),
uses a top-level `var`, or takes more than four values.

Only the usual settings are tried: a promise that breaks with `<n: 0>` needs
a test of its own.

Trying values can miss some. [`rove check`](rove-command.md#proved-promises)
proves the promises of many functions on whole numbers and lists instead, and
shows the exact values that break one.

## Output tests

`NAME.out` next to `NAME.rv` makes `rove test` run the program and check
that it prints exactly what the `.out` file holds.

## Keep tests and a running program apart

`rove test FILE.rv` runs the lines at the top level of the file first, as the
tests may use the names made there. Those lines can't do anything for real
while it does: writing, moving or deleting a file, starting a program or opening
a connection outside a test stops the run, and says which line it was. Nothing
is sent twice because a file was tested, and a server doesn't start.

Put such lines under `if not system.is_testing():`

```rove test
use system

fn total(prices) = sum(prices)

test "adds up the prices":
    expect total([3, 4]) == 7

if not system.is_testing():
    let sent = system.run(["echo", "Invoice sent"], {})
    print(sent.output)
```

Or keep the functions and their tests in one file, and `use` it from a short
file that does the sending:

```text
invoices.rv     functions, and their tests
main.rv         use invoices, and send them
```

What a test itself does is up to the test. Use [`pretend`](#pretend)
there for what shouldn't happen for real.

## Running tests

| Command | Runs |
| --- | --- |
| `rove test` | everything in the current folder and below |
| `rove test FOLDER` | everything in a folder and below |
| `rove test FILE.rv` | that file's own tests, not those of the files and packages it uses |
| `rove test FILE.rv WORD` | tests with WORD in their name |
| `rove test FILE.rv '<section>'` | tests inside a named section |

`rove test` exits with 1 if any test fails.

In a folder, a file whose tests all pass takes one line, and one with a
failure shows only what failed:

```text
ok      ./prices.rv (4 tests)
./stock.rv
  FAILED  nothing left
          expected left(3, 3) == 1
            left(3, 3) is 0
          --> stock.rv, line 9

5 passed, 1 failed
```

`rove test --all` shows every test. So does naming a file.

Packages in `rove_packages` are tested by the people who make them, so
`rove test` leaves those out. To test one anyway, name its folder:
`rove test rove_packages/login`.
