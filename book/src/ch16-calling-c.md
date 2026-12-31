# Calling C

A huge amount of useful code is written in C: operating systems, databases
(SQLite), graphics, compression, hardware drivers, maths libraries. A new
language is far more useful if it can use all of that, and Rove can. Since
Rove itself compiles to C, calling C is natural: there's no slow bridge in
between, and C functions run at full speed.

This is how Rove's own packages reach the outside world. The `cellar`
database package, for example, is a Rove file that calls SQLite's C
functions.

## A first C call

Two lines are needed: `use c` names a C header file (and any library to
link), and a `c fn` line describes the function:

```rove
use c "math.h" <link: m>
c fn cbrt(x: double) -> double

print(cbrt(27))
```

```output
3
```

- `use c "math.h"` includes C's `math.h` header in the program Rove writes.
- `<link: m>` is a setting that links the C library `m` (the maths library,
  `-lm` to a C compiler).
- `c fn cbrt(x: double) -> double` says that C's `cbrt` takes a `double` and
  gives back a `double`.

After that, you call `cbrt` like any Rove function. One difference: a C
function can only be *called*, not passed around as a value. To hand it to
`map`, wrap it in a Rove function first:

```rove
use c "math.h" <link: m>
c fn cbrt(x: double) -> double

fn cube_root(x) = cbrt(x)
print(map([8, 64, 1000], cube_root))
```

```output
[2, 4, 10]
```

## Describing C functions

Each parameter and the result have a C type. These are the types Rove
understands:

| C type in a `c fn` line | Holds | Rove value |
| --- | --- | --- |
| `int`, `uint` | 32-bit whole numbers | number |
| `long`, `int64` | 64-bit whole numbers | number |
| `uint8` | 0 to 255 | number |
| `double`, `float` | decimals | number |
| `bool` | true or false | `true`/`false` |
| `text` | a C string (`const char *`) | text, or `nothing` for NULL |
| `pointer` | any C pointer | a pointer value, or `nothing` for NULL |

A function with no `->` gives back nothing. Rove checks every value on the
way into C. A number that doesn't fit the C type stops the program with a
clear message, instead of being silently cut down the way C would:

```rove stops
c fn abs(n: int) -> int

print(abs(-7))
print(abs(5000000000))
```

```output
7
Stopped: n in abs is a C int, which holds -2147483648 to 2147483647, but got 5000000000.
  --> main.rv, line 4
   |
 4 | print(abs(5000000000))
   |           ^^^^^^^^^^
```

Notice there was no `use c` line here. For a function in the standard C
library, Rove can declare it from the `c fn` line alone.

### When names clash

If a C function has the same name as something in Rove, like `round`, give
it another name with `as`:

```rove
use c "math.h" <link: m>
c fn round(x: double) -> double as c_round
c fn getenv(name: text) -> text

print(c_round(2.5), round(2.5))
print(getenv("SURELY_NOT_SET"))
```

```output
3 3
nothing
```

`getenv` returns NULL when a variable isn't set, which arrives in Rove as
`nothing`.

## Your own C code

`use c` looks for a header next to your Rove file first, so you can write a
little C of your own. Here's a header, `shapes.h`, with small `static`
functions:

```rove file=shapes.h
/* shapes.h: a small C helper that lives next to the Rove program. */
static double circle_area(double r) { return 3.141592653589793 * r * r; }
static int clamp_int(int x, int lo, int hi) { return x < lo ? lo : x > hi ? hi : x; }
static const char *shape_name(int sides) {
    switch (sides) {
    case 3: return "triangle";
    case 4: return "square";
    case 5: return "pentagon";
    default: return 0; /* comes back to Rove as nothing */
    }
}
```

And the Rove program that uses it:

```rove
use c "shapes.h"

c fn circle_area(r: double) -> double
c fn clamp_int(x: int, lo: int, hi: int) -> int
c fn shape_name(sides: int) -> text

fn describe(sides):
    let name = shape_name(sides)
    if name == nothing:
        return "a shape with {sides} sides"
    return "a {name}"

print("{circle_area(2) <digits: 2>}")
print(clamp_int(150, 0, 100))
for sides in [3, 4, 7]:
    print(describe(sides))
```

```output
12.57
100
a triangle
a square
a shape with 7 sides
```

## Pointers: holding on to C things

Many C libraries hand you a pointer to something they made, like an open
database or a window, and expect you to give it back to their other
functions. In Rove, a `pointer` is a value you can store and pass back to
C, but can't look inside. Here's a small C "tally" that a Rove program
keeps hold of:

```rove file=tally.h
#include <stdlib.h>
typedef struct { long total; int count; } Tally;
static Tally *tally_new(void) { return calloc(1, sizeof(Tally)); }
static void tally_add(Tally *t, long n) { t->total += n; t->count += 1; }
static long tally_total(Tally *t) { return t->total; }
static int tally_count(Tally *t) { return t->count; }
static void tally_free(Tally *t) { free(t); }
```

```rove
use c "tally.h"

c fn tally_new() -> pointer
c fn tally_add(t: pointer, n: long)
c fn tally_total(t: pointer) -> long
c fn tally_count(t: pointer) -> int
c fn tally_free(t: pointer)

let t = tally_new()
for n in [5, 10, 20]:
    tally_add(t, n)
print("{tally_count(t)} numbers, total {tally_total(t)}")
print(kind(t))
tally_free(t)
```

```output
3 numbers, total 35
pointer
```

Rove's garbage collector doesn't know what a C pointer points to, so memory
that C gave you must be given back to C (here, with `tally_free`).

### Letting Rove do the freeing

Forgetting to free something, or freeing it twice, are the oldest mistakes
in C. So tell Rove which function does it, with a `<free: ...>` tag, and
Rove calls it for you, once nothing in the program holds the pointer:

```rove
use c "tally.h"

c fn tally_new() -> pointer <free: tally_free>
c fn tally_add(t: pointer, n: long)
c fn tally_total(t: pointer) -> long
c fn tally_free(t: pointer)

var biggest = 0
for day in 1...1000:
    let t = tally_new()
    tally_add(t, day)
    biggest = tally_total(t)
print(biggest)

let last = tally_new()
tally_free(last)
print(attempt(fn() = tally_total(last)))
```

```output
1000
err("t in tally_total needs a C pointer, but this one was already freed.")
```

A thousand tallies are made and none of them leak. You can still free one
early yourself. Rove then won't free it again, and stops with a message if
the program uses it after that, instead of reading memory that's gone.

The function must be a `c fn` in the same file that takes one pointer. Rove
picks the moment, so use this for memory, not for something that has to
happen at a certain time, like closing a file others are waiting for.

If C keeps a lot of memory behind a small pointer, like a picture or a big
array, let it tell Rove: call `rove_memory(bytes)` in your C code when it
takes the memory, and `rove_memory(-bytes)` when it gives it back. Rove then
collects sooner. Call it only from the functions Rove calls, not from other
threads.

## Wrap C in Rove

The usual shape of C code in Rove is a small Rove file that wraps the C
functions in Rove ones, so the rest of the program never sees C. The
wrapper turns C's conventions (NULL pointers, error codes, numbers for
true and false) into Rove's (`nothing`, results, `true`/`false`):

```rove file=counter.rv
# counter.rv: a friendly Rove face on the C tally.
use c "tally.h"

c fn tally_new() -> pointer
c fn tally_add(t: pointer, n: long)
c fn tally_total(t: pointer) -> long
c fn tally_count(t: pointer) -> int

fn new() = tally_new()

fn add_all(t, numbers):
    for n in numbers:
        tally_add(t, n)

fn mean(t):
    if tally_count(t) == 0:
        return nothing
    return tally_total(t) / tally_count(t)
```

```rove
use counter

let t = counter.new()
print(counter.mean(t))
counter.add_all(t, [3, 4, 8])
print(counter.mean(t))
```

```output
nothing
5
```

This is exactly how `cellar` works: `cellar.rv` has about twenty `c fn`
lines for SQLite, and offers `cellar.query`, `cellar.insert` and friends,
which give back ordinary Rove dictionaries and results.

## C++ libraries

Much of the code for robots, games and hardware is written in **C++**, a
bigger language built on top of C. C can't call C++ by itself: C++ keeps
functions in *namespaces* (like folders for names), has *classes* with
*methods*, lets several functions share one name, and reports problems by
*throwing exceptions*. Usually that means writing a C "wrapper" by hand
first. In Rove, `use cpp` and `cpp fn` lines are enough. Here's a small
C++ library, `motor.hpp`:

```rove file=motor.hpp
#include <cmath>
#include <stdexcept>
#include <string>

namespace geo {
inline int twice(int x) { return 2 * x; }
inline double twice(double x) { return 2 * x; }
}

class Motor {
  public:
    explicit Motor(int pin) : pin_(pin) {}
    void spin(double speed) {
        if (std::fabs(speed) > 1.0) throw std::out_of_range("speed must be from -1 to 1");
        speed_ = speed;
    }
    double speed() const { return speed_; }
    std::string name() const { return "motor on pin " + std::to_string(pin_); }

  private:
    int pin_;
    double speed_ = 0;
};
```

