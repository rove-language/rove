# Rove's built-ins and libraries

Every example here runs. `rove settings files` (or `system`, `http`, ...)
lists everything a library has.

## Contents

- [Lists](#lists)
- [Text](#text)
- [Dictionaries](#dictionaries)
- [Numbers and showing them](#numbers-and-showing-them)
- [Files](#files)
- [JSON](#json)
- [Arguments, input and exit codes](#arguments-input-and-exit-codes)
- [Running other programs](#running-other-programs)
- [HTTP](#http)
- [A small web server](#a-small-web-server)
- [Time and random](#time-and-random)
- [Terminal output](#terminal-output)
- [Several files](#several-files)

## Lists

```rove
var xs = [3, 1, 2]
xs.add(5)
xs += [4]
xs.remove(5)                       # the first item equal to 5
let last = xs.pop()
print(xs, last, xs.length, xs[0], xs[-1], xs.contains(9), xs.find(2))
print(xs.slice(0, 2), take(xs, 1), take(xs, 2) <from: end>)

let people = [{"name": "Mia", "age": 30}, {"name": "Leo", "age": 25}]
let oldest_first = sort(people) <by: fn(p) = p.age, order: high_first>
print(oldest_first[0].name)
print(filter(people, fn(p) = p.age < 30).length)
print(sum(map(people, fn(p) = p.age)), max([1, 7]), average([1, 2]))

# |> gives what's on its left to the call on its right, as its first value.
let names = people
    |> map(fn(p) = p.name)
    |> sort()
    |> join() <with: " and ">
print(names)

for i in 0...xs.length - 1:        # doesn't run at all for an empty list
    print("{i}: {xs[i]}")

let grid = map(1...2, fn(row) = map(1...3, fn(column) = row * column))
print(grid)
```

```output
[3, 1, 2] 4 3 3 2 false 2
[3, 1] [3] [1, 2]
Mia
1
55 7 1.5
Leo and Mia
0: 3
1: 1
2: 2
[[1, 2, 3], [2, 4, 6]]
```

There's no `insert`, `reverse`, `index` or `extend`. Put something first with
`xs = [new] + xs`. `sum`, `min`, `max`, `sort`, `filter`, `map`, `take` and
`join` are functions, never `xs.sort()`. `max([])` stops the program.

## Text

```rove
let line = "  Mia, 91 "
let parts = map(line.split(","), fn(p) = p.trim())
print(parts, "a b  c".words(), "one\ntwo".lines())
print("abc".upper(), "abc".slice(1), "abc"[0], "abc".find("c"), "abc".length)
print("a-b".replace("-", "+"), "ab".repeat(2), "x.csv".ends_with(".csv"))
print("b".code(), character(98))

# Patterns: .matches asks about ALL of the text, .find_all looks inside it.
print("2026-01-05".matches("[0-9]+-[0-9]+-[0-9]+"))
print("a1b22".find_all("[0-9]+"))

var spaced = ""
for letter in "abc":
    spaced += letter + "."
print(spaced)
```

```output
["Mia", "91"] ["a", "b", "c"] ["one", "two"]
ABC bc a 2 3
a+b abab true
98 b
true
["1", "22"]
a.b.c.
```

Text never changes: every action gives back new text. In patterns, there's no
`.*?` (use `[^x]*`), a real `)` is written `[)]`, and `.` stops at the end of a
line. `"".split(...)` needs
something to split at; go through letters with `for`.

## Dictionaries

```rove
var ages = {"Mia": 30}
ages["Leo"] = 25
ages["Mia"] += 1
print(ages, ages.length, ages.contains("Ana"), ages.get("Ana", 0))
for name in ages:                  # the keys, in the order they were added
    print("{name} is {ages[name]}")
ages.remove("Leo")
print(ages.keys(), ages.values(), ages.items())
print({"a": 1} + {"a": 2, "b": 3})

let row = {"id": 7, "title": "Tea"}
print(row.title, row["title"])     # the same thing

# There's no set: use a dictionary with true in it.
var seen = {}
for word in ["a", "b", "a"]:
    seen[word] = true
print(seen.keys())
```

```output
{"Mia": 31, "Leo": 25} 2 false 0
Mia is 31
Leo is 25
["Mia"] [31] [["Mia", 31]]
{"a": 2, "b": 3}
Tea Tea
["a", "b"]
```

`d["missing"]` and `d.remove("missing")` stop the program: ask `.contains`
first, or read with `.get(key, default)`.

## Numbers and showing them

```rove
use math

print(7 / 2, 6 / 2, math.floor(7 / 2), 7 % 3, math.pow(2, 10))
print(round(2.5), round(3.14159) <digits: 2>, math.abs(-3), math.sqrt(16))
print("{1234.5 <digits: 2, commas: yes>}")
print("[{"tea" <width: 6>}] [{42 <width: 6, align: right>}]")
```

```output
3.5 3 3 1 1024
3 3.14 3 4
1,234.50
[tea   ] [    42]
```

`width` puts spaces after the value, numbers too: say `align: right` for
columns of numbers. A whole number too big for 64 bits stops the program.

## Files

```rove
use files

let folder = files.temp_folder()
let path = "{folder}/notes.txt"
files.write(path, "one\n")         # makes it, or replaces it
files.append(path, "two\n")
print(files.read(path).length, files.lines(path))
print(files.exists(path), files.list(folder), files.size(path))

var longest = 0
for line in files.lines(path):     # a piece at a time, however big the file
    longest = max([longest, line.length])
print(longest)

fn read_if_there(path: text):
    if not files.exists(path):
        return err("there's no file called {path}")
    return attempt(fn() = files.read(path))

print(read_if_there("{folder}/none.txt") or else "")
files.delete_folder(folder)
```

```output
8 ["one", "two"]
true ["notes.txt"] 8
3

```

Also `files.make_folder`, `files.is_folder`, `files.copy(from, to)`,
`files.move(from, to)`, `files.delete(path)`, `files.modified(path)`, and
`files.list(folder) <deep: yes>` for the folders inside it too.

## JSON

```rove
use json

let order = {"id": 1, "tags": ["new"], "note": nothing}
let raw = json.text(order)
print(raw)
print(json.parse(raw) == order)
print(json.pretty({"a": 1}))
print(attempt(fn() = json.parse("oops")) or else "not JSON")
```

```output
{"id":1,"tags":["new"],"note":null}
true
{
  "a": 1
}
not JSON
```

`json.parse` stops on bad text, so use `attempt` for anything from outside,
then check its shape with a `dict` and `Name.from(value)`.

## Arguments, input and exit codes

```text
use system

let args = system.args()               # the words after the program's name
let home = system.env("HOME") or else "."
system.exit(1)                         # end now; 0 means it went well

# Every line of the input, until it runs out:
var line = input()
while not system.input_ended():
    print(line.upper())
    line = input()
```

`input()` gives `""` for an empty line and at the end of the input, so only
`system.input_ended()` tells them apart.

## Running other programs

```rove
use process

let listed = process.run(["sort"], "b\na\n", 5)      # command, input, seconds
print(listed.ok, listed.code, listed.output.lines())

let bad = process.run(["ls", "/no-such-folder"], "", 5)
print(bad.ok, bad.errors == "")
print(process.output(["echo", "hi"]).trim())         # stops if it fails
```

```output
true 0 ["a", "b"]
false false
hi
```

Give the command as a list. One text goes to the shell, where a name with a
space or a `;` in it can do harm. `process.run_all(jobs)` runs several at once.

## HTTP

```text
use http

match http.get("https://example.com/") <seconds: 10>:
    ok(page) => print(page.status, page.body.length)
    err(why) => print("couldn't: {why}")

let user = http.get_json("https://api.example.com/users/7")?
let made = http.post_json("https://api.example.com/notes", {"text": "hi"}, {"Authorization": "Bearer {key}"})?
```

All of them give `ok` or `err`. With `http.get`, `http.post` and
`http.request(method, url, body, headers)` a 404 is an `ok` too: look at
`page.status`. Make addresses safe with `http.encode(text)` or
`http.make_query({"q": words})`. `https://` needs curl on the computer.

## A small web server

This needs no package, only what comes with `rove`. Start it from another
file, with `hits.serve(8000)`:

```rove
use http
use json
use net

# What to answer: a plain function, so a test can call it.
fn answer(request: http.Request):
    if request.method == "GET" and request.path == "/hello":
        let name = request.query.get("name", "you")
        return http.Response(headers: {"Content-Type": "application/json"}, body: json.text({"hello": name}))
    return http.Response(status: 404, body: "Not found")

fn serve(port: number):
    let server = net.listen("localhost", port)
    print("serving at http://localhost:{port}")
    while true:
        let visitor = net.accept(server, 0)
        let asked = http.read_request(visitor)
        if asked != nothing:
            match asked:
                ok(request) => http.write_response(visitor, answer(request))
                err(why) => http.write_response(visitor, http.Response(status: 400, body: why))
        net.close(visitor)

test "says hello":
    expect answer(http.Request(path: "/hello", query: {"name": "Ada"})).body == "\{\"hello\":\"Ada\"\}"
    expect answer(http.Request(path: "/nope")).status == 404
```

It answers one visitor at a time and speaks plain HTTP: right for a small tool
or a local service. For a real site use the `harbor` package (see
[web.md](web.md)).

## Time and random

```rove
use random
use time

let started = time.now()           # seconds since the program started
let moment = time.date(0) <zone: "UTC">
print(moment.year, moment.month_name, moment.day, moment.weekday)
print(time.now() - started < 5)

random.seed(1)                     # the same numbers every run, for tests
print(random.whole(1, 6) <= 6, [1, 2].contains(random.pick([1, 2])))
```

```output
1970 January 1 Thursday
true
true true
```

`time.seconds()` is the clock (since 1970), `time.sleep(0.5)` waits,
`random.token(16)` is safe for secrets, `random.shuffle(xs)` mixes a list.

## Terminal output

```text
use cli

cli.table([["name", "score"], ["Mia", 91]])      # the first row is the heading
cli.success("saved")
cli.failure("no such file")
cli.show("[bold]Total:[/] [green]12[/]")
```

`cli` prints to the normal output; for errors use
`print("Error: {why}") <to: errors>`.

## Several files

`use words` finds `words.rv` next to the file, and everything at its top
level is then `words.count(...)`, `words.LIMIT`, `words.Entry(...)`. There is
no `export` or `import`. Two files can't `use` each other: move what they
share into a third. Don't give a file the name of a library (`files.rv`,
`json.rv`).
