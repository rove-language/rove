# Lists, Dictionaries and Text

Most programs work with collections of values: a list of scores, a table of
prices, the words in a sentence. This chapter covers Rove's three
collections in depth: **lists**, **dictionaries** and **text**. It also
explains exactly when a collection is shared and when it's copied, which is
where `let` and `var` really earn their keep.

## Lists

You met lists in Chapter 3. Here's the full picture.

### Reading items

Positions start at 0. A negative position counts from the end, so `[-1]`
is the last item:

```rove
let letters = ["a", "b", "c", "d"]
print(letters[0], letters[-1], letters[-2])
print(letters.length)
```

```output
a d c
4
```

### Changing a list

A `var` list can have items set, added and removed:

```rove
var xs = [1, 2, 3, 2]
xs[0] = 10            # set an item
xs.add(4)             # add to the end
print(xs)

let last = xs.pop()   # take the last item off, and give it back
print(last, xs)

xs.remove(2)          # remove the first item equal to 2
print(xs)
```

```output
[10, 2, 3, 2, 4]
4 [10, 2, 3, 2]
[10, 3, 2]
```

### Searching and slicing

```rove
let xs = [10, 20, 30, 40]
print(xs.contains(30), xs.contains(99))
print(xs.find(30), xs.find(99))
print(xs.slice(1, 3))
print(xs.slice(-2, 4))
print([1, 2] + [3])
```

```output
true false
2 nothing
[20, 30]
[30, 40]
[1, 2, 3]
```

- `.contains(x)` is `true` if the list has `x` in it.
- `.find(x)` gives the position of the first `x`, or `nothing` if it isn't
  there.
- `.slice(from, to)` gives the items from position `from` up to, but not
  including, `to`. Negative positions count from the end, and positions
  past either end are fine: a slice just stops at the edge.
- `+` joins two lists into a new one.

### Built-in functions for lists

| Function | Gives back |
| --- | --- |
| `sum(xs)` | the total of a list of numbers |
| `average(xs)` | the average |
| `min(xs)`, `max(xs)` | the smallest and biggest item |
| `sort(xs)` | the list in order (changes a `var` list in place) |
| `filter(xs, f)` | the items where `f` says `true` |
| `map(xs, f)` | `f` of every item |
| `take(xs, n)` | the first `n` items (or the last, with `<from: end>`) |
| `join(xs)` | the items as one piece of text |

```rove
let scores = [55, 91, 48, 77]
print(sum(scores), average(scores), min(scores), max(scores))
print(take(sort(scores) <order: high_first>, 2))
print(join(map(scores, text)) <with: "+">)
```

```output
271 67.75 48 91
[91, 77]
55+91+48+77
```

### Lists inside lists

A list can hold other lists, which is a simple way to make a grid or a
table:

```rove
var grid = [[1, 2], [3, 4]]
grid[0][1] = 9
print(grid)
for row in grid:
    print(row[0] + row[1])
```

```output
[[1, 9], [3, 4]]
10
7
```

## Dictionaries

A list finds values by *position*. A dictionary finds values by a *key*,
usually a name. Write one with curly braces, with `key: value` pairs:

```rove
var stock = {"apples": 4, "pears": 0}
print(stock["apples"])

stock["plums"] = 12                      # add a new key
stock["apples"] = stock["apples"] + 1    # change one
print(stock)
print(stock.length)
```

```output
4
{"apples": 5, "pears": 0, "plums": 12}
3
```

When a key is written like a name in Rove, a dot reads it too, and sets it.
That's shorter for a dictionary that describes one thing:

```rove
var order = {"number": 1042, "total": 1800}
order.total = 1500
print(order.number, order.total)
```

```output
1042 1500
```

`order.total` and `order["total"]` are the same. Square brackets are for a
key that's in a variable, or has a space in it.

Dictionaries keep their keys in the order they were added, so what you
print is always predictable.

### Missing keys

