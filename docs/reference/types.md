# Types

## Making a type

> `type` *Name* `:`
> &nbsp;&nbsp;&nbsp;&nbsp;*field* [`:` *kind* [`or nothing`]] [`=` *default*]
> &nbsp;&nbsp;&nbsp;&nbsp;*operator* `=` *function*
> &nbsp;&nbsp;&nbsp;&nbsp;...

Types are made at the top level of a file. The name starts with a capital
letter, and can't be `ok` or another built-in name. Each field has a name,
an optional kind, and an optional default.

| Kind | Holds |
| --- | --- |
| `number`, `text`, `bool`, `list`, `dict`, `function` | values of that kind |
| a type's name | records of that type (or `nothing`, when that's the default) |
| `geo.Point` | records of a library's type |
| *kind* `or nothing` | the same, or `nothing`; a default of `nothing` means this too |
| `new \| paid \| sent` | one of these words, as text: see [Lists of words](functions.md#lists-of-words) |
| `list of text`, `list of Player` | a list of these: see [What a list holds](#what-a-list-holds) |
| a `dict`'s name | dictionaries with its keys: see [What a dictionary holds](#what-a-dictionary-holds) |
| `any`, or no kind | any value |

## Records

*Name*`(`...`)` makes a record. Fields are given in order, or by name in
any order. A field without a default must be given. Defaults are made
fresh for each record, so two records never share a default list.

Checked before running: missing fields, unknown field names (with "did you
mean"), and values of the wrong kind where Rove can tell. Fields are read
and set with a dot.

```rove
type Player:
    name: text
    score: number = 0
    badges: list = []

var a = Player("Ava")
var b = Player(score: 5, name: "Ben")
a.badges.add("star")
a.score += 2
print(a)
print(b.badges, kind(b), a == Player("Ava", 2, ["star"]))
```

```output
Player(name: "Ava", score: 2, badges: ["star"])
[] Player true
```

A record held by `let` can't change; records are shared and copied by the
same rules as lists (see [Values](values.md#let-var-and-sharing)).

A field can hold its own type, with `nothing` as the default, to make
chains and trees. A field of kind `function` can be called directly:
`button.on_click(3)`.

Types have no methods. Write functions that take the record as their first
value, which also makes them work in pipelines.

## Operators

A line like `+ = plus` in a type says that `a + b` calls `plus(a, b)` when
either side is a record of the type. The operators are `+`, `-`, `*`, `/`
and `%` (and `+=`, `-=`, `*=` and `/=`, which use them). The function must
be at the top level of the same file and take two values.

The left side's type is asked first, then the right's. `-a` calls the `-`
function with `0` and `a`. An operator the type doesn't list stops the
program, as it does for any record. `==` always compares the fields.

```rove
type Pence:
    amount: number
    + = add
    * = many

fn add(a, b) = Pence(a.amount + b.amount)
fn many(p, n) = Pence(p.amount * n)

print(Pence(250) + Pence(120) * 2)
```

```output
Pence(amount: 490)
```

## Matching records

See the record patterns in [`match`](statements.md#match).

## What a dictionary holds

> `dict` *Name* `:`
> &nbsp;&nbsp;&nbsp;&nbsp;*key* [`:` *kind* [`or nothing`]]
> &nbsp;&nbsp;&nbsp;&nbsp;...

Rows of a database, JSON and forms come as dictionaries. A `dict` writes
down which keys such a dictionary has, once, for every function that uses
it. It goes at the top level of a file, and its name starts with a capital
letter.

```rove
dict Message:
    id: number
    role: user | assistant
    problem: text or nothing

fn shown(m: Message) = "{m.id} {m.role}{if m.problem: " ({m.problem})" else: ""}"

let first = {"id": 1, "role": "user", "problem": nothing, "seconds": 3}
print(shown(first))
print(first.get("seconds", 0))
```

```output
1 user
3
```

It's still a plain dictionary, written out as one; `Message(...)` doesn't
make anything. Every key on the list has to be there. `or nothing` means
that the key is there and may hold `nothing`. There can be more keys than
the list has. They are read with `.get`, since a name that isn't on the list
can't come after a dot:

```rove error
dict Message:
    id: number
    role: user | assistant

fn shown(m: Message) = "{m.id} {m.roel}"

print(shown({"id": 1, "role": "user"}))
```

```output
Error: a Message doesn't have a key called "roel".
  --> main.rv, line 5
   |
 5 | fn shown(m: Message) = "{m.id} {m.roel}"
   |                                   ^^^^ did you mean "role"?
```

Rove also knows what a `Message` holds in `for m in chat.messages`, in
`map(messages, fn(m) = m.id)`, and after `let m = messages[0]`. A key can be a
special word, like `type`, and one that isn't a plain name goes in quotes:
`"content-type": text`. A library's `dict` is written with its name in front:
`chats.Message`.

Data from outside is checked where a function, a field or a name says what
it should be. A dictionary or a list inside it is looked at when it's used
in such a place itself.

```rove
use json

dict Order:
    number: number
    total: number

let order = json.parse("\{\"number\": 7\}")
print(attempt(fn() = pay(order)))

fn pay(order: Order) = order.total
```

```output
err("pay needs an Order for order, but it was given {\"number\": 7}, which has no \"total\".")
```

### Checking what comes from outside

*Name*`.from(`*value*`)` looks at everything at once, also at what's in lists
and in dictionaries inside it. It gives `ok(`*dictionary*`)` or an `err` that
says what's wrong and where:

```rove
use json

dict Order:
    table: number
    dishes: list of Dish
    note: text or nothing

dict Dish:
    name: text
    size: small | large

let good = "\{\"table\": 4, \"free\": true, \"dishes\": []\}"
print(Order.from(json.parse(good)))
let bad = "\{\"table\": 4, \"dishes\": [\{\"name\": \"soup\"\}]\}"
print(Order.from(json.parse(bad)))
```

```output
ok({"table": 4, "dishes": [], "note": nothing})
err("dishes[0].size is missing")
```

What it gives is a new dictionary with only the keys that the `dict` lists.
What else was sent, like `free` here, goes no further. A key that is `or
nothing` may be missing, and holds `nothing` then. Nothing is turned into
another kind: `"4"` is text, not a number.

A `type` has it too, and gives a value of that type. What wasn't sent gets its
default, and *Name*`.list_from(`*value*`)` checks a whole list:

```rove
type Booking:
    name: text
    seats: number = 1
    price: number = seats * 12

let sent = [{"name": "Ana"}, {"name": "Bo", "seats": 3}]
print(Booking.list_from(sent))
print(Booking.list_from([{"name": "Ana"}, {"seats": 2}]))
```

```output
ok([Booking(name: "Ana", seats: 1, price: 12), Booking(name: "Bo", seats: 3, price: 36)])
err("[1].name is missing")
```

It can fail, so a program says what happens then, with `match` or `?`. In a
route of the harbor package, `let sent =
Order.from(harbor.json_body(request)?)?` answers "dishes[0].size is missing"
by itself.

`rove check` also compares a `dict` with the rows of a query, when it can see
the SQL and the project's tables: a row without one of the keys gets a note.

Use `type` for values the program makes itself, and `dict` for data that
comes as dictionaries.

## What a list holds

`list of` *kind* says what's in a list: `list of text`, `list of Player` or
`list of chats.Message`. What's written out in a list is checked before
running, and Rove knows what each item is. While the program runs, only that
it is a list is checked, so that a long list costs no more than a short one.
For lists in a list, leave the rest out: `list of list`.
