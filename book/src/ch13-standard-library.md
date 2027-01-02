# A Tour of the Standard Library

This chapter is a guided tour of the libraries that come with Rove. It
doesn't list every function (`rove settings NAME` and Appendix C do that);
it shows what each library is for, with a working example of the things
you'll use most.

| Library | For |
| --- | --- |
| `math` | square roots, rounding down and up, angles, `pi` |
| `files` | reading, writing and organizing files and folders |
| `time` | measuring time and waiting |
| `random` | random numbers, picks and shuffles |
| `json` | reading and writing JSON |
| `system` | arguments, environment variables, running programs |
| `process` | running programs and checking what they did, in detail |
| `cli` | colors, tables, boxes and progress bars in the terminal |
| `compare` | comparing expected and actual text, and explaining the difference |
| `http` | talking to web servers, and the building blocks of one |
| `net` | network connections (TCP) |

## `math`

```rove
use math

print("{math.sqrt(2) <digits: 4>}", math.abs(-3), math.floor(2.7), math.ceil(2.1))
print(math.hypot(3, 4), math.clamp(150, 0, 100))
print(math.degrees(math.atan2(1, 1)), math.sin(math.radians(90)))
print(math.pi, math.tau, math.e)
```

```output
1.4142 3 2 3
5 100
45 1
3.1415926536 6.2831853072 2.7182818285
```

Angles are in radians, as in most languages; `math.radians` and
`math.degrees` convert. `round`, `min`, `max`, `sum` and `average` are
built in, so they don't need `use math`.

## `files`

```rove
use files

let folder = files.temp_folder()
let path = "{folder}/notes.txt"

files.write(path, "one\ntwo\n")
files.append(path, "three\n")
print(files.read(path))
print(files.lines(path))
print(files.size(path), files.exists(path))

files.make_folder("{folder}/old/2025")
files.copy(path, "{folder}/old/notes.txt")
print(files.list(folder), files.is_folder("{folder}/old"))

files.delete_folder(folder)
print(files.exists(folder))
```

```output
one
two
three

["one", "two", "three"]
14 true
["notes.txt", "old"] true
false
```

- `files.read` gives all the text; `files.lines` gives it as a list of
  lines, which is usually what you want for loops.
- `for line in files.lines(path)` reads a big file a piece at a time, so
  even a file larger than your computer's memory is fine.
- `files.write` makes or replaces a file; `files.append` adds to the end.
- `files.make_folder` makes any missing folders above too.
- `files.temp_folder()` makes a fresh, empty folder for temporary work.
- A file that can't be read stops the program with a clear message. Use
  `files.exists` first, or `attempt`, when it might be missing.

There's also `files.move`, `files.delete`, `files.modified` (when a file
last changed) and `files.wait_for_change`, which waits until something in
a folder changes: the core of a "rebuild when I save" tool.

## `time`

```rove
use time

let start = time.now()
time.sleep(0.1)
let took = time.now() - start
print(took >= 0.1)
print(time.seconds() > 1700000000)
```

```output
true
true
```

`time.now()` is seconds since the program started, as a decimal, which is
what you want for measuring. `time.seconds()` is the usual clock: seconds
since 1 January 1970. `time.sleep` waits, and takes decimals.

In a web page (Chapter 18) `time.now()`, `time.seconds()` and `time.date`
work the same, so an app reads the clock without calling JavaScript. Only
`time.sleep` is different there: a page that stopped to wait would
freeze, so it stops the program with a message. Use `page.after` or
`page.every` to do something later.

`time.date(seconds)` turns a moment into a calendar date and clock time.
The `zone` setting says where: `"local"` (the computer's own, the
default), `"UTC"`, or a name from the time zone database:

```rove
use time

let landing = -14182940    # 20 July 1969, 20:17 UTC
let there = time.date(landing) <zone: "UTC">
print("{there["weekday"]} {there["day"]} {there["month_name"]} {there["year"]}")
let tokyo = time.date(landing) <zone: "Asia/Tokyo">
print("In Tokyo it was {tokyo["weekday"]}, {tokyo["hour"]}:{tokyo["minute"]}")
print(tokyo["offset_minutes"])
```

```output
Sunday 20 July 1969
In Tokyo it was Monday, 5:17
540
```

In a web browser, `time.date` asks the browser, so `"local"` is the
visitor's time zone. Everything else is the same as on a computer.