Reading a key that isn't there stops the program, and the message lists
the keys that *are* there:

```rove stops
let ages = {"Mia": 12, "Leo": 14}
print(ages["Zed"])
```

```output
Stopped: there's no key "Zed" in this dictionary.
  --> main.rv, line 2
   |
 2 | print(ages["Zed"])
   |           ^

  Fix: use .get(key, default) when a key might be missing. The keys are: "Mia", "Leo"
```

When a key might be missing, use `.get(key, default)`, or check first with
`.contains(key)`:

```rove
let ages = {"Mia": 12, "Leo": 14}
print(ages.get("Zed", 0))
if ages.contains("Mia"):
    print("Mia is {ages["Mia"]}")
```

```output
0
Mia is 12
```

### Looping over a dictionary

A `for` loop over a dictionary goes through its keys:

```rove
let stock = {"apples": 5, "pears": 0, "plums": 12}
for fruit in stock:
    if stock[fruit] == 0:
        print("out of {fruit}")

print(stock.keys())
print(stock.values())
print(stock.items())
```

```output
out of pears
["apples", "pears", "plums"]
[5, 0, 12]
[["apples", 5], ["pears", 0], ["plums", 12]]
```

`.items()` gives each entry as a `[key, value]` list, which is perfect for
sorting a dictionary by its values.

### Counting things

Counting is one of the most common jobs for a dictionary. Here's a word
counter in five lines:

```rove
var counts = {}
for word in "the cat and the hat and the bat".words():
    counts[word] = counts.get(word, 0) + 1
print(counts)

let ranked = sort(counts.items()) <by: fn(pair) = pair[1], order: high_first>
print(take(ranked, 2))
```

```output
{"the": 3, "cat": 1, "and": 2, "hat": 1, "bat": 1}
[["the", 3], ["and", 2]]
```

### Removing keys, and what can be a key

```rove
var stock = {"apples": 5, "pears": 0}
stock.remove("pears")
print(stock)

var mixed = {}
mixed[1] = "one"
mixed[true] = "yes"
mixed["two"] = 2
print(mixed)
```

```output
{"apples": 5}
{1: "one", true: "yes", "two": 2}
```

Keys can be text, numbers, `true`/`false` or `nothing`. Lists and
dictionaries can't be keys, because they can change.

## Text in depth

Text is a sequence of characters, so a lot of what works on lists works on
text too:

```rove
let word = "héllo"
print(word.length, word[0], word[-1], word[1])
for letter in "abc":
    print(letter) <end: space>
print("")
```

```output
5 h o é
a b c
```

Rove counts *characters*, not bytes, so `é` counts as one, the way a person
would count it.

### Text methods

```rove
let s = "  Mia, 91 , Lisbon  "
print("[{s.trim()}]")
print(s.split(","))
print(map(s.split(","), fn(part) = part.trim()))
print("the quick  brown fox".words())
print("one\ntwo\nthree".lines())
```

```output
[Mia, 91 , Lisbon]
["  Mia", " 91 ", " Lisbon  "]
["Mia", "91", "Lisbon"]
["the", "quick", "brown", "fox"]
["one", "two", "three"]
```

```rove
let name = "report.csv"
print(name.upper(), name.lower())
print(name.contains("port"), name.starts_with("re"), name.ends_with(".csv"))
print(name.find("."), name.find("z"))
print(name.slice(0, 6), name.slice(-3, name.length))
print("2026-11-30".replace("-", "/"))
print("ab".repeat(3))
```

```output
REPORT.CSV report.csv
true true true
6 nothing
report csv
2026/11/30
ababab
```

