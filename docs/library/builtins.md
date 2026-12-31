# Built-in functions

These functions are always available, without `use`. Their names can't be
used for your own functions.

## Output and input

### `print(values...) <end, to>`

Show the values, separated by spaces, followed by a new line. With no
values, print an empty line. Text is shown plain; other values are shown
the way Rove writes them.

| Setting | Choices | Default |
| --- | --- | --- |
| `end` | `new_line`, `space`, `nothing`: what to write after the values | `new_line` |
| `to` | `output`, `errors`: the program's output, or its errors (standard error) | `output` |

```rove
print("a", 1, [2, "b"], nothing)
print("no new line") <end: space>
print("after")
```

```output
a 1 [2, "b"] nothing
no new line after
```

### `input(prompt)`

Show *prompt*, wait for a line of input, and give it back as text without
its new line. When the input has run out, gives `""`;
`system.input_ended()` then gives `true`, which tells that apart from
an empty line (see [`system`](system.md)).

## Lists

### `sort(list) <order, method, stable, by>`

Put a list in order. A `var` list is sorted in place, and also given back;
a `let` list is left alone and a sorted copy is given back. (Sorting a
`let` list as a statement on its own is an error, since the copy would be
lost.)

| Setting | Choices | Default |
| --- | --- | --- |
| `order` | `low_first`, `high_first` | `low_first` |
| `method` | `auto`, `quick`, `merge`, `insertion`, `radix` (numbers and text) | `auto` |
| `stable` | `yes`, `no`: keep tied items in their order (`no` lets `auto` pick a faster method) | `yes` |
| `by` | a function that gives what to sort by | the item itself |

```rove
var words = ["kiwi", "fig", "banana"]
sort(words)
print(words)
print(sort(words) <by: fn(w) = w.length, order: high_first>)
```

```output
["banana", "fig", "kiwi"]
["banana", "kiwi", "fig"]
```

### `filter(list, f)`

A new list of the items for which `f(item)` counts as true.

### `map(list, f)`

A new list of `f(item)` for each item.

### `take(list, n) <from>`

The first `n` items (or all of them, if there are fewer). `<from: end>`
takes the last `n`. Given text, it takes letters: `take("Rove", 2)` is
`"Ro"`.

### `join(list) <with>`

The items as one text, with `", "` between them (`<with: ...>` changes
that). Items that aren't text are shown as in `print`.

### `sum(list)`, `average(list)`, `min(list)`, `max(list)`

The total, the average, the smallest and the biggest item. `sum([])` is
`0`; `average` of an empty list stops the program. `min` and `max` work
on text too.

```rove
let xs = [4, 8, 15, 16, 23, 42]
print(filter(xs, fn(x) = x % 2 == 0), map(xs, fn(x) = x * 10))
print(take(xs, 2), take(xs, 2) <from: end>, join(xs) <with: "-">)
print(sum(xs), average(xs), min(xs), max(xs))
```

```output
[4, 8, 16, 42] [40, 80, 150, 160, 230, 420]
[4, 8] [23, 42] 4-8-15-16-23-42
108 18 4 42
```

## Numbers and conversion

### `round(x) <digits>`

*x* rounded to `digits` places after the point (0 unless set). Halves
round away from zero: `round(2.5)` is `3`, `round(-2.5)` is `-3`.

### `number(t)`

The number written in text *t*, like `"42"` or `"-2.5"`. Stops the
program if *t* isn't a number; use `attempt` when it might not be.

### `text(x)`

Any value as text, the way `print` shows it.

### `character(n)`

The character with Unicode number *n*: `character(65)` is `"A"`. The
other way is `"A".code()`.

### `kind(x)`

What kind of value *x* is, as text: `"number"`, `"text"`, `"bool"`,
`"list"`, `"dict"`, `"nothing"`, `"function"`, `"result"`, `"pointer"`, or
a record's type name.

```rove
print(round(3.14159) <digits: 2>, round(2.5), number("4") + 1, text(12) + "!")
print(character(66), "B".code(), kind(1.5), kind("x"))
```

```output
3.14 3 5 12!
B 66 number text
```

## Results and stopping

### `ok(value)`, `err(why)`

Make a result. See [Errors](../reference/errors.md).

### `attempt(f)`

Run the function *f* (which takes no values). If it stops, give back
`err(message)`. If it gives back a result, give back that result;
otherwise give back `ok(value)`. With `<place: shown>` the message ends with
the file and line where it stopped, for a log:
`there's no key "jam" in this dictionary. (shop.rv, line 3)`.

### `spawn` and `await`

Do several things at once. They are words of the language, not functions:
see [Tasks](../reference/tasks.md).

### `stop(message)`

Stop the program with *message*, in the same `Stopped:` report Rove uses
for its own stops. Inside `attempt`, the stop becomes `err(message)`.

```rove
fn safe_divide(a, b):
    if b == 0:
        return err("can't divide {a} by zero")
    return ok(a / b)

print(safe_divide(6, 3), safe_divide(1, 0))
print(attempt(fn() = stop("gave up")))
```

```output
ok(2) err("can't divide 1 by zero")
err("gave up")
```