The dictionary also has `"month"`, `"second"`, `"day_of_year"` and
`"zone"`, the zone named by its distance from UTC, like `"UTC+05:30"`
for India, `"UTC-04:00"` for New York in summer, or just `"UTC"`. It is
spelled the same on every computer and in every browser. A zone name that doesn't
exist is a stop, not a quiet switch to UTC.

## `random`

```rove
use random

random.seed(7)
print(random.whole(1, 6))
print(random.pick(["rock", "paper", "scissors"]))
print(random.number(0, 1) < 1)

var deck = [1, 2, 3, 4, 5]
random.shuffle(deck)
print(deck.length)
print(random.token(8).length)
```

```output
4
rock
true
5
16
```

`random.seed(n)` makes the "random" numbers the same on every run, which is
what you want in tests. Leave it out and every run is different.
`random.token(bytes)` makes random text from the operating system's secure
source, for secrets like session ids; don't use the others for secrets.

## `json`

JSON is the most common way programs exchange data. `json.parse` reads
JSON text into Rove values: objects become dictionaries, arrays become
lists, and `null` becomes `nothing`. `json.text` and `json.pretty` go the
other way, and work on records too:

```rove
use json

let data = json.parse("\{\"name\": \"Ava\", \"scores\": [90, 85], \"admin\": false\}")
print(data["name"], data["scores"], data["admin"])

type Player:
    name: text
    age: number

print(json.text({"a": 1, "b": [true, nothing]}))
print(json.text(Player("Mia", 12)))
print(json.pretty({"name": "Leo", "tags": ["new"]}))
```

```output
Ava [90, 85] false
{"a":1,"b":[true,null]}
{"name":"Mia","age":12}
{
  "name": "Leo",
  "tags": [
    "new"
  ]
}
```

Notice the `\{` and `\}` in the first line: inside Rove text, curly braces
make slots, so real braces need a backslash. JSON usually comes from a
file or a web server, where that isn't an issue.

Bad JSON stops with a message that says exactly where the problem is, like
`expected a key in quotes, but found "}" at line 1, column 8`. Wrap
`json.parse` in `attempt` when the JSON comes from outside your program.

## `system`

```rove args="report.csv --verbose"
use system

print(system.args())
print(system.env("SURELY_NOT_SET"))

let result = system.run(["echo", "hi"], {})
print(result["output"].trim(), result["code"])

let sum = system.run("echo $((6 * 7))", {})
print(sum["output"].trim())
```

```output
["report.csv", "--verbose"]
nothing
hi 0
42
```

- `system.args()` gives the words typed after the program's name:
  `rove run main.rv report.csv --verbose`.
- `system.env(name)` reads an environment variable, or gives `nothing`.
- `system.run(command, options)` runs another program and waits. A list
  runs a program directly; text runs through the shell. The options
  dictionary can hold `"input"`, `"seconds"` (a time limit), `"folder"`
  and more.
- `system.exit(code)` ends the program now.
- `system.is_testing()` is `true` while `rove test` runs the program for its
  tests.
- `system.is_terminal()` is `true` when output goes to a screen, not a
  file or pipe.

### Tools for the command line

A command-line tool or a shell needs a few more things. They're all in
`system`:

```rove
use files
use system

let start = system.folder()
let scratch = files.temp_folder()
system.change_folder(scratch)          # like cd
files.write("names.txt", "kim\nada\nkim\nlee\n")

system.set_env("GREETING", "hi")       # for this program and what it runs
print(system.run("echo $GREETING", {})["output"].trim())

# sort names.txt | uniq -c, with the output kept as text
let counted = system.pipeline([["sort"], ["uniq", "-c"]], {"from": "names.txt", "capture": true})
for line in counted["output"].lines():
    print(line.trim())

# a program in the background
let job = system.start(["sleep", "0.1"], {})
print(system.wait(job, 0)["code"])

system.change_folder(start)
files.delete_folder(scratch)
```

```output
hi
1 ada
2 kim
1 lee
0
```

- `system.folder()` is the folder the program is in;
  `system.change_folder(path)` goes into another, like `cd`.
- `system.set_env(name, value)` sets an environment variable; `nothing`
  as the value takes it away.
