# Types: Shaping Your Data

In the last chapter we stored players as lists like `["Kim", 12]`. That
works, but `p[1]` doesn't tell a reader that it's the score, and nothing
stops someone writing `["Kim", "twelve"]`. A **type** fixes both problems.
It gives a shape to your data: a name for the whole thing, and a name and a
kind for each part.

## Making a type

`type` describes the shape. Each line under it is a *field*, with a name
and, optionally, the kind of value it holds and a default:

```rove
type Player:
    name: text
    score: number = 0
    badges: list = []

var zed = Player(name: "Zed")
print(zed)
print(zed.name, zed.score)
```

```output
Player(name: "Zed", score: 0, badges: [])
Zed 0
```

A value made from a type is called a *record*. You make one by calling the
type's name like a function, and you read its fields with a dot.

Type names start with a capital letter (`Player`, `Point`, `BankAccount`),
which makes them easy to tell apart from functions and values. Types are
made at the top level of a file, not inside functions or blocks.

### Giving the fields

Fields can be given by name, in any order, or by position, in the order
they're listed:

```rove
type Player:
    name: text
    score: number = 0

let a = Player(name: "Ava", score: 40)
let b = Player(score: 12, name: "Ben")
let c = Player("Cy", 7)
let d = Player("Di")
print(a, b, c, d)
```

```output
Player(name: "Ava", score: 40) Player(name: "Ben", score: 12) Player(name: "Cy", score: 7) Player(name: "Di", score: 0)
```

A field without a default must always be given. Leaving one out is caught
before running:

```rove error
type Point:
    x: number
    y: number

let p = Point(x: 3)
```

```output
Error: making a Point needs y.
  --> main.rv, line 5
   |
 5 | let p = Point(x: 3)
   |         ^^^^^

  Fix: like this: Point(y: ...)
```

### Kinds of fields

A field's kind can be `number`, `text`, `bool`, `list`, `dict`, `function`
or the name of another type. Rove checks the values that go in:

```rove error
type Player:
    name: text
    score: number = 0

let p = Player(name: 5)
```

```output
Error: Player's name should be text, but this is a number.
  --> main.rv, line 5
   |
 5 | let p = Player(name: 5)
   |                ^^^^
```

When a field may have nothing in it yet, say `or nothing`, as in
`paid_on: text or nothing`. A default of `nothing` says the same:
`paid_on: text = nothing`.

The name of a type is a kind too, so a function can ask for a `Player`:
`fn show(player: Player):`. For a type from a library, write
`geo.Point`.

You can also leave the kind off (`name` on its own line) and the field
holds any value. That's handy while sketching, but writing the kind is
better documentation, and gives you these checks for free.

Misspelled field names are caught too, with a suggestion:

```rove error
type Player:
    name: text
    score: number = 0

let p = Player("Mia")
print(p.scroe)
```

```output
Error: Player doesn't have a field called "scroe".
  --> main.rv, line 6
   |
 6 | print(p.scroe)
   |         ^^^^^ did you mean "score"?
```

## Changing a record

A record made with `var` can have its fields changed. One made with `let`
can't, and that includes changes made inside a function it was passed to:

```rove
type Player:
    name: text
    score: number = 0
    badges: list = []

var zed = Player(name: "Zed")
zed.score += 25
zed.badges.add("first win")
print("{zed.name} has {zed.score} points and {zed.badges.length} badge")
```

```output
Zed has 25 points and 1 badge
```

```rove error
type Light:
    on: bool = false

let lamp = Light()
fn switch_on(l):
    l.on = true
print(lamp)
switch_on(lamp)
```

```output
Error: "lamp" was made with let, but switch_on changes it.
  --> main.rv, line 8
   |
 8 | switch_on(lamp)
   |           ^^^^

  Fix: make it with var instead of let:
           var lamp = ...
```

Records follow the same sharing and copying rules as lists (Chapter 6): two
`var`s share a record, a `let` takes a locked snapshot, and a `var` made
from a `let` gets its own copy.

