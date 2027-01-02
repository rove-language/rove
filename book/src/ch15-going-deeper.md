# Going Deeper: Speed, Building and Memory

So far, we've focused on writing Rove. This chapter looks underneath: how a
Rove program becomes a real program, how to build it for sharing, how to
find the slow parts, and how Rove handles numbers and memory. None of this
is needed for everyday programming, but knowing it helps you write fast
programs, and makes the "compiles to C" half of Rove's promise concrete.

## From `.rv` to a running program

When you run `rove run main.rv`, your code goes through five stages:

```text
 main.rv ─► reader ─► checker ─► settings ─► translator ─► C compiler ─► program
             tree     mistakes    each call's    C code       (cc, gcc
                      before      full settings               or clang)
                      running
```

1. The **reader** turns your text into a tree that describes the program.
   Mistakes in the shape of the code, like a missing colon, are found here.
2. The **checker** looks for mistakes in what the code means: unknown
   names, changing a `let`, wrong numbers of values, bad settings, sure
   type errors.
3. The **settings** stage works out the full settings for every call:
   from its tag, then the `using` blocks around it, then `using` lines,
   then defaults. After this, every call knows exactly how it should
   behave, before the program ever runs.
4. The **translator** writes a C program.
5. Your **C compiler** turns that into machine code.

Because the settings are all worked out in step 3, a settings tag costs
nothing while your program runs. `sort(xs) <method: merge>` compiles to a
direct call to the merge sort; there's no checking of options at run time.

### Seeing the C

`rove c` shows the C code Rove writes. The start of it is Rove's runtime
(the code every program needs: values, lists, text, the garbage collector
and so on), and your program comes at the end. For this program:

```rove
fn double(x) = x * 2
print(double(21))
```

```output
42
```

the end of `rove c main.rv` looks like this:

```c
/* fn double */
static RV fn_double(RvFunc *self, int argc, RV *argv, const RV *settings) {
    (void)self; (void)argc; (void)argv; (void)settings;
    rv_enter(RW(0, 1, 4, 6), "double");
    RV v_x_1 = argv[0];
    { RV _r = rv_mul(v_x_1, rv_whole(2LL), RW(0, 1, 18, 1)); rv_leave(); return _r; }
    rv_leave();
    return rv_nothing();
}
```

Every Rove value is an `RV`, a small C struct that holds either a number,
`true`/`false` or `nothing` directly, or points to text, a list or another
larger value. The `RW(...)` values record where in your file each step
came from, which is how a `Stopped:` report can point at the exact line and
column.

You never need to read this to use Rove, but it's there if you're curious,
and it's how you can check what Rove does with your code.

## `rove run` and `rove build`

| Command | What it makes | Best for |
| --- | --- | --- |
| `rove run main.rv` | a quick build, cached, then runs it | writing and trying code |
| `rove build main.rv` | a fully optimized program file | sharing and heavy work |

Both give the same results. `rove run` keeps its builds in a cache, so
running an unchanged program a second time skips compiling entirely.

`rove build` makes a program named after your file. `-o` picks another
name:

```console
$ rove build main.rv -o tracker
Built tracker
```

### Programs that run anywhere: `--static`

A normal build uses the system's shared C libraries, so it runs on
computers like yours. `--static` puts everything the program needs inside
one file, so you can copy it to another Linux computer that doesn't have
Rove, or even a C compiler:

```console
$ rove build main.rv --static
Built main
```

The file is bigger (around a megabyte instead of tens of kilobytes) but has
no dependencies.

### Other kinds of computers: `--target`

`--target` builds for a different kind of computer, like a Raspberry Pi
(`aarch64-linux-musl`), using `zig cc` as a cross-compiler, or whichever C
compiler the `ROVE_CC` environment variable names:

```console
$ rove build robot.rv --target aarch64-linux-musl
```

> **Coming later:** building for Windows. Today, Rove builds for Linux and
> macOS, and for web browsers with `rove build --web` (Chapter 18). See
> Chapter 19.

## How fast is it?

Rove code that works with numbers, loops and function calls compiles down
to straightforward C, so it runs many times faster than an interpreted
language. As one data point, this loop:

```rove
var total = 0
var i = 0
while i < 30000000:
    total += i % 7
    i += 1
print(total)
```

```output
89999995
```

ran in about 0.08 seconds as a `rove build` program, against about 2.6
seconds for the same loop in Python 3.13, on the computer this book was
tested on. A recursive `fib(32)` was about seven times faster than Python.

Be careful with numbers like these. They depend on the computer, and on
what the program does. Code that builds very large lists, for example,
spends much of its time managing memory, and today runs at speeds closer to
Python's. Rove is young, and its runtime will get faster; but the honest
advice is the same as in any language: measure your own program.

## Finding the slow part: `rove time`

Guessing which part of a program is slow is famously unreliable. `rove
time` runs a program and reports how long each *named section* took
(Chapter 9), so you don't have to guess. Here's a prime number sieve with
two sections:

```rove
let limit = 1000000
var is_prime = []

<sieve>:
    for i in 0...limit:
        is_prime.add(true)
    var p = 2
    while p * p <= limit:
        if is_prime[p]:
            var m = p * p
            while m <= limit:
                is_prime[m] = false
                m += p
        p += 1

<count>:
    var count = 0
    for i in 2...limit:
        if is_prime[i]:
            count += 1
    print("{count} primes up to {limit}")
```

```output
78498 primes up to 1000000
```

