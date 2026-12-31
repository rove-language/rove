# Pipelines and Named Sections

This chapter covers two ways Rove helps you organize code so it reads well
and stays manageable as it grows. **Pipelines** turn a pile of nested calls
into a top-to-bottom recipe. **Named sections** give names to parts of your
program, so you can reuse them, aim settings at them, and have the tools
test and time them by name.

## Pipelines

Say you have some test scores, and you want the top three passing scores.
With plain function calls, you'd write it inside out:

```rove
let scores = [88, 42, 97, 65, 30, 73]
print(take(sort(filter(scores, fn(s) = s >= 50)) <order: high_first>, 3))
```

```output
[97, 88, 73]
```

That works, but you have to read it from the middle outwards. The `|>`
arrow, the *pipe*, lets you write the steps in the order they happen:

```rove
let scores = [88, 42, 97, 65, 30, 73]
let top3 = scores
    |> filter(fn(s) = s >= 50)
    |> sort() <order: high_first>
    |> take(3)
print(top3)
```

```output
[97, 88, 73]
```

Read it aloud: "take the scores, keep the passing ones, sort them highest
first, take three." That's a recipe.

### How the pipe works

`x |> f(a, b)` means `f(x, a, b)`: the value on the left becomes the
*first* value of the call on the right. So `scores |> take(3)` is
`take(scores, 3)`, and `[3, 1, 2] |> sort()` is `sort([3, 1, 2])`.

Settings tags work as usual, on the step they follow. Your own functions
work in pipelines too, as long as the data is their first parameter:

```rove
fn add_tax(price, rate = 0.2) = price * (1 + rate)

let total = [10, 20, 5]
    |> sum()
    |> add_tax()
print(total)
print(100 |> add_tax(0.5))
```

```output
42
150
```

This is a good reason to design your functions with the main data first:
`fn deposit(account, amount)`, not `fn deposit(amount, account)`.

### Spreading a pipeline over lines

A pipeline can be on one line, or split with each `|>` starting a new,
indented line. Rove knows the expression continues because the next line
starts with `|>`:

```rove
let words = "the quick brown fox".words()
    |> sort() <by: fn(w) = w.length>
    |> join() <with: " ">
print(words)
print([3, 1, 2] |> sort() |> take(1))
```

```output
the fox quick brown
[1]
```

(`the` comes before `fox` because both have three letters, and sorting
keeps ties in the order they were in.)

## Named sections

As programs grow, you start wanting to talk about *parts* of them: "the
part that loads the settings", "the cleanup step", "the report". Most
languages only let you point at parts by line number, which breaks the
moment someone adds a line above.

Rove lets you name a part of a program with a tag. A tag with **no colon
inside it**, followed by a colon, names the indented code underneath:

```rove
var visits = 0
<welcome>:
    visits += 1
    print("Welcome! (visit {visits})")

<welcome>
<welcome>
```

```output
Welcome! (visit 1)
Welcome! (visit 2)
Welcome! (visit 3)
```

A named section runs where it's written, like any other code. After that,
writing its name on its own line, `<welcome>`, runs it again.

The two kinds of tag are easy to tell apart:

- `<order: high_first>` has a colon *inside*, so it's a **setting**.
- `<welcome>` has none, so it's a **name**.

Names made inside a section belong to the section, like names inside a
function. A section can use and change the names around it, as
`<welcome>` does with `visits`. A section can also end early with
`return`.

### Sections as pipeline steps

A section that uses the special name `it` is a *step*. It doesn't run where
it's written. Instead, you use it in a pipeline: the incoming data arrives
as `it`, and the section's last line is passed on.

```rove
<keep_passing>:
    filter(it, fn(s) = s >= 50)

let scores = [88, 42, 97, 65, 30, 73]
let art_scores = [55, 12, 99]

let top3 = scores
    |> <keep_passing>
    |> sort() <order: high_first>
    |> take(3)
print(top3)
print(art_scores |> <keep_passing>)
```

```output
[97, 88, 73]
[55, 99]
```

The rule for "passing" is written once, has a name that says what it does,
and is reused without copying and pasting.

### Settings aimed at a section

A `using` line can be aimed at one named section with `in`. The setting
applies only to calls inside that section, wherever the section runs:

```rove
<report>:
    var ranked = [5, 3, 8, 1]
    sort(ranked)
    print("ranked: {ranked}")

using sort <order: high_first> in <report>

<report>
print(sort([5, 3, 8, 1]))
```

```output
ranked: [8, 5, 3, 1]
ranked: [8, 5, 3, 1]
[1, 3, 5, 8]
```

It's still a setting for one feature (`sort`), just limited to one part of
the program. That's very handy in big programs: "sort everything in the
reports highest first" becomes one line, without hunting down every call.

### The tools know your sections

This is where names really pay off. Because a section has a name, the
`rove` tools can talk about it.

**Errors say which section they came from:**

```rove stops
let readings = [3, 5]
<check_sensors>:
    for i in 0...2:
        print(readings[i])
```

```output
3
5
Stopped: there's no item at position 2. It has 2 items, at positions 0 to 1.
  --> main.rv, line 4, in <check_sensors>
   |
 4 |         print(readings[i])
   |                       ^

  Fix: positions start at 0, so the last one is length - 1.
```

(The bug, by the way, is the trap from Chapter 3: `0...2` includes 2.)

**`rove time` shows how long each section took**, so the slow part of a
program is obvious:

```console
$ rove time main.rv
...
Time in each section:
  <load_data>                 412.310 ms         1 runs  (line 3)
  <clean>                      35.002 ms         1 runs  (line 9)
  <report>                      0.871 ms         1 runs  (line 15)
```

**`rove test` can run only one section's tests**, as you'll see in
Chapter 11:

```console
$ rove test main.rv '<words>'
```

## Summary

Pipelines (`|>`) pass a value into the next call as its first value, so
data flows top to bottom like a recipe. Named sections (`<name>:`) give
parts of your program names: they run where they're written and again
wherever their name appears, act as pipeline steps when they use `it`, can
be targeted with `using ... in <name>`, and show up by name in errors,
`rove time` and `rove test`.