And the Rove program that drives it:

```rove
use cpp "motor.hpp"

cpp fn geo::twice(x: int) -> int
cpp fn geo::twice(x: double) -> double as twice_decimal
cpp fn Motor.new(pin: int)
cpp fn Motor.spin(speed: double)
cpp fn Motor.speed() -> double
cpp fn Motor.name() -> text
cpp fn Motor.delete()

print(twice(21), twice_decimal(1.25))
let left = motor_new(4)
motor_spin(left, 0.5)
print(motor_name(left), "at", motor_speed(left))
print(attempt(fn() = motor_spin(left, 3)))
motor_delete(left)
```

```output
42 2.5
motor on pin 4 at 0.5
err("the C++ code in motor_spin failed: speed must be from -1 to 1")
```

- `geo::twice` is a function in the namespace `geo`. Rove calls it by its
  last name, `twice`. The second line names the other `twice` (the one for
  decimals) and gives it its own Rove name with `as`.
- `Motor.new` makes a `Motor` object and gives back a pointer to it,
  `Motor.delete` frees it, and every other `Motor.` line is a *method*:
  the object comes first when you call it. Their Rove names start with the
  class, so `motor_spin` can't clash with a `spin` from another class.
- A `std::string` comes back as Rove text.
- The exception C++ threw became a Rove stop at the call, which `attempt`
  turned into an `err`. Calling a method on `nothing` stops with a clear
  report too, instead of crashing.

Behind the scenes, Rove writes a small C++ function for each `cpp fn` line,
the wrapper you'd otherwise write yourself, and the `rove` command builds
it with the C++ compiler that comes with the C one. `rove c main.rv` shows
it, at the end. The rules for C still apply: free what you made, and keep
each line true to the C++ function.

## On a board

The same program can run on a microcontroller board, the small computer in
a robot: `rove build main.rv --board esp32` (or `pico`, and others) makes
an Arduino sketch, and builds and uploads it when Arduino's `arduino-cli`
is installed. On a board, `print` goes out of the USB cable, and
`use board` reaches the pins:

```rove
use board

let led = board.led()
board.output(led)
board.write(led, true)
print("light on:", board.read(led), "on a board:", board.on_board())
```

```output
light on: true on a board: false
```

On a computer, `board` pretends: it remembers what you wrote, so programs
(and their tests) run before they go onto the board. Most boards' parts,
like servos and sensors, come with Arduino libraries in C++, which
`cpp fn` lines reach directly. Rove's own guide, "Rove on boards and with
C++", lists the boards and what works on them.

## When C goes wrong

C doesn't check much, so a mistake in a `c fn` line, or in the C code
itself, can crash the program. Rove can't prevent that, but it does tell
you where to look:

```rove stops
c fn strlen(s: pointer) -> long

print("before")
print(strlen(nothing))
```

```output
before
Stopped: the program ended without a message: it crashed (segmentation fault).

  Fix: this program calls C (with c fn lines), so the crash is most likely in C: a value the
  C code didn't expect, a c fn line that doesn't match the C function, or memory used
  after it was freed. If not, it's a bug in Rove: please report it, with the program.
```

A few rules keep C calls safe:

- Make each `c fn` line match the C function exactly. If C says `long`,
  don't write `int`.
- Check for `nothing` whenever C might return NULL.
- Let Rove free what C gives you, with `<free: ...>`, or free it yourself,
  once, and never use it after.
- Keep C code in one small wrapper file, so there's one place to check.

> **Coming later:** the design includes reading a C or C++ header
> directly, so you don't write `c fn` lines at all, and calling Python
> libraries in the same way. Neither is built yet. See Chapter 19.

## Summary

`use c "header.h" <link: lib>` brings in C code, and each `c fn` line
describes one function with C types, so Rove can check values on the way
in and turn them into Rove values on the way out. NULL becomes `nothing`,
pointers are values you pass back to C, `<free: ...>` lets
Rove free them, and `as` renames a clashing function. Wrap C in a small Rove file so the rest of your program stays
pure Rove. `use cpp` and `cpp fn` do the same for C++: namespaces,
classes, methods, overloads, strings and exceptions included. `rove build
--board` runs the program on a microcontroller board, and `use board`
reaches its pins.
