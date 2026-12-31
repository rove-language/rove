# Errors and Missing Values

Things go wrong. Files go missing, people type letters where you wanted
numbers, networks drop out. A language can't stop that from happening, but
it can decide how visible it is when it does. Rove's rule is **nothing
hidden**: you can always see where something might fail, and nothing fails
silently.

Rove sorts problems into three groups, and this chapter covers each:

1. **Mistakes in the code**, caught before the program runs.
2. **Impossible situations** while running, which *stop* the program with
   a clear report.
3. **Expected failures**, like a missing file, which a function hands back
   as a *value* for the caller to deal with.

## Mistakes caught before running

You've seen many of these already. Before running anything, Rove reads the
whole program and checks it. If it finds a mistake, it reports it with
`Error:` and runs *nothing*, so a typo on line 300 can't cause half a
program to run and leave things in a mess.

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

Things Rove catches this way include:

- names that don't exist (with a suggestion for the likely typo)
- changing a `let` value
- the wrong number of values in a call
- settings that don't exist, or choices that aren't allowed
- fields a type doesn't have, and values of the wrong kind in a field
- sure type mistakes, like adding text to a number
- `=` where you meant `==`, a missing colon, unclosed brackets
- `break` outside a loop, `return` outside a function
- `match` cases that could never run

Every report has the same shape: what's wrong in plain words, the file and
line, the line itself with `^` marks under the exact spot, and often a
`Fix:` that says what to do.

```rove error
let age = 12
if age = 12:
    print("Twelve!")
```

```output
Error: a single = stores a value. To compare two values, use ==.
  --> main.rv, line 2
   |
 2 | if age = 12:
   |        ^
```

## Stops: when something is impossible

Some problems only show up while the program runs: a list turns out to be
shorter than expected, a number gets too big, a key is missing. Rove
doesn't guess or carry on with a nonsense value. It *stops*, and prints a
report in the same style, starting with `Stopped:`:

```rove stops
let prices = {"tea": 2, "cake": 4}
print("Tea costs {prices["tea"]}")
print("Jam costs {prices["jam"]}")
```

```output
Tea costs 2
Stopped: there's no key "jam" in this dictionary.
  --> main.rv, line 3
   |
 3 | print("Jam costs {prices["jam"]}")
   |                         ^

  Fix: use .get(key, default) when a key might be missing. The keys are: "tea", "cake"
```

A stop ends the program with exit code 1, so scripts and other programs
that run yours can tell it failed. Everything printed before the stop is
kept.

### Stopping on purpose: `stop`

Your own code can stop with a message using `stop`. Use it when something
has happened that should be impossible if the program is correct:

```rove stops
fn check_age(age):
    if age < 0:
        stop("an age can't be negative, but got {age}")
    return age

print(check_age(12))
print(check_age(-2))
```

```output
12
Stopped: an age can't be negative, but got -2
  --> main.rv, line 3
   |
 3 |         stop("an age can't be negative, but got {age}")
   |         ^^^^
```

## Errors as values: `ok` and `err`

Stopping is right for bugs. But many failures aren't bugs at all: a user
asks for a file that doesn't exist, or types "abc" when asked for a number.
The program should handle these, not stop.

In many languages, these failures are *exceptions* that fly out of a
function and land somewhere far away, and you can't tell from a function's
code whether it might throw one. Rove doesn't have exceptions. Instead, a
function that can fail gives back a **result**, which is one of two
things:

- `ok(value)`: it worked, and here's the value.
- `err(why)`: it didn't, and here's why.

```rove
fn parse_age(answer):
    let trimmed = answer.trim()
    if not trimmed.matches("[0-9]+"):
        return err("\"{answer}\" isn't a whole number")
    let age = number(trimmed)
    if age > 150:
        return err("{age} is too old to be a real age")
    return ok(age)

print(parse_age("12"))
print(parse_age("twelve"))
print(parse_age("200"))
```

```output
ok(12)
err("\"twelve\" isn't a whole number")
err("200 is too old to be a real age")
```

The caller can't accidentally use a result as if it were the age. To get
the value out, it has to look at which kind of result it got, usually with
`match`:

```rove
fn parse_age(answer):
    let trimmed = answer.trim()
    if not trimmed.matches("[0-9]+"):
        return err("\"{answer}\" isn't a whole number")
    return ok(number(trimmed))

for answer in ["12", "twelve"]:
    match parse_age(answer):
        ok(age) => print("In five years you'll be {age + 5}.")
        err(why) => print("Sorry: {why}.")
```

```output
In five years you'll be 17.
Sorry: "twelve" isn't a whole number.
```

`err` can hold any value, not just text. A dictionary or a record with
details is fine when the caller needs more than a message.

## Passing errors up with `?`

Often a function can't do anything useful about an error, except hand it
to *its* caller. Writing a `match` for that every time would be tedious.
The `?` after a result does it in one character:

- If the result is `ok(value)`, `?` takes the value out, and the function
  carries on.
- If the result is `err(why)`, `?` makes the function return that `err`
  straight away.

```rove
fn half(n):
    if n % 2 != 0:
        return err("{n} is odd")
    return ok(n / 2)

fn quarter(n):
    let h = half(n)?
    let q = half(h)?
    return ok(q)

print(quarter(8))
print(quarter(6))
print(quarter(3))
```

```output
ok(2)
err("3 is odd")
err("3 is odd")
```

Look at how `quarter` reads: it's written as if nothing could go wrong, yet
every place that *could* go wrong is marked with a visible `?`. That's the
point: you can see failure, but it doesn't clutter your code.