Each record gets fresh defaults. Two `Player`s never accidentally share the
same `badges` list:

```rove
type Player:
    name: text
    badges: list = []

var a = Player("Ava")
var b = Player("Ben")
a.badges.add("star")
print(a.badges, b.badges)
```

```output
["star"] []
```

## Types inside types

A field can hold another record:

```rove
type Point:
    x: number
    y: number

type Trip:
    start: Point
    finish: Point = Point(0, 0)

let trip = Trip(start: Point(3, 4))
print(trip)
print("It starts {trip.start.x} along")
```

```output
Trip(start: Point(x: 3, y: 4), finish: Point(x: 0, y: 0))
It starts 3 along
```

A type can even hold a field of its own type, which is how you build
chains and trees. `nothing` marks the end:

```rove
type Node:
    value: number
    next: Node = nothing

fn total(n):
    if n == nothing:
        return 0
    return n.value + total(n.next)

print(total(Node(1, Node(2, Node(3)))))
```

```output
6
```

## Functions that work on a type

Rove keeps data and functions separate: a type describes data, and you
write ordinary functions that take a record as their first value. Putting
them next to each other keeps things organized:

```rove
type Account:
    owner: text
    balance: number = 0

fn deposit(account, amount):
    account.balance += amount

fn describe(account) = "{account.owner} has ${account.balance <digits: 2>}"

var mine = Account("Ava")
deposit(mine, 50)
deposit(mine, 12.5)
print(describe(mine))
```

```output
Ava has $62.50
```

Because these are ordinary functions, they work naturally with `map`,
`filter`, `sort` and pipelines:

```rove
type Player:
    name: text
    score: number = 0

var team = [Player("Kim", 12), Player("Lee", 30), Player("Max", 7)]
sort(team) <by: fn(p) = p.score, order: high_first>
print(map(team, fn(p) = p.name))
print(filter(team, fn(p) = p.score > 10).length)
```

```output
["Lee", "Kim", "Max"]
2
```

A field can also hold a function, and you can call it straight from the
record:

```rove
type Button:
    label: text
    on_click: function

let ok = Button("OK", fn(times) = "clicked {times} times")
print(ok.on_click(3))
```

```output
clicked 3 times
```

## Operators on your own types

`+`, `-`, `*`, `/` and `%` work on numbers, and a type can say what they do
to its records. Each line in the type names a function in the same file:

```rove
type Vector:
    x: number
    y: number
    + = plus
    * = times

fn plus(a, b) = Vector(a.x + b.x, a.y + b.y)
fn times(v, n) = Vector(v.x * n, v.y * n)

let step = Vector(3, 4)
print(step + step * 10)
```

```output
Vector(x: 33, y: 44)
```

`step * 10` now calls `times(step, 10)`, and `step + ...` calls `plus`. The
operator is looked up in the left side's type first, then in the right's, so
`10 * step` calls `times(10, step)`: check which side is which if you want
to allow both. With a `-` line, `-step` calls that function with 0 and
`step`. The usual order still holds: `*` before `+`.

Use this where the sign already means something, as it does for vectors,
money or grids of numbers. For anything else, a function with a name says
more than a `+` can.

## Comparing and inspecting records

Two records are equal when they're the same type and all their fields are
equal. `kind` gives a record's type name:

```rove
type Point:
    x: number
    y: number

print(Point(1, 2) == Point(1, 2), Point(1, 2) == Point(2, 1))
print(kind(Point(0, 0)))
```

```output
true false
Point
```

## Summary

A `type` gives data a shape: named fields, with kinds and defaults. Records
are made by calling the type's name, read with dots, changed only when made
with `var`, and checked before running for missing fields, wrong kinds and
misspelled names. A type can say what `+` and the other signs do to its
records. Functions that work on a type are ordinary functions that
take a record.

Types become even more useful with `match`, which can look inside a record
and pick it apart. That's the next chapter.
