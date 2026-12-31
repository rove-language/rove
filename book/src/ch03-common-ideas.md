# Common Programming Ideas

This chapter covers the ideas that nearly every program uses: names and
values, numbers, text, true and false, lists, decisions and loops. If you
already know another language, most of this will feel familiar, but keep an
eye out for the places where Rove makes a different choice, especially
`let` and `var`.

## Names and values: `let` and `var`

A program works with *values*: numbers, pieces of text, lists and so on.
To use a value more than once, you give it a name.

```rove
let name = "Ava"
var apples = 3
apples += 2
print("{name} has {apples} apples")
```

```output
Ava has 5 apples
```

Rove has two ways to make a name, and the choice says something useful:

- `let` means **this stays the same**. Once a `let` name has a value, it
  keeps it.
- `var` means **this can vary**. You can give it a new value, or change it
  in place.

Use `let` by default, and switch to `var` only when a value really needs to
change. When you read a program, every `let` tells you "you don't need to
track this one", which makes code much easier to follow.

Rove checks this before running. Trying to change a `let` is caught as a
mistake:

```rove error
let lives = 3
print("Lives: {lives}")
lives -= 1
```

```output
Error: "lives" was made with let, so it can't change.
  --> main.rv, line 3
   |
 3 | lives -= 1
   | ^^^^^

  Fix: if it needs to change, make it with var instead of let:
           var lives = ...
```

Notice that `print("Lives: ...")` never ran. The whole program is checked
first, and if there is a mistake, nothing runs.

A name can only be made once in the same place, too. Making `lives` a
second time is reported, so you can't accidentally lose the first one:

```rove error
let lives = 3
let lives = 5
```

```output
Error: there is already something called "lives" here.
  --> main.rv, line 2
   |
 2 | let lives = 5
   |     ^^^^^

  Fix: to change it, write lives = ... (without let or var),
       or pick a different name.
```

Names are made of letters, digits and underscores, and start with a letter.
The Rove style is lowercase words joined with underscores, like
`high_score` or `total_price`.

### Changing a `var`

A `var` can be given a new value with `=`, or updated with a shortcut:

```rove
var score = 10
score = 20       # a new value
score += 5       # add:       25
score -= 3       # subtract:  22
score *= 2       # multiply:  44
score /= 4       # divide:    11
print(score)
```

```output
11
```

## Numbers

Rove has one kind of number, written `number`, and it handles both whole
numbers and decimals:

```rove
print(2 + 3 * 4)
print((2 + 3) * 4)
print(7 / 2)
print(8 / 2)
print(7 % 3)
print(2.5 * 2)
```

```output
14
20
3.5
4
1
5
```

A few things to notice:

- Multiplication and division happen before addition and subtraction, as in
  maths. Use parentheses to change the order.
- `/` is real division. `7 / 2` is `3.5`, not `3`. When the answer is whole,
  like `8 / 2`, it prints as a whole number.
- `%` gives the *remainder* after dividing: `7 % 3` is `1`. It's handy for
  checking whether a number is even (`n % 2 == 0`).
- A decimal that happens to be whole, like `2.5 * 2`, prints without a
  decimal point.

### How decimals print

Decimals in computers are stored in binary, so most of them are very
slightly off. Rove rounds them to 10 places when it shows them, which
hides that noise:

```rove
print(0.1 + 0.2)
print(10 / 3)
print(2 / 3)
```

```output
0.3
3.3333333333
0.6666666667
```

To show a number with a set number of digits, put a *settings tag* on it
inside the text. You'll learn all about settings tags in Chapter 5; here's
a first taste:

```rove
let price = 9.99
let qty = 3
print("Total: {price * qty <digits: 2>}")
print("Average: {10 / 3 <digits: 1>}")
```

```output
Total: 29.97
Average: 3.3
```

### Whole numbers never silently overflow

Whole numbers in Rove are 64-bit, so they go up to
9,223,372,036,854,775,807. In C and many other languages, going past the
limit quietly wraps around to a huge negative number, which causes some of
the worst bugs in software. Rove stops instead and tells you:

```rove stops
var big = 9223372036854775807
print(big)
big += 1
```