`?` can only be used inside a function, since it works by returning from
one.

## A failure can't be ignored

What if you call a function that can fail, and just carry on? In many
languages that's the most common bug there is: the file wasn't saved, but
the program says it was. In Rove it's a mistake, found before the program
runs:

```rove error
fn save(note):
    if note == "":
        return err("there's nothing to save")
    return ok(note.length)

save("")
print("saved!")
```

```output
Error: save can fail, but nothing looks at whether it worked.
  --> main.rv, line 6
   |
 6 | save("")
   | ^^^^

  Fix: say what happens each way:
           match save(...):
               ok(value) => ...
               err(why) => ...
       or pass a failure on with ?:  save(...)?
       or ignore it on purpose:  let _ = save(...)
```

You never wrote anywhere that `save` can fail. Rove saw the `err` in it,
and it sees through functions that call it, too: anything that passes the
`err` on can fail as well. Keeping the result in a name you never read is
the same mistake.

Sometimes a failure really doesn't matter: tidying up a file that may
already be gone, say. Then say so, and the next person to read it knows
you meant it:

```rove
fn tidy():
    return err("there was nothing to tidy")

let _ = tidy()
print("done")
```

```output
done
```

## Missing values: `nothing` and `?`

Some functions don't fail; they just might not have an answer. `.find()`
gives back `nothing` when the thing isn't there, and so can your own
functions. `?` works on `nothing` too: if the value is `nothing`, the
function returns `nothing` straight away.

```rove
fn first_even(xs):
    for x in xs:
        if x % 2 == 0:
            return x
    return nothing

fn half_of_first_even(xs):
    let e = first_even(xs)?
    return e / 2

print(half_of_first_even([1, 3, 8]))
print(half_of_first_even([1, 3]))
```

```output
4
nothing
```

## A value to use instead: `or else`

Often the answer to a failure is just another value. `or else` gives one:

```rove
fn half(n):
    if n % 2 != 0:
        return err("{n} is odd")
    return ok(n / 2)

print(half(8) or else 0)
print(half(7) or else 0)
print("kiwi".find("z") or else "not there")
```

```output
4
0
not there
```

It takes the value out of an `ok`, and uses the other one for an `err` or
`nothing`. Everything else stays as it is, even `0`, `""` and `false`. The
reason for the failure is lost, so use `match` or `?` when someone needs to
know it.

## Turning stops into results: `attempt`

Sometimes the code that might stop isn't yours: a library function that
stops when a file is missing, or `number` stopping on text that isn't a
number. `attempt` runs a function and turns any stop inside it into an
`err`. If nothing stops, you get `ok` with the function's value:

```rove
use files

let got = attempt(fn() = files.read("missing.txt"))
match got:
    ok(text) => print(text)
    err(why) => print("no luck: {why}")

print(attempt(fn() = number("42")))
print(attempt(fn() = number("forty-two")))
```

```output
no luck: I couldn't read "missing.txt": there's no file or folder with that name.
ok(42)
err("\"forty-two\" is not a number.")
```

You used exactly this in Chapter 2's guessing game. `attempt` is the bridge
between the two worlds: stops for bugs, results for things you expect to
handle.

## Putting it together

Here's a small program that reads a number from a file, using everything
in this chapter. Each function either handles a problem or passes it up
with `?`, and the top of the program decides what to tell the user:

```rove
use files

fn read_number(path):
    if not files.exists(path):
        return err("there's no file called {path}")
    let content = files.read(path).trim()
    match attempt(fn() = number(content)):
        ok(n) => return ok(n)
        err(_) => return err("{path} should hold a number, but holds \"{content}\"")

fn doubled(path):
    let n = read_number(path)?
    return ok(n * 2)

files.write("good.txt", "21\n")
files.write("bad.txt", "lots\n")

for path in ["good.txt", "bad.txt", "missing.txt"]:
    match doubled(path):
        ok(n) => print("{path}: doubled is {n}")
        err(why) => print("{path}: couldn't, because {why}")

files.delete("good.txt")
files.delete("bad.txt")
```

```output
good.txt: doubled is 42
bad.txt: couldn't, because bad.txt should hold a number, but holds "lots"
missing.txt: couldn't, because there's no file called missing.txt
```

## Which one should I use?

- **A mistake in the program** (an impossible state, a broken promise
  between your own functions): use `stop`. Fix the code when it happens.
- **A failure the caller can reasonably handle** (bad input, missing file,
  network down): return `err(why)`, and `ok(value)` when it works.
- **Another value will do** (a missing setting, a number that isn't one):
  use `or else`.
- **No answer, but not a failure** (search found nothing, list was empty):
  return `nothing`.
- **Calling code that stops when you'd rather handle it**: wrap it in
  `attempt`.

> **Coming later:** the design also includes marking these in a function's
> type, like `text?` for "text or nothing" and `Config!` for "a Config, or
> an error". That isn't built yet; today, a forgotten `nothing` is only
> found when the program runs. See Chapter 19.

## Summary

Mistakes in code are caught before running, with `Error:`. Impossible
situations while running stop the program with `Stopped:` and a pointer to
the line. Expected failures are values: `ok(value)` and `err(why)`, taken
apart with `match` or passed up with `?`, which also passes `nothing` up.
Ignoring one is a mistake, unless you write `let _ =` to say you mean it.
`or else` puts another value in its place, and `attempt` turns stops into
results.
