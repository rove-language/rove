# Writing Tests

A test is a small piece of code that checks other code does what it
should. Tests catch mistakes the moment you make them, and they let you
change a program with confidence: if the tests still pass, you didn't break
anything.

Rove puts tests right next to the code they check, in the same file. There
is nothing to install and nothing to configure.

## Your first test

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

A `test` block has a name in quotes and an indented body. Each `expect`
line checks that something is true. Run the tests with `rove test`:

```console
$ rove test main.rv
```

`rove run` skips test blocks entirely, so tests cost nothing when you run
your program normally.

## When a test fails

Let's break something on purpose. This `add` has a bug:

```rove test exit=1
fn add(a, b) = a + b + 1

test "adding works":
    expect add(2, 3) == 5

test "adding zero":
    expect add(7, 0) == 7
```

```output
main.rv
  FAILED  adding works
          expected add(2, 3) == 5
            add(2, 3) is 6
          --> main.rv, line 4
  FAILED  adding zero
          expected add(7, 0) == 7
            add(7, 0) is 8
          --> main.rv, line 7

0 passed, 2 failed
```

For each failure, Rove shows the `expect` line, the actual value of each
side that isn't a plain value (`add(2, 3) is 6`), and where the line is.
You don't need special "assert equal" functions to get a good message:
write an ordinary comparison, and `rove test` explains it.

`rove test` ends with exit code 1 when any test fails, so it works in
scripts and continuous integration servers.

The lines around your tests run too, since tests may use the names made there.
But they can't do anything for real: `rove test` stops at a line outside a test
that writes a file, runs a program or starts a server. Put those under
`if not system.is_testing():`, and they only happen with `rove run`.

## What goes in a test

A test body is ordinary Rove code. It can make names, call functions, loop
and use libraries. Only the `expect` lines decide whether it passes:

```rove test
fn word_counts(sentence):
    var counts = {}
    for word in sentence.lower().words():
        counts[word] = counts.get(word, 0) + 1
    return counts

test "counts each word":
    let counts = word_counts("the cat and the hat")
    expect counts["the"] == 2
    expect counts["cat"] == 1
    expect counts.length == 4

test "ignores case":
    expect word_counts("Go go GO")["go"] == 3

test "empty text has no words":
    expect word_counts("") == {}
```

```output
main.rv
  ok      counts each word
  ok      ignores case
  ok      empty text has no words

3 passed, 0 failed
```

If the code in a test *stops* (a missing key, say), that test fails with
the stop's message, and the other tests still run.

### A test has to check something

A test with no `expect` would pass whatever the code did, so it's a
mistake:

```rove error
fn add(a, b) = a - b

test "adding works":
    print(add(2, 3))
```

```output
Error: this test never checks anything, so it passes whatever the code does.
  --> main.rv, line 3
   |
 3 | test "adding works":
   | ^^^^

  Fix: say what should be true, like:
           expect add(2, 3) == 5
       If running without stopping is the whole test, end it with:
           expect true
```

### Testing errors

Functions that return results are easy to test, because results can be
compared with `==`:

```rove test
fn half(n):
    if n % 2 != 0:
        return err("{n} is odd")
    return ok(n / 2)

test "halves even numbers":
    expect half(10) == ok(5)

test "refuses odd numbers":
    expect half(3) == err("3 is odd")
```

```output
main.rv
  ok      halves even numbers
  ok      refuses odd numbers

2 passed, 0 failed
```

To check that something *stops*, wrap it in `attempt` and check that you
got an `err`:

```rove test
fn check_age(age):
    if age < 0:
        stop("an age can't be negative")
    return age

test "negative ages stop":
    match attempt(fn() = check_age(-1)):
        ok(_) => expect false
        err(why) => expect why.contains("negative")
```

```output
main.rv
  ok      negative ages stop

1 passed, 0 failed
```

## Pretending

Some code reaches outside the program: it reads a file, waits, asks the
network, or takes a payment. A test shouldn't do any of that for real. In a
test, `pretend` gives a function another job until the test ends:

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