```output
9223372036854775807
Stopped: this number got too big for a whole number (the most is 9223372036854775807).
  --> main.rv, line 3
   |
 3 | big += 1
   | ^^^

  Fix: if you need bigger numbers, use a decimal, like 1.0 * x.
```

That's the difference between an *Error* and a *Stop*. An `Error:` is found
before the program runs. A `Stopped:` happens while it runs, when a value
turns out to be impossible to work with. Either way, Rove points at the
exact line.

Dividing by zero stops the program the same way.

## Text

Text goes between double quotes. You've already seen slots: curly braces
inside text drop a value in, and they can hold any calculation.

```rove
let name = "Mia"
let age = 12
print("{name} is {age}, and next year she'll be {age + 1}.")
print("Her name has {name.length} letters, or {name.upper()} when shouting.")
```

```output
Mia is 12, and next year she'll be 13.
Her name has 3 letters, or MIA when shouting.
```

Some characters need a backslash in front of them to go inside text:

| Write | To get |
| --- | --- |
| `\n` | a new line |
| `\t` | a tab |
| `\"` | a double quote |
| `\\` | a backslash |
| `\{` and `\}` | real curly braces, not a slot |
| `\u{2713}` | any character by its Unicode number (here, ✓) |

```rove
print("one\ntwo")
print("She said \"hi\" \u{2713}")
print("Use \{name\} to make a slot.")
```

```output
one
two
She said "hi" ✓
Use {name} to make a slot.
```

### Joining text

`+` joins two pieces of text:

```rove
let greeting = "Hi, " + "Ava"
var line = "Rove"
line += " rocks"
print(greeting, "/", line)
```

```output
Hi, Ava / Rove rocks
```

But `+` won't join text and a number. That's a mistake Rove catches, with
a suggestion:

```rove error
let total = 42
print("Total: " + total)
```

```output
Error: I can't add text and a number.
  --> main.rv, line 2
   |
 2 | print("Total: " + total)
   |                 ^

  Fix: put the value inside the text with curly braces, like "Total: {total}"
```

Slots are almost always the clearest way to build text. When you really
need to convert, `text(42)` turns any value into text, and `number("42")`
turns text into a number.

Text has many more tools, like `.split()`, `.replace()` and `.find()`.
Chapter 6 covers them.

## True, false and nothing

Comparisons give back `true` or `false`:

```rove
print(3 > 2, 3 == 4, 3 != 4, "apple" < "banana")
print(10 >= 10 and 2 <= 1)
print(10 >= 10 or 2 <= 1)
print(not true)
```

```output
true false true true
false
true
false
```

- `==` means "is equal to" and `!=` means "is not equal to". A single `=`
  *stores* a value, so `if age = 12:` is a mistake, and Rove tells you so.
- `and`, `or` and `not` are words, so conditions read aloud naturally.
- Rove doesn't allow chains like `1 < x < 10`. Write `1 < x and x < 10`,
  which says exactly what it means.

`nothing` is the value that means "no value here". A function that has
nothing to give back gives back `nothing`, and `.find()` gives back
`nothing` when it can't find what you asked for. Chapter 10 shows how Rove
helps you deal with it safely.

### What counts as true

An `if` usually checks a comparison, but it can check any value. `false`,
`nothing`, `0`, empty text `""` and an empty list `[]` count as false.
Everything else counts as true:

```rove
for v in [0, 1, "", "x", [], [0], nothing, false]:
    if v:
        print("yes") <end: space>
    else:
        print("no") <end: space>
print("")
```

```output
no yes no yes no yes no no
```

(`<end: space>` is a settings tag on `print`: it ends with a space instead
of a new line, to keep the output on one line.)

Even so, a comparison like `if items.length > 0:` usually says what you
mean more clearly than `if items:`.

## Lists

A list holds several values in order, between square brackets:

```rove
let fruits = ["apple", "kiwi", "mango"]
print(fruits)
print(fruits[0], fruits[2])
print("There are {fruits.length} fruits")
```

```output
["apple", "kiwi", "mango"]
apple mango
There are 3 fruits
```

Positions start at 0, so `fruits[0]` is the first item, and the last is at
`fruits.length - 1`. Asking for a position that doesn't exist stops the
program with a helpful message:

```rove stops
let colours = ["red", "green", "blue"]
print(colours[3])
```

