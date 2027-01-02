# Settings Tags

This chapter is about the idea that makes Rove *Rove*.

Every programming language has to decide how much control to give you. Give
too little, and experts can't tune the parts that matter. Give too much,
and beginners drown in options before they can print a list. Rove's answer
is: **everything works with sensible defaults, and when you want more
control, you change one setting on one thing, right where you use it.**

The way you change a setting is a *settings tag*: a pair of angle brackets
after something, holding `name: value` pairs.

## Your first settings tag

`sort` puts a list in order. With no settings, it sorts from smallest to
biggest:

```rove
var scores = [88, 42, 97, 65, 74]
sort(scores)
print(scores)
```

```output
[42, 65, 74, 88, 97]
```

To sort the other way, add a tag:

```rove
var scores = [88, 42, 97, 65, 74]
sort(scores) <order: high_first>
print(scores)
```

```output
[97, 88, 74, 65, 42]
```

That's all there is to it. `<order: high_first>` changes the `order` setting
of *this one call to sort*. Every other `sort` in your program still sorts
smallest first. There are no global switches, no modes and no
configuration files.

A tag can hold several settings, separated by commas:

```rove
var scores = [88, 42, 97, 65, 74]
sort(scores) <method: merge, order: high_first>
print(scores)
```

```output
[97, 88, 74, 65, 42]
```

## Finding out what settings there are

You don't need a manual to discover settings. `rove settings` followed by a
name lists every setting, its choices, its default and what it does:

```console
$ rove settings sort
sort(list) <order, method, stable, by>
  Put a list in order. A var list is sorted in place, and also given back;
  a let list is left alone and a sorted copy is given back. (Sorting a
  let list as a statement on its own is an error, since the copy would be
  lost.)
  order    low_first | high_first                     default: low_first
           smallest first, or biggest first
  method   auto | quick | merge | insertion | radix   default: auto
           which sorting method to use (radix works on numbers and text)
  stable   yes | no                                   default: yes
           keep items that tie in the order they were in (no lets auto pick a faster method)
  by       a function                                 default: the item itself
           a function that picks what to sort by

  Tip: sort(x) <by: fn(row) = row[1]> sorts a list of lists by their second item.
```

`rove settings` on its own lists every built-in, with the settings each one
has. Appendix C has the full list too.

## Typos are caught before running

Because every setting has a known list of choices, Rove checks every tag
before your program runs. A typo is caught with a suggestion, and nothing
runs until it's fixed:

```rove error
let scores = [88, 42, 97]
print("This line never runs, because the typo is caught first.")
sort(scores) <order: hihg_first>
```

```output
Error: "hihg_first" isn't an order that sort knows.
  --> main.rv, line 3
   |
 3 | sort(scores) <order: hihg_first>
   |                      ^^^^^^^^^^ did you mean "high_first"?

  Fix: choices for order: low_first (default), high_first
```

The same goes for a setting name that doesn't exist, or a value of the
wrong kind, like text where a number is needed.

## A tour of built-in settings

Here are the settings you'll use most. Each one follows the same idea: the
default is what you want most of the time, and a tag changes it for one
call.

### `sort`: order, by, method and stable

You've seen `order`. The `by` setting takes a function that says *what to
sort by*. Here, words are sorted by their length instead of alphabetically:

```rove
let words = ["banana", "fig", "cherry", "kiwi"]
print(sort(words) <by: fn(w) = w.length>)
```

```output
["fig", "kiwi", "banana", "cherry"]
```

`by` and `order` work together, which makes "sort these records by score,
best first" a single line:

```rove
let players = [["Kim", 12], ["Lee", 30], ["Max", 7]]
let ranked = sort(players) <by: fn(p) = p[1], order: high_first>
print(ranked)
```

```output
[["Lee", 30], ["Kim", 12], ["Max", 7]]
```

Sorting is *stable* by default: items that tie stay in the order they were
in. `method` picks the algorithm (`quick`, `merge`, `insertion` or `radix`).
The default, `auto`, picks a good one for you, so you only reach for
`method` when you've measured and know better.

A note about `sort` and `let`: `sort` changes a `var` list in place. A
`let` list can't change, so `sort` gives back a sorted copy instead, and
leaves the original alone:

```rove
let original = [3, 1, 2]
let sorted = sort(original)
print(sorted, original)
```