```console
$ rove time main.rv
78498 primes up to 1000000

Time in each section:
  <sieve>                      89.037 ms         1 run   (line 4)
  <count>                      23.830 ms         1 run   (line 16)
```

(Your times will differ.) Now you know where to look. Sections cost almost nothing, so it's fine to
leave them in.

## Waiting for several things at once: `spawn` and `await`

Often a slow program isn't working hard. It's waiting: for a website, for
another program, for a clock. Then the way to make it faster is to wait for
several things at the same time.

`spawn` starts a call as a **task**, and goes straight on to the next line.
`await` waits for the task and gives you what the call gave back:

```rove
use time

fn load(name):
    time.sleep(0.05)    # stands in for a slow website
    return "the {name} page"

let start = time.now()
let weather = spawn load("weather")
let news = spawn load("news")

print(await weather)
print(await news)
print(time.now() - start < 0.09)
```

```output
the weather page
the news page
true
```

Each page takes 0.05 seconds, but both together take 0.05 as well, not
0.1. With `http.get` in place of `load`, that's two real pages at once.

For a whole list, start a task for each item and await the list. The answers
come in the list's order, whichever was done first:

```rove
use time

fn load(name):
    time.sleep(0.01)
    return "the {name} page"

let pages = await map(["home", "shop", "about"], fn(name) = spawn load(name))
print(pages)
```

```output
["the home page", "the shop page", "the about page"]
```

And when you need only the quickest answer, `await first(tasks)` gives it to
you and cancels the rest. That also makes a time limit:

```rove
use time

fn slow():
    time.sleep(20)
    return "done at last"

fn too_late():
    time.sleep(0.05)
    return "that took too long"

print(await first([spawn slow(), spawn too_late()]))
```

```output
that took too long
```

Three rules keep tasks from surprising you:

- **Nothing is left behind.** A function waits for the tasks it started
  before it ends.
- **No failure is missed.** If a task stops, `await` stops with the same
  message. If nothing awaits it, the function that started it stops instead.
- **Only waiting overlaps.** Tasks take turns to work things out, on one
  processor core, and the turn passes only where a task waits. So two tasks
  can't trip over each other changing the same list, but tasks don't make
  calculations any faster.

> **In the browser** and with `rove run --js`, tasks run one after another.
> The answers are the same, it just takes longer. The exception is
> `await first`: there, the first task in the list is always the winner.

## Speed settings

Following Rove's design rules, every speed choice is a setting on one
thing, never a switch for the whole program. Today, the main ones are on
`sort`:

- `<method: radix>` sorts numbers and text without comparing them one pair
  at a time, which is very fast on large lists of numbers.
- `<stable: no>` lets `auto` pick a faster method when you don't care
  about the order of ties.

```rove
var big = []
var x = 12345
for i in 1...100000:
    x = (x * 1103515245 + 12345) % 2147483648
    big.add(x)
sort(big) <method: radix>
print(big[0] <= big[1], big.length)
```

```output
true 100000
```

And `using` lets you aim a speed setting at the part of a program that
needs it: `using sort <method: radix> in <reports>`.

## Numbers in detail

Rove's `number` is really two kinds underneath, chosen automatically:

- **Whole numbers** are 64-bit integers, from -9,223,372,036,854,775,808
  to 9,223,372,036,854,775,807. Arithmetic that would go past either end
  stops the program with a clear message, instead of silently wrapping
  around the way C does.
- **Decimals** are 64-bit floating point numbers (`double` in C), the same
  as Python's `float` and JavaScript's numbers.

A whole number becomes a decimal only when a calculation needs it, like
`7 / 2`. Whole and decimal numbers compare as you'd expect: `1 == 1.0` is
`true`.

```rove
print(9223372036854775807)
print(3037000499 * 3037000499)
print(9223372036854775807 * 1.0 * 10)
print(7 / 2, 8 / 2, kind(7 / 2))
```

```output
9223372036854775807
9223372030926249001
9.223372036854776e+19
3.5 4 number
```

> **Coming later:** the design includes settings on numbers themselves,
> like `<size: 8>` for an 8-bit number in hardware code, and
> `<overflow: wrap>` for one number that really should wrap around. See
> Chapter 19.

## Memory

Every program needs memory to hold its values, and something has to give
that memory back when values are no longer used. In C, that's you. In
Rust, it's the compiler, using ownership rules. In Python, Java and Go, it's
a *garbage collector*.

Rove uses a garbage collector. While your program runs, it keeps track of
which lists, text, records and functions can still be reached, and hands
back the memory of everything else. You never free anything yourself, and
you can't use a value after it's been freed: those bugs, common in C,
can't happen in Rove.

Two Rove rules also help memory stay predictable:

- Values are copied only when `let` and `var` need it (Chapter 6), so big
  lists are passed around without copying.
- Rove checks list positions, dictionary keys and number sizes, so a bug
  stops cleanly instead of writing over memory it shouldn't.

> **Coming later:** the design gives each value a choice through a
> `memory` setting: `auto` (today's garbage collector), `owned` (freed the
> instant its single owner is done with it, like Rust), and `manual` (you
> free it, like C, allowed only inside functions marked for it). See
> Chapter 19.

## Summary

Rove reads and checks your program, works out every call's settings ahead
of time, translates it into C and compiles it. `rove run` favors fast
starts; `rove build` makes optimized program files, with `--static` for
single-file programs and `--target` for other computers. `rove time`
shows which named section is slow, and `spawn` and `await` wait for
several things at once. Whole numbers are 64-bit and never
silently overflow, and memory is managed by a garbage collector.

The next chapter goes all the way down: calling C code from Rove.
