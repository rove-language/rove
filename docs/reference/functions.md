# Functions

## Making a function

> `fn` *name* `(` [*parameter* [`:` *kind*] [`=` *default*], ...] `)` [*settings*] `:` *block*
> `fn` *name* `(` ... `)` [*settings*] `=` *expression*

The block form runs its block and gives back the value of the `return`
it reaches, or `nothing`. The `=` form gives back the value of its single
expression.

Function names follow the rules for names, and can't be the name of a
built-in function or keyword. A function can be called above the line
that makes it, and functions can call each other in any order.

## Parameters and defaults

Values are given in order, by name, or some of each. A parameter with a default can be left out;
parameters with defaults come after those without. A default is worked
out at each call, and can use earlier parameters:

```rove
fn rect(width, height = width, label = "rect {width}x{height}"):
    return label

print(rect(2, 3), rect(4))
```

```output
rect 2x3 rect 4x4
```

Values given by name can be in any order, and come after the ones without:

```rove
fn add(item, price, count = 1) = "{count} {item} at {price}"

print(add(price: 3, item: "tea"))
print(add("milk", count: 2, price: 1.5))
```

```output
1 tea at 3
2 milk at 1.5
```

They are worked out in the order they're written. Built-in functions,
actions like `.slice()`, functions without names and functions from C only
take values in order.

Calls are checked before running: everything without a default must be
given, once, and names must be ones the function has. That's also true for a
second name, like `let part = look.part`.

## Kinds

A parameter can say what kind of value it takes, with the same words as a
[type's field](types.md): `number`, `text`, `bool`, `list`, `dict`,
`function`, `any`, a type's name, or `geo.Point` for a type from a library.
`or nothing` after it lets it be `nothing`; so does a default of `nothing`.

```rove
fn greet(name: text or nothing, times: number = 1):
    return "Hello, {name or "you"}! ".repeat(times).trim()

let names = [nothing, 5]
print(greet(names[0]), greet("Mia", 2))
print(attempt(fn() = greet(names[1])))
```

```output
Hello, you! Hello, Mia! Hello, Mia!
err("greet needs text for name, but it was given 5.")
```

Where Rove can tell that a value is the wrong kind, it's a mistake before
running. Otherwise the program stops at the call. A parameter that says
nothing takes any value. What a function gives back isn't written; Rove works
it out. Functions without names can't say kinds.

### Lists of words

In place of a kind, a parameter can list the words it takes, with `|`
between them. So can a type's field.

```rove
type Order:
    total: number
    state: new | paid | "on its way" = new

fn move(order: Order, to: new | paid | "on its way"):
    order.state = to

var order = Order(20)
move(order, "on its way")
print(order)

let typed = "payed"
print(attempt(fn() = move(order, typed)))
```

```output
Order(total: 20, state: "on its way")
err("move needs one of new, paid or on its way for to, but it was given \"payed\".")
```

The value is text. One that's written out and isn't in the list is a
mistake before running, also when it's compared with:

```rove error
fn shown(state: new | paid) = if state == "piad": "Thank you!" else: "Not paid yet"

print(shown("new"))
```

```output
Error: state is never "piad".
  --> main.rv, line 1
   |
 1 | fn shown(state: new | paid) = if state == "piad": "Thank you!" else: "Not paid yet"
   |                                           ^^^^^^ did you mean "paid"?

  Fix: state can be: new, paid
```

A word that isn't a plain name goes in quotes, and so does one that is also
a kind, like `"text"`. `or nothing` goes at the end. The default can be
written without quotes.

## Settings

A function can declare settings after its parameters. See
[Function settings](settings.md#function-settings).

## Functions for the server

> `server fn` *name* `(` ... `)` ...

marks a function that only a server runs. It goes at the top level of a
file. In a program it's a function like any other; `server` changes only
what a page gets, when it's built with `--web` or `--wasm`:

- the page has none of the function's code, nor of what only the server's
  functions use: other functions, values at the top of a file, and C;
- such a value isn't made when the page starts, so
  `let db = cellar.open("notes.db")` is fine next to them;
- a page whose own code calls a `server fn` is a mistake, and isn't built.

So a server and its page can `use` one file, and share what both need:

```rove
let password = "open sesame"

fn title_ok(title) = title.length <= 12    # both use this

server fn save(title, word):               # never in the page
    if word != password:
        return err("wrong password")
    if not title_ok(title):
        return err("that's too long")
    return ok("saved {title}")

print(save("Milk", "open sesame"))
print(save("Milk", "please"))
```

```output
ok("saved Milk")
err("wrong password")
```

A value at the top of a file that nothing uses stays in the page, and so
does one that the page's code uses too. Without `fn` after it, `server` is
a name like any other.

## Functions without names

> `fn(` [*parameter*, ...] `) =` *expression*

makes a function value. It's a single expression. When a function needs
several lines, make a named function, which can be made inside another
function.

## Functions are values

Any function, built-in or your own, can be stored, passed and returned
like any other value. Functions from a library (`math.sqrt`) can too.
Functions from C (`c fn`) can only be called; wrap them in a Rove
function to pass them around.

## Scope

A name made in a function belongs to that function's call. Each call gets
fresh names. A function can use and change (if `var`) the names of the
blocks around it, including the top level of the file.

Blocks (`if`, loops, `match` cases, sections) have their own names too: a
name made inside is not visible after the block ends.

## Closures

A function made inside another function, or a function without a name,
keeps the names around it alive for as long as it exists. Each call of
the outer function, and each time round a loop, makes separate names:

```rove
fn make_counter():
    var count = 0
    fn bump():
        count += 1
        return count
    return bump

let a = make_counter()
let b = make_counter()
a()
print(a(), b())

var fs = []
for i in 1...3:
    fs.add(fn() = i * 10)
print(map(fs, fn(f) = f()))
```

```output
2 1
[10, 20, 30]
```

## Recursion

Functions can call themselves. A function that calls itself without end
stops the program with a message naming it, rather than crashing.