```output
[1, 2, 3] [3, 1, 2]
```

### `print`: end and to

```rove
print("Loading") <end: nothing>
print("...") <end: space>
print("done")
```

```output
Loading... done
```

`end` is what `print` writes after the values: `new_line` (the default),
`space` or `nothing`. The `to` setting sends output to the program's errors
instead of its normal output: `print("warning!") <to: errors>`. That
matters when someone pipes your program's output into a file; your warnings
still show on their screen.

### `take` and `join`

```rove
let scores = [42, 65, 70, 74, 88, 97]
print(take(scores, 2))
print(take(scores, 2) <from: end>)
print(join(["red", "green", "blue"]))
print(join(["red", "green", "blue"]) <with: " and ">)
```

```output
[42, 65]
[88, 97]
red, green, blue
red and green and blue
```

### `round`

```rove
print(round(3.14159))
print(round(3.14159) <digits: 2>)
```

```output
3
3.14
```

## Settings inside text

The values in text slots have settings too: `digits`, `width` and `align`.
They go inside the braces, after the value:

```rove
let avg = 72.66666666666667
print("Average: {avg}")
print("Average: {avg <digits: 1>}")
print("[{"ox" <width: 5>}]")
print("[{"ox" <width: 5, align: right>}]")
```

```output
Average: 72.6666666667
Average: 72.7
[ox   ]
[   ox]
```

`width` pads a value with spaces so it takes up at least that many
characters, which is how you line up columns in a report:

```rove
let rows = [["Ava", 91.666], ["Leo", 70.333], ["Mia", 83.25]]
for row in rows:
    print("{row[0] <width: 6>}{row[1] <digits: 1, width: 6, align: right>}")
```

```output
Ava     91.7
Leo     70.3
Mia     83.3
```

When the value in a slot is a call, its tag can hold settings for the
call too. A setting the call takes goes to the call, and the rest lay out
what it gives back. `round` takes `digits`, so here it rounds the number;
`take` doesn't take `width`, so `width` lays out the list:

```rove
let price = 9.8765
print("{round(price) <digits: 2>}")
print("[{take([70, 85, 92], 2) <from: end, width: 10>}]")
```

```output
9.88
[[85, 92]  ]
```

## Setting values can be names

The value in a tag doesn't have to be written out. It can be a name that
holds the value:

```rove
let separator = " - "
let places = 2
print(join(["a", "b", "c"]) <with: separator>)
print(round(3.14159) <digits: places>)
```

```output
a - b - c
3.14
```

## The same setting for many calls: `using`

Sometimes you want the same setting on many calls. Writing the tag on each
one would be repetitive, so `using` sets it for a whole stretch of code.

### For a block

`using` with a colon covers the indented block under it:

```rove
let rows = [3, 1, 2]
using sort <order: high_first>:
    print(sort(rows))
    print(sort([9, 7, 8]))
print(sort(rows))
```

```output
[3, 2, 1]
[9, 8, 7]
[1, 2, 3]
```

When the block ends, so does the setting.

### For the rest of the file

`using` *without* a colon covers every call after it in the file:

```rove
using join <with: " | ">
print(join(["a", "b"]))
print(join(["x", "y", "z"]))
```

```output
a | b
x | y | z
```

Notice that even this line names one feature: it's a setting for `join`,
not a switch for the whole program. Every other built-in is unaffected.

`using text` sets how values in text slots are shown:

```rove
using text <digits: 2>
let avg = 2.5
print("avg {avg}, or with no digits {avg <digits: 0>}")
```

```output
avg 2.50, or with no digits 3
```

### Closest wins

When settings from different places disagree, the one closest to the call
wins:

1. A tag on the call itself
2. The innermost `using` block around it
3. A `using` line earlier in the file
4. The setting's default

```rove
using sort <order: high_first>

fn report(rows):
    using sort <order: low_first>:
        print(sort(rows))                          # the block wins: low_first
        print(sort(rows) <order: high_first>)      # the tag wins: high_first
    print(sort(rows))                              # the file line: high_first

report([3, 1, 2])
```

```output
[1, 2, 3]
[3, 2, 1]
[3, 2, 1]
```

This rule means you can always tell which setting applies by looking
outward from the call: first at the call, then at the blocks around it,
then at the top of the file.

