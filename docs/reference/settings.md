# Settings

A *setting* changes how one feature behaves. Every setting has a fixed set
of allowed values and a default, so leaving it out always works.

## Settings tags

> *call* `<` *name* `:` *value* [`,` *name* `:` *value*] ... `>`

A settings tag after a call sets settings for that call only. The value
can be a choice word, a number, text, a function (for `sort`'s `by`), or a
name holding one of those. It can also be an `if` that picks one, and its
question can use `<` and `>`: `<look: if n > 1: tall else: short>`.

```rove
var xs = [3, 1, 2]
sort(xs) <order: high_first>
let sep = " / "
print(xs, join(["a", "b"]) <with: sep>)
```

```output
[3, 2, 1] a / b
```

Tags are checked before running: a setting the function doesn't have, a
choice it doesn't allow (with a "did you mean"), or a value of the wrong
kind is an error. `rove settings NAME` lists a built-in's settings.

A tag inside a text slot sets the [text formatting](../library/text-format.md)
settings for that value: `"{avg <digits: 1>}"`. When the value is a
call, a setting the call takes goes to the call and the rest format what it
gives back: in `"{round(x) <digits: 2, width: 6>}"`, `round` rounds to 2
places and `width` lays the result out. A function that has no settings
can't take a tag.

## `using`

> `using` *function* *tag* — for the rest of the file
> `using` *function* *tag* `:` *block* — for the block
> `using` *function* *tag* `in <`*section*`>` — for the named section

`using` gives every call of one function the settings in its tag, over a
stretch of code. *function* is a built-in, `text` (for slots), one of your
own functions, or a library's function written with the library's name,
like `using time.date <zone: "UTC">` (the library needs its `use` line
first). A `using` line applies to the calls
after it in the file; a `using ... in <section>` applies inside that
section wherever it's written.

## How a setting is chosen

For each setting of each call, the first of these that sets it wins:

1. the tag on the call itself
2. the innermost `using` block around the call
3. outer `using` blocks, inside out
4. `using ... in <section>` for a section the call is in
5. `using` lines earlier in the file
6. the default

This is worked out before the program runs, so tags cost nothing while it
runs.

```rove
using sort <order: high_first>
fn show(rows):
    using sort <order: low_first>:
        print(sort(rows))
        print(sort(rows) <order: high_first>)
    print(sort(rows))
show([2, 3, 1])
```

```output
[1, 2, 3]
[3, 2, 1]
[3, 2, 1]
```

## Function settings

> `fn` *name* `(` ... `) <` *setting* [`,` *setting*] ... `>` `:` ...

where each *setting* is one of:

| Form | Values | Default |
| --- | --- | --- |
| *name* `:` *a* `\|` *b* `\|` ... [`=` *choice*] | one of the listed words | the `=` choice, or the first |
| *name* `: number =` *default* | any number | required |
| *name* `: text =` *default* | any text | required |

Inside the function, `settings.`*name* holds the setting for this call: a
choice as text, a number setting as a number, a text setting as text.
`settings` on its own isn't a value. Settings belong to the call they're
on: a function called from inside another doesn't inherit its caller's
settings.

```rove
fn greet(name) <style: friendly | formal = friendly, times: number = 1>:
    var line = "Hey {name}!"
    if settings.style == "formal":
        line = "Good day, {name}."
    for i in 1...settings.times:
        print(line)

greet("Mia")
greet("Mia") <style: formal, times: 2>
```

```output
Hey Mia!
Good day, Mia.
Good day, Mia.
```
