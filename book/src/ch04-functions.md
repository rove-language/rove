# Functions

A function is a piece of code with a name. You write it once and use it as
often as you like. Functions are how you break a big problem into small
ones, and how you stop repeating yourself.

## Making a function

`fn` makes a function. After the name come the *parameters*, the values the
function needs, in parentheses. The function's code is the indented block
underneath:

```rove
fn area(width, height):
    return width * height

print(area(4, 5))
print(area(10, 2))
```

```output
20
20
```

`return` ends the function and hands a value back to whoever called it.
When you *call* `area(4, 5)`, `width` is 4 and `height` is 5 inside the
function, and the call is replaced by the value it returns.

### One-line functions

When a function is just one calculation, write it on one line with `=`:

```rove
fn double(x) = x * 2
fn is_even(n) = n % 2 == 0

print(double(21), is_even(7))
```

```output
42 false
```

This is exactly the same as writing a block with a `return`; it's just
shorter.

### Functions that give back nothing

Not every function calculates something. Some just *do* something, like
printing. A function that never reaches a `return` with a value gives back
`nothing`:

```rove
fn shout(word):
    print(word.upper() + "!")

shout("hello")
let result = shout("again")
print(result)
```

```output
HELLO!
AGAIN!
nothing
```

### Returning early

`return` can appear anywhere, and the function stops right there. It's a
clean way to handle special cases first:

```rove
fn describe(n):
    if n < 0:
        return "negative"
    if n == 0:
        return "zero"
    return "positive"

print(describe(-4), describe(0), describe(9))
```

```output
negative zero positive
```

### Order doesn't matter

A function can be used above the line where it's made. Rove reads the whole
file before running it, so you can put your main code at the top and the
helper functions below, or the other way round, whichever reads better:

```rove
print(twice(4))

fn twice(x) = x * 2
```

```output
8
```

## Default values

A parameter can have a default, used when the caller leaves it out:

```rove
fn greet(name, greeting = "Hello", end = "!"):
    return "{greeting}, {name}{end}"

print(greet("Ava"))
print(greet("Ava", "Hi"))
print(greet("Ava", "Hey", "?"))
```

```output
Hello, Ava!
Hi, Ava!
Hey, Ava?
```

A default can even use an earlier parameter:

```rove
fn rect_area(width, height = width):
    return width * height

print(rect_area(4, 5))   # a rectangle
print(rect_area(3))      # a square: height defaults to width
```

```output
20
9
```

Calling a function with the wrong number of values is caught before running:

```rove error
fn add(a, b) = a + b
print(add(1))
```

```output
Error: add needs 2 values (a, b), but got 1.
  --> main.rv, line 2
   |
 2 | print(add(1))
   |       ^^^
```

## Giving values by name

Values are given in order. You can also give them by name, in any order:

```rove
fn move(item, from, to = "the shelf"):
    return "{item}: {from} to {to}"

print(move("tea", "the box", "the counter"))
print(move("tea", to: "the counter", from: "the box"))
print(move(from: "the box", item: "milk"))
```

```output
tea: the box to the counter
tea: the box to the counter
milk: the box to the shelf
```

Names are worth writing when two values are easy to mix up, like `from` and
`to` here. The ones without names come first.

## Saying what a function takes

Rove works out what your function does with its values, so you don't have to
say anything about them. When a function is used in many places, though, it
helps to say what kind of value each one is:

```rove error
fn total(price: number, count: number = 1) = price * count

print(total(3, 2))
print(total("3", 2))
```

```output
Error: total needs a number for price, but this is text.
  --> main.rv, line 4
   |
 4 | print(total("3", 2))
   |             ^^^
```

The kinds are `number`, `text`, `bool`, `list`, `dict`, `function`, and the
types you'll make in Chapter 7. Rove finds a mix-up before the program runs
when it can. When the value comes from outside, like a file, it can't know
yet; then the program stops at the call that gave the wrong value, instead of
somewhere further on.

A value that may be missing says so with `or nothing`:

```rove
fn greet(name: text or nothing) = "Hello, {name or "whoever you are"}!"

print(greet("Mia"))
print(greet(nothing))
```

```output
Hello, Mia!
Hello, whoever you are!
```

> **Default values or settings?** Rove has a second way to make a function
> flexible: *settings*, given with a tag like `greet("Ava") <style: formal>`.
> Use a parameter for the *data* the function works on, and a setting for
> *how* it does its work. Chapter 5 explains settings in full.

## Giving back several values

A function returns one value, but that value can be a list:

```rove
fn min_max(numbers) = [min(numbers), max(numbers)]

let range = min_max([3, 9, 1, 4])
print("lowest {range[0]}, highest {range[1]}")
```

```output
lowest 1, highest 9
```