| Method | Gives back |
| --- | --- |
| `.length` | how many characters |
| `.upper()`, `.lower()` | the text in capitals or small letters |
| `.trim()` | without spaces, tabs and new lines at either end |
| `.split(sep)` | a list of the parts between each `sep` |
| `.words()` | a list of the words, split on any run of spaces |
| `.lines()` | a list of the lines |
| `.contains(t)`, `.starts_with(t)`, `.ends_with(t)` | `true` or `false` |
| `.find(t)` | the position of `t`, or `nothing` |
| `.slice(from, to)` | the characters from `from` up to `to` |
| `.replace(old, new)` | every `old` replaced with `new` |
| `.repeat(n)` | the text `n` times over |
| `.code()` | a single character's number (`character(n)` goes back) |
| `.matches(pattern)` | `true` if all of the text fits a pattern |
| `.find_all(pattern)` | every part that fits a pattern |

Text never changes in place: every method gives back new text, and the
original stays as it was.

### Patterns

`.matches` and `.find_all` take a *pattern*, written the way most
languages write regular expressions: `[0-9]` is any digit, `+` means "one
or more", `[a-z]` is any small letter, and so on.

```rove
print("rove2026".matches("[a-z]+[0-9]+"))
print("hello".matches("[0-9]+"))
print("a1 b22 c333".find_all("[0-9]+"))
```

```output
true
false
["1", "22", "333"]
```

A pattern Rove can't read stops the program and says what's wrong with it,
like `a [ is never closed with a ]`.

Patterns are ordinary Rove text, so two things need a backslash: curly
braces (`\{` and `\}`, or they'd be a slot) and the backslash itself
(`"\\."` is the pattern `\.`, a real dot). Often you can avoid both:
`[0-9][0-9]?` means "one or two digits" without braces.

One habit to keep for programs in the browser: don't repeat something that
already repeats. `([a-z]+)*` can keep a browser busy for an hour on a text of 40
letters that almost fits, because it tries every way to divide them. `[a-z]*`
fits the same texts and answers at once.

### Characters and their numbers

```rove
print("A".code(), character(66), "é".code())
```

```output
65 B 233
```

## Shared or copied? `let` and `var` with collections

This is the part of Rove that matters most once programs get bigger, so
it's worth reading slowly.

Copying a big list every time you hand it around would be slow, so Rove
*shares* collections, the way Python and JavaScript do. But sharing has a
famous danger: you change a list in one place and are surprised when it
changes somewhere else too. Rove uses `let` and `var` to keep sharing safe.
The rules are:

1. **A `var` given another `var` shares it.** Both names are the same list.
2. **A `let` is a promise that the value never changes.** So `let` of a
   `var` list takes a *locked copy*, a snapshot of how the list looks right
   now. Later changes to the `var` don't reach it.
3. **A `var` made from a `let` value gets its own copy** that it is free to
   change. The `let` value stays as it was.
4. **Passing a list to a function shares it.** If it's a `var` list, the
   function can change it. If it's a `let` list, it can't.

Here are the rules in action. First, two `var`s share:

```rove
var a = [1, 2]
var b = a
b.add(3)
print(a, b)
```

```output
[1, 2, 3] [1, 2, 3]
```

A `let` snapshot doesn't see later changes, even inside nested lists:

```rove
var live = [1, [2]]
let snap = live
live.add(3)
live[1].add(9)
print(live, snap)
```

```output
[1, [2, 9], 3] [1, [2]]
```

A `var` made from a `let` gets its own copy to change:

```rove
let grid = [[1], [2]]
var mine = grid
mine.add([3])
mine[0].add(7)
print(mine, grid)
```

```output
[[1, 7], [2], [3]] [[1], [2]]
```

The upshot: **a `let` value can never change under your feet**, no matter
who else has it. A `var` value can, and sharing it is how you let a function
change it on purpose.

Dictionaries, and the records you'll meet in the next chapter, follow
exactly the same rules.

## Summary

Lists find values by position, dictionaries by key, and text is a sequence
of characters with many methods. `var` collections can be changed in place;
`let` ones never change, and Rove copies where needed so that promise holds.

Lists and dictionaries are great for simple data, but `["Kim", 12]` doesn't
say which part is the name and which is the score. The next chapter shows
how to give your data a proper shape with types.
