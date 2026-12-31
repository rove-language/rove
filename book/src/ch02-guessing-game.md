# Programming a Guessing Game

Let's jump in and build a small, real program together. It's a classic: the
computer picks a secret number from 1 to 100, you guess, and it tells you
whether your guess was too small or too big until you get it.

Don't worry about understanding every detail yet. This chapter shows you a
lot of Rove at once, quickly. The chapters after it go back over each idea
slowly.

## Asking for a guess

Start a new file called `main.rv`. First, the program needs to ask the
player for a guess and read what they type:

```rove stdin=50
print("Guess the number!")
let guess = input("Your guess: ")
print("You guessed {guess}")
```

```console
$ rove run main.rv
Guess the number!
Your guess: 50
You guessed 50
```

There are three new things here.

`input("Your guess: ")` shows the words `Your guess: `, waits for the
player to type something and press Enter, and gives back what they typed,
as text.

`let guess = ...` stores that text under the name `guess`, so we can use it
later. A name made with `let` holds the same value for as long as it exists.

`"You guessed {guess}"` is text with a *slot* in it. Curly braces inside
text drop a value in. You can put any value, or even a small calculation,
inside the braces.

## Comparing the guess

Next, the program needs a secret number to compare against. We'll pick a
random one later. For now, a fixed secret makes the program easier to test,
because it behaves the same every time:

```rove stdin=30
let secret = 42

print("Guess the number!")
let answer = input("Your guess: ")
let guess = number(answer)

if guess < secret:
    print("Too small!")
else if guess > secret:
    print("Too big!")
else:
    print("You got it!")
```

```console
$ rove run main.rv
Guess the number!
Your guess: 30
Too small!
```

`input` always gives back text, even when the player types digits. Text
and numbers are different kinds of values in Rove, and you can't compare
the text `"30"` with the number `42`. `number(answer)` turns the text into
a number.

The `if`, `else if` and `else` lines make a decision. Rove checks each
condition in turn and runs the indented lines under the first one that is
true. If none is true, it runs the lines under `else`.

Notice the colons and the indentation. A line ending in `:` starts a
*block*, and the lines that belong to it are indented underneath. Rove uses
indentation instead of curly braces, so how your code looks is how it
works. Four spaces per level is the standard.

## Letting the player guess again

One guess isn't much of a game. A `while` loop repeats its block as long as
its condition is true. With `while true`, it repeats forever, until a
`break` line stops it:

```rove stdin=30\n60\n42
let secret = 42
print("Guess the number!")

while true:
    let guess = number(input("Your guess: "))
    if guess < secret:
        print("Too small!")
    else if guess > secret:
        print("Too big!")
    else:
        print("You got it!")
        break
```

```console
$ rove run main.rv
Guess the number!
Your guess: 30
Too small!
Your guess: 60
Too big!
Your guess: 42
You got it!
```

The `let guess` line now sits *inside* the loop, so each time round the
loop gets a fresh `guess`.

## Counting the guesses

Let's tell the player how many tries they took. That needs a value that
*changes*, which is what `var` is for:

```rove stdin=30\n60\n42
let secret = 42
var tries = 0

while true:
    let guess = number(input("Your guess: "))
    tries += 1
    if guess < secret:
        print("Too small!")
    else if guess > secret:
        print("Too big!")
    else:
        print("You got it in {tries} tries!")
        break
```

```console
$ rove run main.rv
Your guess: 30
Too small!
Your guess: 60
Too big!
Your guess: 42
You got it in 3 tries!
```

`var tries = 0` makes a name whose value can vary. `tries += 1` adds one to
it. If you had written `let tries = 0` instead, Rove would refuse to run
the program and tell you why:

```rove error
let tries = 0
tries += 1
```

```output
Error: "tries" was made with let, so it can't change.
  --> main.rv, line 2
   |
 2 | tries += 1
   | ^^^^^

  Fix: if it needs to change, make it with var instead of let:
           var tries = ...
```

This is what Rove's error messages look like. Each one says what's wrong
in plain words, points at the exact spot, and usually suggests a fix.

## When the player types something that isn't a number

What if the player types `fifty`? Try it with the program as it stands:

```rove stops stdin=fifty
let guess = number(input("Your guess: "))
print("You guessed {guess}")
```

```output
Your guess: Stopped: "fifty" is not a number.
  --> main.rv, line 1
   |
 1 | let guess = number(input("Your guess: "))
   |             ^^^^^^
```

The program *stops*. Rove never carries on with a value that doesn't make
sense; it stops and shows exactly where things went wrong. (The report
starts right after `Your guess: ` because the player's Enter key is what
normally moves to a new line, and here the input came from a file.)

Stopping is a safe default, but a game should be friendlier. Rove's
`attempt` runs a piece of code and, instead of stopping, gives back one of
two *results*: `ok(value)` if it worked, or `err(why)` if it didn't. A
`match` then picks the case that fits:

```rove stdin=fifty\n50
let answer = input("Your guess: ")
match attempt(fn() = number(answer)):
    ok(guess) => print("You guessed {guess}")
    err(why) => print("\"{answer}\" isn't a number.")
```

```console
$ rove run main.rv
Your guess: fifty
"fifty" isn't a number.
```

`fn() = number(answer)` is a small function with no name. `attempt` runs
it and catches any stop inside it. You'll meet functions without names in
Chapter 4, `match` in Chapter 8, and results in Chapter 10.

Also notice `\"` in the text: a backslash before a double quote puts a
real quote inside the text instead of ending it.

## A random secret

Finally, the secret should be different every game. Rove's `random`
library has what we need. `use random` brings it in, and
`random.whole(1, 100)` gives a whole number from 1 to 100, both ends
included.

## The finished game

Here is everything together. We've also let the player type `q` to give
up. (An empty answer quits too, which also means the program ends neatly
if its input runs out.)

```rove stdin=50\nseventy\n25\nq
use random

let secret = random.whole(1, 100)
var tries = 0

print("I'm thinking of a number from 1 to 100. Type q to give up.")

while true:
    let answer = input("Your guess: ").trim()
    if answer == "q" or answer == "":
        print("The number was {secret}. Thanks for playing!")
        break
    match attempt(fn() = number(answer)):
        err(_) =>
            print("\"{answer}\" isn't a number. Try again.")
        ok(guess) =>
            tries += 1
            if guess < secret:
                print("Too small!")
            else if guess > secret:
                print("Too big!")
            else:
                print("You got it in {tries} tries!")
                break
```

```console
$ rove run main.rv
I'm thinking of a number from 1 to 100. Type q to give up.
Your guess: 50
Too big!
Your guess: seventy
"seventy" isn't a number. Try again.
Your guess: 25
Too small!
Your guess: 37
Too small!
Your guess: 43
Too big!
Your guess: 40
You got it in 5 tries!
```

A few things are new in the finished version:

- `.trim()` after `input(...)` removes spaces from both ends of the text, so
  `" 50 "` counts as `50`. Text has many tools like this, called *methods*,
  that you use with a dot.
- `or` joins two conditions: the `if` is true when either one is.
- `err(_)`: the `_` means "there's a value here, but I don't need it."
- A `match` case can be followed by an indented block of several lines,
  just like an `if`.

## Summary

In one small program you've used `let` and `var`, text with slots,
`input`, `number`, `if`/`else if`/`else`, a `while` loop with `break`, a
library (`random`), a function without a name, `attempt` and `match`. You
have also seen Rove catch a mistake before running, and stop safely on a
bad value while running.

The next chapters take each of these ideas one at a time, starting with
the basics every program needs.