## Your own functions get settings too

Settings aren't only for built-ins. Any function you write can have its own
settings, which callers change with the same tag syntax. Settings go in
angle brackets after the parameters:

```rove
fn greet(name) <style: friendly | formal | pirate = friendly>:
    if settings.style == "formal":
        print("Good day, {name}.")
    else if settings.style == "pirate":
        print("Ahoy, {name}!")
    else:
        print("Hey {name}!")

greet("Mia")
greet("Mia") <style: formal>
greet("Mia") <style: pirate>
```

```output
Hey Mia!
Good day, Mia.
Ahoy, Mia!
```

`friendly | formal | pirate` lists the allowed choices, and `= friendly`
picks the default. (Leave out the `=` and the first choice is the default.)
Inside the function, `settings.style` holds the value for this call, as
text.

Your settings get the same checks as the built-ins. A wrong choice, or a
setting that doesn't exist, is caught before running:

```rove error
fn greet(name) <style: friendly | formal = friendly>:
    print("Hi {name}")

greet("Leo") <mood: formal>
```

```output
Error: greet doesn't have a setting called "mood".
  --> main.rv, line 4
   |
 4 | greet("Leo") <mood: formal>
   |               ^^^^

  Fix: the settings greet has are: style
```

### Number and text settings

A setting can also hold any number or any piece of text. These always need
a default, so a setting is never left empty:

```rove
fn serve(name) <port: number = 8000, host: text = "localhost">:
    print("serving {name} on {settings.host}:{settings.port}")

serve("shop")
serve("shop") <port: 9000>
serve("shop") <port: 9000, host: "0.0.0.0">
```

```output
serving shop on localhost:8000
serving shop on localhost:9000
serving shop on 0.0.0.0:9000
```

### `using` works on your functions too

```rove
fn greet(name) <style: friendly | formal> = "{settings.style}: {name}"

using greet <style: formal>
print(greet("Mia"))
print(greet("Mia") <style: friendly>)
```

```output
formal: Mia
friendly: Mia
```

### `using` works on a library's functions too

Write the library's name and a dot before the function, the way you call
it. The library needs its `use` line first:

```rove
use time

using time.date <zone: "UTC">
print(time.date(0)["zone"])
print(time.date(0) <zone: "Asia/Tokyo">["zone"])
```

```output
UTC
UTC+09:00
```

### Settings belong to one call

A setting applies to the call it's on, and doesn't leak into other calls
that function makes. Here, `outer` is called with `<mode: b>`, but the
`inner` it calls still gets its own default:

```rove
fn inner() <mode: a | b> = settings.mode
fn outer() <mode: a | b> = inner()

print(outer() <mode: b>)
print(inner() <mode: b>)
print(inner())
```

```output
a
b
a
```

If you want a setting passed along, pass it explicitly:
`inner() <mode: settings.mode>`.

## Parameters or settings?

Now that you've seen both, here's how to choose:

- A **parameter** is the *what*: the data the function works on. A list to
  sort, a name to greet, a file to read.
- A **setting** is the *how*: a choice about the way the work is done.
  Which order, how many digits, which style, how long to wait.

A good test: if a beginner could ignore it and still get a sensible result,
it's a setting. If the function can't do anything without it, it's a
parameter.

## Why settings tags?

Settings tags look like a small piece of syntax, but they shape how Rove
programs grow:

- **Beginners aren't overwhelmed.** `sort(scores)` just works. You learn the
  settings when you need them, one at a time.
- **Experts aren't held back.** When the default isn't right, you can tune
  exactly the call that matters, and nothing else.
- **Code explains itself.** `sort(scores) <order: high_first>` reads aloud
  as plain English. A positional `true` or `1` in a call doesn't.
- **Mistakes are caught early.** Every setting has known choices, so typos
  never make it to run time.
- **The compiler gets information.** A tag is fixed when the program is
  built, so Rove can pick the right code for that call ahead of time.

## Summary

A settings tag `<name: value>` changes how one thing behaves. Tags go on
calls, inside text slots, on `using` blocks and on `using` lines, and the
closest one wins. `rove settings NAME` lists what's available. Your own
functions declare settings with choices and defaults, and read them through
`settings.name`.

You'll see settings tags in every chapter from here on. Next up: lists,
dictionaries and text in depth.
