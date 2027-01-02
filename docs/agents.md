# Rove on a page

Rove reads like Python: blocks are 4 spaces after a `:`, and `and`, `or`, `not`,
`while`, `break`, `continue`, `+=`, `true` and lists mean what you expect. A program is its
lines, top to bottom; there is no `main`. This program shows most of the rest:

```rove
use math
use system

type Line:
    name: text
    count: number
    cents: number = 0

fn shown(cents: number) = "{cents / 100 <digits: 2>}"

fn parse(row: text):
    let parts = map(row.split("|"), fn(p) = p.trim())
    if parts.length != 3 or parts[0] == "":
        return err("can't read \"{row}\"")
    let count = attempt(fn() = number(parts[1]))?
    let cents = round(attempt(fn() = number(parts[2]))? * 100)
    return ok(Line(parts[0], count, cents))

fn share(total, people):
    needs total >= 0 and people > 0
    promises result * people >= total
    return math.ceil(total / people)

var lines = []
var typed = input()
while not system.input_ended():
    lines.add(typed)
    typed = input()

var totals = {}
for row in lines:
    match parse(row):
        ok(line) =>
            totals[line.name] = totals.get(line.name, 0) + line.count * line.cents
        err(why) => print("Skipped: {why}")
for name in sort(totals.keys()) <by: fn(n) = [0 - totals[n], n]>:
    print("{name}: {shown(totals[name])}")
for i in 0...lines.length - 1:
    print("{i + 1 <width: 3>} {lines[i]}")

test "a line is read":
    expect parse("tea | 2 | 1.50") == ok(Line("tea", 2, 150))

test "nobody pays more than a cent extra" for any total, people:
    needs total >= 0 and people > 0
    expect share(total, people) * people < total + people
```

- `let` never changes, `var` can. A list or dictionary you add to needs `var`.
- `a...b` includes both ends and counts up. Backwards:
  `sort(1...5) <order: high_first>`. Positions start at 0, and reading past the
  end stops the program.
- `let word = if n == 1: "note" else: "notes"`. Text is only in `"`, with `\{`
  for a real brace. `"{x <digits: 2, commas: yes>}"` is `1,234.50`;
  `<width: 8, align: right>` lines up.
- `7 / 2` is 3.5; `math.floor(7 / 2)` is 3; `-7 % 2` is 1; `math.pow(2, 3)`.
  `round(x) <digits: 2>` rounds halves away from zero. Numbers with decimals are
  not exact: keep money in whole cents. Whole numbers are exact up to 19 digits,
  and one that gets too big stops the program.
- `number(t)` stops when t isn't a number (`attempt`, above, makes that an `err`).
  `text(x)` is any value as text.
- `sum`, `min`, `max`, `average`, `sort`, `join`, `map`, `filter`, `take` are given
  the list: `sum(xs)`, never `xs.sum()`. `join(xs) <with: "\n">`, `filter(xs, f)`,
  `take(xs, 3) <from: end>`. `min` and `max` of an empty list stop.
- `sort(xs)` puts a `var` list in order where it is; a `let` list gives a copy.
  Ties keep their order, and lists compare by their first item, then the next.
- Actions. List: `add`, `contains`, `pop`, `remove`, `find`, `slice(a, b)` (b is
  left out). Text: `upper`, `lower`, `trim`, `split`, `words`, `lines`, `replace`,
  `contains`, `starts_with`, `ends_with`, `find`, `slice`, `repeat`, `matches(pattern)`
  (all of it, like `"[0-9]+"`).
  Dictionary: `get(key, default)`, `keys`, `values`, `contains`, `remove`.
  `xs.length` has no parentheses.
- One name in a loop: `for key in ages:`, then `ages[key]`. No `for k, v`, no
  `let a, b =`, no `in` (`xs.contains(x)`), no `None` (`nothing`), no `try`.
- A call that can give `err` has to be used: `match`, `?` in a function that can
  fail too, `or else 0`, or `or else stop("why")`.
- `match` isn't a value: each case does something, like `90...100 => return "A"`,
  and `_ =>` is the rest.
- Kinds: `number`, `text`, `bool`, `list`, `dict`, `function`, `any`, a type's name,
  `list of text`, `text or nothing`, or words: `state: new | paid`.
  Nothing says what a function gives back.
- Values by name: `plan(100, skip: false)`. `fn(x) = x * 2` is a function as a value.