`page_size` and `remind` weren't changed for the tests. They call
`files.read` and `time.sleep` as always, and get the stand-in. Write it like
a function, without the `fn`: with `=` for one value, or with a block, which
can use the test's own variables. That's how the last test adds up the
waiting, without waiting two minutes.

You can pretend the functions of libraries and packages, your own functions
from the top level of the file, and `input`. Inside a stand-in, the name means
the real one.

The other thing a real file does is go missing. `stop` in a stand-in is how
it fails:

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

## Let Rove look for the mistakes

A test only checks the values you thought of. A function can also say, in
its first lines, what it *needs*:

```rove exit=1
fn mean(marks):
    needs marks.length > 0
    return sum(marks) / marks.length

print(mean([70, 80]))
let new_class = []
print(mean(new_class))
```

```output
75
Stopped: mean needs marks.length > 0, but marks.length is 0.
  --> main.rv, line 7
   |
 7 | print(mean(new_class))
   |       ^^^^

  Fix: call mean only when that's true. It says so on line 2.
```

`needs` is for whoever calls the function. A call that gets it wrong stops
there, and the report points at that call.

A function can also say what it *promises*: something true of the value it
gives back, which goes by the name `result`. Both kinds of line are checked
every time the function runs.

Now for the good part. `rove test` calls each function that promises
something with up to 200 sets of made-up values, looking for ones that
break it: numbers small and big, and lists and texts from empty to 100 long. Can you see what's wrong with this function?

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

Nobody wrote a test, and the mistake was still found. Rove also makes the
values as small as it can before showing them, so `larger(0, -1)` is about
the simplest call that goes wrong. With the bug fixed:

```rove test
fn larger(x, y):
    promises result >= x and result >= y
    if x < y:
        return y
    return x
```

```output
main.rv
  ok      larger keeps its promises (proved for whole numbers)

1 passed, 0 failed
```

Two hundred tries can miss something, like a mistake with one number out of
millions. For functions that work with whole numbers, `rove check` can do
better. It doesn't try values at all: it follows every way through the
function and works out what has to be true on each.

```rove error file=main.rv
fn bonus(points):
    promises result >= 0
    if points == 4096:
        return -1
    return points * points

fn larger(x, y):
    promises result >= x and result >= y
    if x < y:
        return y
    return x

print(bonus(3), larger(2, 5))
```

```output
Error: bonus doesn't keep this promise when points is 4096: it gives back -1.
  --> main.rv, line 2
   |
 2 |     promises result >= 0
   |     ^^^^^^^^

  Fix: change what it gives back, or add a needs line that rules those values out.
```

Take the two lines about 4096 out, and it says:

```text
No mistakes found in main.rv.
bonus and larger keep their promises, whatever whole numbers they're given.
```

No test would have picked 4096, but `rove check` showed it before the
program ever ran. And `larger` isn't "fine as far as we know": it keeps its
promises for every pair of whole numbers there is. It follows sums, `if`s,
loops, remainders, and divisions rounded with `math.floor` or `math.ceil`. It
also knows how long lists are, so it can prove that a function never gives
back more items than it was given, and shows when `xs[i]` can be past the end
of a list.

It can't work everything out. Text, decimals and what's in a list are beyond
it, and so is some arithmetic. When it isn't sure it says which
functions it couldn't prove, and `rove test`
tries values as before. A few more things to know:

- Made-up values are whole numbers, text, `true` or `false`, and lists of
  numbers or of text. A function that takes something else is skipped, and
  the report says so. So is a function that takes more than four values.
- A function that reads files, uses the network or changes a top-level
  `var` is never called with made-up values, because that could do harm.
  It's listed as skipped, with the reason.
- A function that gives back `err(...)` isn't held to its promises, and for
  `ok(value)` the promises are about the value inside.
- Decimals round, so a promise about them needs a little room:
  `promises result <= top + 0.001`.
- `needs` tells `rove test` which values are fair. If it calls your
  function in a way that makes no sense, add a `needs` line.

### Tests for any values

You can ask Rove to pick the values in a test too. Put `for any` and some names
after the test's name, and write what should be true whatever they are:

```rove test
fn bigger(a, b):
    if a > b:
        return a
    return b

test "the order doesn't matter" for any a, b:
    expect bigger(a, b) == bigger(b, a)

test "a line comes back together" for any line: text:
    let parts = line.split("a")
    expect join(parts) <with: "a"> == line
```

```output
main.rv
  ok      the order doesn't matter (proved for whole numbers)
  ok      a line comes back together (tried 200 times)

2 passed, 0 failed
```

The first one says *proved*. Rove didn't try some numbers and hope. It followed
every way through `bigger` and made sure that the test passes for every whole
number there is. The second is about text, which it can't prove things about,
so it tried 200 made-up lines.

When a test like this fails, you see the smallest values it fails for. If those
could never happen, start the test with a `needs` line, like `needs b > 0`.

The hard part is finding something to say. These often work:

- **There and back.** Turn something into text and read it again: is it the
  same?
- **Nothing gets lost.** Split a bill: do the parts add up to the whole?
- **Twice is the same as once.** Sort a sorted list: does it stay as it is?
- **Never outside.** Is a discount ever more than the price?

A test like this can't use files, the network, the clock or `pretend`, and it
takes at most four values.

## Where tests run, and what they can see

A test runs at the point in the file where it's written, so it can use
everything made above it. While testing, anything the program prints is
held back, and only shown under a test that fails, so a passing run stays
quiet.

## Picking which tests run

A word after the file name runs only the tests whose names contain it:

```console
$ rove test main.rv zero
main.rv
  ok      adding zero

1 passed, 0 failed
```

### Tests in named sections

Tests inside a named section belong to that section, and you can run just
those by giving the section's name:

```rove test
fn add(a, b) = a + b

test "adding works":
    expect add(2, 3) == 5

<words>:
    fn shout(w) = w.upper() + "!"
    test "shouting":
        expect shout("hi") == "HI!"
```

```output
main.rv
  ok      adding works
  ok      shouting

2 passed, 0 failed
```

```console
$ rove test main.rv '<words>'
main.rv
  ok      shouting

1 passed, 0 failed
```

(The quotes stop your terminal from treating `<` and `>` specially.)

## Testing a whole folder

`rove test` with a folder tests every Rove file in it, and in the folders
inside it. With no folder at all, it tests the current one:

```console
$ rove test
$ rove test src
```

To keep that short, a file whose tests all pass takes one line, and a file with
a failure shows only what failed. Add `--all` to see every test:

```console
$ rove test
ok      ./prices.rv (4 tests)
ok      ./stock.rv (1 test)

5 passed, 0 failed
```

The packages you've added, in `rove_packages`, are left out: they're tested by
the people who make them. Name one to test it: `rove test rove_packages/login`.

### Output tests: `.out` files

There's a second kind of test that needs no code at all. If a file
`report.rv` has a file called `report.out` next to it, `rove test` runs
`report.rv` and checks that it prints *exactly* what `report.out` holds.
That's perfect for whole programs, where what matters is the output.

```console
$ ls
report.out  report.rv
$ rove test
ok      report.rv

1 passed, 0 failed
```

When an output test fails, Rove shows what it expected and what it got. The examples
that come with Rove are tested this way, and so is every example in this
book.

## Good habits

- **Test the edges.** Empty lists, zero, negative numbers, missing keys,
  very long text. Bugs live at the edges.
- **One idea per test.** Name each test after what it checks. When one
  fails, the name tells you what broke.
- **Write a test when you fix a bug.** Then that bug can never quietly come
  back.
- **Keep tests next to the code.** In Rove that's the default, so the tests
  stay up to date as the code changes.

## Summary

`test "name":` blocks with `expect` lines live next to your code, are
skipped by `rove run`, and are run by `rove test`, which explains every
failure. `pretend` stands in for files, the clock and the network while a test
runs. `needs` and `promises` lines at the top of a function are checked
whenever it runs, and `rove test` looks for values that break them. A test
`for any` values is proved for every whole number, or tried 200 times. Pick tests by name or by `<section>`, test whole folders, and use
`.out` files to test the exact output of whole programs.