```output
Stopped: there's no item at position 3. It has 3 items, at positions 0 to 2.
  --> main.rv, line 2
   |
 2 | print(colours[3])
   |              ^

  Fix: positions start at 0, so the last one is length - 1.
```

A list made with `var` can grow:

```rove
var evens = []
evens.add(2)
evens.add(4)
print(evens)
```

```output
[2, 4]
```

A long list can be spread over several lines. A comma after the last item
is fine:

```rove
let planets = [
    "Mercury",
    "Venus",
    "Earth",
]
print(planets.length)
```

```output
3
```

Chapter 6 covers lists in depth, along with dictionaries.

## Decisions: `if`

`if` runs a block only when its condition is true. `else if` adds more
conditions, and `else` catches everything else:

```rove
let temperature = 18
if temperature > 25:
    print("Hot")
else if temperature > 15:
    print("Mild")
else:
    print("Cold")
```

```output
Mild
```

The block always starts on the next line, indented. Rove doesn't allow
`if x: print(x)` on one line, so every `if` looks the same.

### Picking a value

When all you need is one of two values, an `if` can give it to you on one
line:

```rove
let temperature = 18
let word = if temperature > 15: "Mild" else: "Cold"
print(word)
```

```output
Mild
```

This one always has an `else`, because there must be a value either way. It
goes anywhere a value goes, even inside text: `"{if n == 1: "note" else:
"notes"}"`.

## Loops

### `for`: once for each item

`for` runs its block once for every item in a list, giving each item a name:

```rove
for fruit in ["apple", "kiwi", "mango"]:
    print("I like {fruit}")
```

```output
I like apple
I like kiwi
I like mango
```

### Ranges

Three dots make a *range*: `1...5` means 1, 2, 3, 4 and 5. Both ends are
included, so it reads the way you'd say it out loud: "one to five".

```rove
for i in 1...3:
    print("{i} x 7 = {i * 7}")
let n = 0
print(0...n - 1)
```

```output
1 x 7 = 7
2 x 7 = 14
3 x 7 = 21
[]
```

A range only counts up. When its end is smaller than its start, it's
empty, so `for i in 0...n - 1` runs no times at all when `n` is 0, which
is what you want when looping over every position of something that may
be empty. To count down, sort a range high first:

```rove
let countdown = sort(1...5) <order: high_first>
print(countdown)
```

```output
[5, 4, 3, 2, 1]
```

Writing a range that can never count up, like `5...1`, is a mistake Rove
points out before the program runs.

### `while`: as long as something is true

```rove
var countdown = 3
while countdown > 0:
    print(countdown)
    countdown -= 1
print("Lift off!")
```

```output
3
2
1
Lift off!
```

### `break` and `continue`

`break` leaves a loop straight away. `continue` skips the rest of this time
round and moves on to the next:

```rove
for n in 1...10:
    if n % 2 == 0:
        continue          # skip even numbers
    if n > 7:
        break             # stop at the first odd number above 7
    print(n) <end: space>
print("")
```

```output
1 3 5 7
```

## Putting it together: FizzBuzz

Here's a famous small puzzle that uses most of this chapter. Count from 1
to 15, but say "Fizz" for multiples of 3, "Buzz" for multiples of 5, and
"FizzBuzz" for multiples of both:

```rove
for n in 1...15:
    if n % 15 == 0:
        print("FizzBuzz") <end: space>
    else if n % 3 == 0:
        print("Fizz") <end: space>
    else if n % 5 == 0:
        print("Buzz") <end: space>
    else:
        print(n) <end: space>
print("")
```

```output
1 2 Fizz 4 Buzz Fizz 7 8 Fizz Buzz 11 Fizz 13 14 FizzBuzz
```

## What kind of value is it?

`kind` tells you what kind of value you have, as text:

```rove
print(kind(42), kind(2.5), kind("hi"), kind(true), kind([1]), kind(nothing))
```

```output
number number text bool list nothing
```

You won't need it often, since Rove works out kinds for you, but it's
useful when a value comes from outside, like a JSON file.

## Summary

You now know Rove's everyday building blocks: `let` and `var`, numbers that
never silently overflow, text with slots, `true`/`false`/`nothing`, lists,
`if`, `for`, ranges and `while`. Next, you'll learn to package code up into
functions.
