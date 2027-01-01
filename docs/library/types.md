# Text, lists, dictionaries and results

Methods are called with a dot: `name.upper()`. `.length` is the only one
without parentheses. Positions count from 0; negative positions count from
the end.

## Text

Text never changes: every method gives back new text.

| Method | Gives back |
| --- | --- |
| `t.length` | the number of characters |
| `t[n]` | the character at position *n* |
| `t.upper()`, `t.lower()` | the text in capitals, or small letters (Unicode-aware) |
| `t.trim()` | without spaces, tabs and new lines at either end |
| `t.split(sep)` | a list of the parts between each *sep*: `"a,,b".split(",")` is `["a", "", "b"]` |
| `t.words()` | a list of the words, split on any run of spaces, tabs and new lines |
| `t.lines()` | a list of the lines, without a last empty one |
| `t.contains(s)` | `true` if *s* is in *t* |
| `t.starts_with(s)`, `t.ends_with(s)` | `true` or `false` |
| `t.find(s)` | the position of the first *s*, or `nothing` |
| `t.slice(from, to)` | the characters from *from* up to, not including, *to*, or to the end without *to*; positions past the ends are fine |
| `t.slice_bytes(from, to)` | the same with positions that count bytes, for a file that isn't text |
| `t.bytes()` | a list of its bytes, each a number from 0 to 255 |
| `t.replace(old, new)` | every *old* replaced by *new* |
| `t.repeat(n)` | *t*, *n* times over |
| `t.code()` | the Unicode number of a one-character text; stops for longer text |
| `t.matches(pattern)` | `true` if the whole text fits the pattern |
| `t.is_text()` | `true` if every byte is part of a letter, so it isn't a picture or another kind of file |
| `t.find_all(pattern)` | a list of every part that fits the pattern |

Text can hold any file, also a picture: `files.read` keeps every byte, and
so do `slice`, `split` and `+`. A byte that isn't part of a letter counts as
one character with the bytes before it, so use `slice_bytes` when a position
in the file matters. JavaScript's text is made of whole characters, so there
`slice_bytes` stops when it would cut a letter in half.

Patterns are regular expressions: `[0-9]`, `[a-z]+`, `.`, `*`, `+`, `?`,
`|`, `( )`, and shorthand classes like `\d`, `\w` and `\s` (written
`"\\d"` inside Rove text). Write braces in a pattern as `\{` and `\}`, since
plain braces make a slot.

`*`, `+` and `{1,3}` take as much text as they can. The `.*?` of some other
languages, for as little as possible, is refused: say what may come in
between instead, like `"[^"]*"` for text in quotes. To look for a sign that
means something in a pattern, put it in square brackets: `[)]`, `[*]`, `[\{]`.

`.` is any character but the end of a line, so `.*` stops there; `[^\x00]` is
any character at all. Of several choices, like `lo|loss`, the first that fits
is taken, so put the longer one first. The `\s` class has the spaces of other
writing too, like the one web pages put between a number and its unit. A
backslash before a letter that has no meaning there is refused.

Don't repeat a group that already repeats, like `([a-z]+)*` or `(a+)+`. As
JavaScript (in the browser, or with `rove run --js`), a text that almost fits
such a pattern is tried in every possible way: each extra letter doubles the
time, so 30 letters take seconds and 40 about an hour. `(a|a)*`,
where two choices fit the same text, does the same. Repeat once instead:
`[a-z]*` and `a+` fit exactly the same texts, at once. This matters most for
text a visitor types.

```rove
let t = "  Mia, 91 , Lisbon  "
print(map(t.split(","), fn(p) = p.trim()), t.trim().length)
print("report.csv".slice(-3, 10), "héllo".find("l"), "a-b".replace("-", "+"))
print("2026-11-30".matches("[0-9]+-[0-9]+-[0-9]+"), "a1b22".find_all("[0-9]+"))
```

```output
["Mia", "91", "Lisbon"] 16
csv 2 a+b
true ["1", "22"]
```

## Lists

| Method | Does |
| --- | --- |
| `xs.length` | the number of items |
| `xs[n]`, `xs[n] = v` | read or set the item at position *n*; outside the list stops |
| `xs.add(v)` | add *v* to the end |
| `xs.pop()` | remove the last item and give it back |
| `xs.remove(v)` | remove the first item equal to *v* |
| `xs.contains(v)` | `true` if an item equals *v* |
| `xs.find(v)` | the position of the first item equal to *v*, or `nothing` |
| `xs.slice(from, to)` | a new list of the items from *from* up to, not including, *to*; to the end without *to* |
| `a + b` | a new list: *a*'s items, then *b*'s |

`add`, `pop`, `remove` and setting items need a `var` list.

```rove
var xs = [1, 2, 3, 2]
xs.add(4)
print(xs.pop(), xs.find(2), xs.contains(9), xs.slice(1, 3), xs[-1])
xs.remove(2)
print(xs)
```

```output
4 1 false [2, 3] 2
[1, 3, 2]
```

## Dictionaries

Keys are text, numbers, `true`/`false` or `nothing`, and are kept in the
order they were added.

| Method | Does |
| --- | --- |
| `d.length` | the number of keys |
| `d[k]`, `d[k] = v` | read (a missing key stops) or set a value |
| `d.name`, `d.name = v` | the same for the key `"name"`, when it's written like a name in Rove |
| `d.get(k, default)` | the value for *k*, or *default* |
| `d.contains(k)` | `true` if *k* is a key |
| `d.keys()`, `d.values()` | lists of the keys and the values |
| `d.items()` | a list of `[key, value]` lists (copies) |
| `d.remove(k)` | remove a key |

A `for` loop over a dictionary goes through its keys.

`d.length` is always the number of keys. For a key called `length`, write
`d["length"]`.

```rove
var order = {"number": 1042, "total": 1800}
order.total = 1500
print(order.number, order.total, order.length)
```

```output
1042 1500 2
```

```rove
var ages = {"Mia": 12, "Leo": 14}
ages["Zed"] = 9
ages.remove("Leo")
print(ages, ages.get("Ava", 0), ages.contains("Mia"))
print(ages.keys(), ages.values(), ages.items())
```

```output
{"Mia": 12, "Zed": 9} 0 true
["Mia", "Zed"] [12, 9] [["Mia", 12], ["Zed", 9]]
```

## Results

`ok(v)` and `err(e)` have no methods. Take them apart with `match`
(`ok(v) =>`, `err(e) =>`) or `?`, and compare them with `==`. See
[Errors](../reference/errors.md).