For anything more than two or three values, a *type* with named fields is
clearer. Chapter 7 shows how.

## Functions calling themselves

A function can call itself. This is called *recursion*, and it's a natural
fit for problems that contain smaller copies of themselves:

```rove
fn factorial(n):
    if n <= 1:
        return 1
    return n * factorial(n - 1)

print("10! = {factorial(10)}")
```

```output
10! = 3628800
```

Every recursive function needs a way to stop. If it forgets, Rove notices
and says so, instead of crashing mysteriously:

```rove stops
fn down(n) = down(n + 1)
print("start")
down(0)
```

```output
start
Stopped: down kept calling itself and never stopped.
  --> main.rv, line 1
   |
 1 | fn down(n) = down(n + 1)
   |    ^^^^

  Fix: make sure it has a way to stop, like:
           if n == 0:
               return 0
```

## Names inside functions

Names made inside a function belong to that function. They're made fresh
each time it runs, and they can't be seen from outside:

```rove
var total = 0

fn add_to_total(n):
    total += n          # a function can use and change the names around it

fn tidy():
    let total = 100     # a new name, only inside tidy
    return total

add_to_total(5)
add_to_total(2)
print(tidy(), total)
```

```output
100 7
```

## Lists given to functions are shared

When you hand a list to a function, the function gets *the same list*, not
a copy. If the list was made with `var`, the function can change it:

```rove
fn add_bonus(scores):
    scores.add(100)

var mine = [70, 85]
add_bonus(mine)
print(mine)
```

```output
[70, 85, 100]
```

If the list was made with `let`, Rove keeps its promise that it stays the
same, even inside the function, and tells you before the program runs:

```rove error
fn add_bonus(scores):
    scores.add(100)

let fixed = [70, 85]
add_bonus(fixed)
```

```output
Error: "fixed" was made with let, but add_bonus changes it.
  --> main.rv, line 5
   |
 5 | add_bonus(fixed)
   |           ^^^^^

  Fix: make it with var instead of let:
           var fixed = ...
```

Chapter 6 explains exactly when lists are shared and when they're copied.

## Functions are values

A function is a value like any other. You can store it under a new name,
put it in a list, and pass it to another function:

```rove
fn add(a, b) = a + b
let plus = add
print(plus(2, 3), kind(plus))

fn apply_twice(f, x) = f(f(x))
fn triple(n) = n * 3
print(apply_twice(triple, 2))
```

```output
5 function
18
```

Built-in functions are values too. `map` runs a function on every item of a
list and collects the answers, and `filter` keeps the items for which a
function says `true`:

```rove
fn triple(n) = n * 3
fn is_big(n) = n > 10

print(map([1, 2, 3, 4, 5], triple))
print(filter([3, 15, 8, 22], is_big))
print(map([1.25, 2.5, 3.75], round))
```

```output
[3, 6, 9, 12, 15]
[15, 22]
[1, 3, 4]
```

## Functions without names

Making a named function just to pass it once to `map` is clumsy. Instead,
write the function right where it's used, with `fn` but no name:

```rove
let scores = [55, 91, 48, 77]
print(filter(scores, fn(s) = s > 50))
print(map(scores, fn(s) = s + 5))

let shout = fn(word) = word.upper() + "!"
print(shout("hey"))
```

```output
[55, 91, 77]
[60, 96, 53, 82]
HEY!
```

A function without a name is always a one-line `fn(...) = ...`. When you
need several lines, make a named function instead; you can make it right
inside the function that uses it.

## Functions inside functions, and closures

A function made inside another function can use the values around it. It
even keeps them after the outer function has finished. A function that
holds on to values like this is called a *closure*:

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
a()
print("a counted to {a()}, b counted to {b()}")
```

```output
a counted to 3, b counted to 1
```

Each call to `make_counter` makes its own `count`, so `a` and `b` count
separately.

Functions without names capture values the same way. Here, `amount` is
captured from `add_to_all`'s parameters:

```rove
fn add_to_all(items, amount):
    return map(items, fn(x) = x + amount)

print(add_to_all([1, 2, 3], 10))
```

```output
[11, 12, 13]
```

And each time round a loop gets its own value, so functions made in a loop
remember the value from their own time round:

```rove
var makers = []
for i in 1...3:
    makers.add(fn() = i * 100)
for m in makers:
    print(m()) <end: space>
print("")
```

```output
100 200 300
```

## Summary

Functions take parameters, which can have defaults and can say what kind of
value they take, and give back a value with `return` (or `nothing`). Values
are given in order or by name. One-line functions use `=`. Functions are values:
you can store them, pass them to `map` and `filter`, write them without a
name, and make them inside other functions, where they capture the values
around them.

You've already seen a couple of settings tags, like `<end: space>` on
`print` and `<digits: 2>` in text. The next chapter is all about them.