- `system.pipeline(commands, options)` runs programs joined by pipes,
  like `a | b | c` in a shell: each one's output flows into the next as
  it's printed. The options are `"from"` (a file for the first one's
  input), `"to"` (a file for the last one's output), `"append"`,
  `"errors_to"` (a file, or `"output"`), `"capture"` (give the output back
  as text instead of printing it), `"folder"` and `"env"`. It gives back
  the last program's `"code"`, every program's `"codes"`, and `"output"`.
- `system.start(command, options)` starts a program in the background
  and gives back a job number. `system.wait(job, seconds)` waits for it
  (`0` waits as long as it takes; `nothing` comes back if the seconds pass
  first), and `system.end(job)` ends it.
- `input()` gives `""` both for an empty line and once the input has run
  out. `system.input_ended()` tells them apart: it's `true` after Ctrl-D,
  or at the end of a file piped in.
- While a program started with `system.pipeline`, or with `system.run`
  and `"passthrough"`, is using the terminal, Ctrl-C stops that program
  and not yours. `system.ignore_interrupts(true)` makes Ctrl-C leave your
  program running at other times too, and Ctrl-Z leave it going, as a
  shell's prompt does.

#### Stopping and going on

Ctrl-Z stops the programs a `system.pipeline` is running, and gives the
terminal back to your program. The result's `"stopped"` is then a job
number, and the programs wait until you let them go on:

- `system.resume(job, true)` gives them the terminal again and waits
  for them, like a shell's `fg`. It gives back what `system.pipeline`
  would, so they can be stopped again.
- `system.resume(job, false)` lets them run in the background, like
  `bg`.
- `system.jobs()` lists the jobs that are running or stopped, and the
  ones that ended since the last look, each with its `"job"` number,
  `"command"`, `"state"` (`"running"`, `"stopped"` or `"done"`),
  `"code"` and `"signal"`. A job that ended is listed once, which is
  what a shell needs to say "Done".

`system.start` takes a list of commands too, joined by pipes, like a
shell's `a | b &`. Under Node (`--js`) programs are never stopped, so
`system.resume(job, true)` there is the same as `system.wait(job, 0)`.

#### Reading keys

`input()` waits for a whole line. A line editor or a menu wants each key
as it's pressed: `system.read_key()` waits for one and gives back its
name.

```rove
use system

print("Press keys; q stops.")
var key = system.read_key()
while key != nothing and key != "q":
    print("you pressed {key}")
    key = system.read_key()
```

A key that types a character gives back that character, like `"a"` or
`"é"`. Other keys have names: `"enter"`, `"tab"`, `"backspace"`,
`"escape"`, `"up"`, `"down"`, `"left"`, `"right"`, `"home"`, `"end"`,
`"delete"`, `"insert"`, `"page_up"`, `"page_down"`, `"f1"` to `"f12"`,
`"shift-tab"`, `"ctrl-a"` to `"ctrl-z"`, and `"alt-"` with a key, like
`"alt-x"`. Keys held with Ctrl, Alt or Shift add that in front:
`"ctrl-right"`. At the end of the input it gives back `nothing`.

While your program reads keys, what's typed doesn't show on the screen,
and Ctrl-C comes as the key `"ctrl-c"` instead of ending the program,
so print what should show yourself. `input()`, running another program
and the end of your program put the terminal back the way it was.

## `process`

`process` is a friendlier layer over `system.run`, written in Rove. It
gives back a record with fields instead of a dictionary, and adds helpers:

```rove
use process

let r = process.run(["sh", "-c", "echo hi; exit 3"])
print(r.output.trim(), r.code, r.ok)
print(process.summary(r))

let slow = process.run(["sleep", "5"], "", 0.2)
print(slow.timed_out)
print(process.summary(slow))

print(process.output(["echo", "just the output"]).trim())
print(process.succeeds(["true"]))
```

```output
hi 3 false
it ended with exit code 3.
true
it was stopped after 0.2 seconds while it was waiting for something other than input.
just the output
true
```

`process.run(command, input, seconds, options)` types `input` into the
program, stops it after `seconds`, and reports its output, errors, exit
code, time, peak memory and more. `process.run_all` runs several programs
at once. These are the pieces you'd use to build a test runner or a
homework checker.

## `cli`

`cli` makes terminal output look good: colors, tables, boxes, rules and
progress bars. Colors only appear when the output is a terminal (and
respect the `NO_COLOR` convention), so the same program prints plain text
into files and pipes. That's what you see below:

```rove
use cli

cli.table([["Name", "Score"], ["Ava", 91], ["Leo", 70]])
cli.box("All done!")
print(cli.progress(3, 4, 20))
cli.success("saved")
cli.failure("lost")
cli.show("[bold]Hi[/] there, [red]this is red[/] in a terminal")
```

```output
┌──────┬───────┐
│ Name │ Score │
├──────┼───────┤
│ Ava  │    91 │
│ Leo  │    70 │
└──────┴───────┘
╭───────────╮
│ All done! │
╰───────────╯
━━━━━━━━━━━━━━━─────  75%
✓ saved
✗ lost
Hi there, this is red in a terminal
```

- `cli.paint("Done", "bold green")` gives styled text. Styles combine
  words like `bold`, `dim`, `italic`, `underline`, color names, `#ff8800`
  hex colors and `on navy` backgrounds.
- `cli.show` prints *markup*: `[style]` starts a style and `[/]` ends it.
- `cli.table` lines numbers up on the right automatically.
- `cli.rule("Title")` draws a line across the terminal.
- `cli.status` and `cli.spinner` make live, updating status lines.

## `compare`

`compare` compares expected text with actual text and, unusually, explains
differences that are hard to see, like a missing new line at the end or a
stray space:

```rove
use compare

compare.check("greeting", "Hello\n", "Hello\n")
compare.check("goodbye", "Hello, Mia!\nBye\n", "Hello, Mia!\nBye!\n")
print(compare.explain("a\n", "a"))
print(compare.explain("a b", "a b "))
```

```output
✓ greeting
✗ goodbye
      Hello, Mia!
    - Bye
    + Bye!
    the first difference is on line 2, at column 4.
["the output is missing the new line at the end."]
["line 1 of the output has spaces at the end that weren't expected."]
```

`compare.differences` gives the line-by-line differences as data, and
`compare.visible` shows invisible characters like tabs and `\r`.

## `http`

`http` speaks the language of the web. As a client, it fetches from other
servers:

```rove check
use http

match http.get_json("https://api.example.com/weather?city=Pune"):
    ok(weather) => print(weather["temperature"])
    err(why) => print("no weather today: {why}")
```

`http.get_json` and `http.post_json` send and receive JSON, giving back a
result. `http.request(method, url, body, headers)` is the general version,
with a `<seconds: 10>` setting for how long to wait. Addresses starting
with `https://` go through the `curl` program, which handles the
encryption.

It also has the small tools every web program needs:

```rove
use http

print(http.encode("a b&c"), http.decode("a%20b"))
print(http.parse_query("q=rove&page=2"))
print(http.make_query({"q": "a b"}))
print(http.status_text(404))
```

```output
a%20b%26c a b
{"q": "rove", "page": "2"}
q=a%20b
Not Found
```

On the server side, `http.read_request` and `http.write_response` read and
write HTTP over a `net` connection. You rarely use those directly: the
`harbor` package (Chapter 17) builds a whole web framework on them.

## `net`

`net` is the lowest level: plain network connections (TCP). A server
listens on a port, and clients connect to it. This program is both,
talking to itself:

```rove
use net

let server = net.listen("localhost", 0)      # 0 picks any free port
let port = net.port(server)

let client = net.connect("localhost", port, 5)
let conn = net.accept(server, 5)

net.send(client, "hello server")
print("server got: {net.receive(conn, 5)}")
net.send(conn, "hello client")
print("client got: {net.receive(client, 5)}")

net.close(client)
print("after hang up: [{net.receive(conn, 5)}]")
net.close(conn)
net.close(server)
```

```output
server got: hello server
client got: hello client
after hang up: []
```

The number after each call is a time limit in seconds. `net.receive` gives
`""` once the other side hangs up, and `nothing` if the time runs out.
`net.ready` waits on many connections at once, which is how a server can
juggle many visitors.

For a web page that stays connected, like a chat, `net.websocket` turns a
browser's request into a WebSocket, and `net.send_message` and
`net.receive_message` then send and take whole messages; `net.close`
on one says goodbye properly before hanging up. Chapter 17's harbor does
this for you with socket routes.

## Summary

The standard library covers everyday programming: `math`, `files`, `time`,
`random` and `json` for data; `system` and `process` for running
programs; `cli` and `compare` for good terminal output; and `http` and
`net` for networks. In the next chapter, you'll use several of them
together to build a complete tool.
