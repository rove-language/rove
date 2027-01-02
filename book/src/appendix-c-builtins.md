# Appendix C: Built-ins and Their Settings

This appendix collects the built-in functions, their settings, the methods
on text, lists and dictionaries, and what's in each library. The same
information is always available from `rove settings` and
`rove settings NAME`, which is where the listings in this appendix come
from.

## Built-in functions

| Function | What it does | Settings |
| --- | --- | --- |
| `print(values...)` | show values on the screen, separated by spaces | `end`, `to` |
| `input(prompt)` | ask the person running the program to type something; gives text (`""` when input has run out) | |
| `sort(list)` | put a list in order: changes a `var` list and gives it back; gives a sorted copy of a `let` list | `order`, `method`, `stable`, `by` |
| `filter(list, f)` | the items where `f` says `true` | |
| `map(list, f)` | `f` of every item | |
| `take(list, n)` | the first `n` items, or letters of text | `from` |
| `join(list)` | the items as one piece of text | `with` |
| `sum(list)` | the total | |
| `average(list)` | the average | |
| `min(list)`, `max(list)` | the smallest and biggest item | |
| `round(x)` | round a number | `digits` |
| `text(x)` | any value as text | |
| `number(t)` | text like `"42"` as a number; stops if it isn't one | |
| `character(n)` | the character with this number: `character(65)` is `"A"` | |
| `kind(x)` | `"number"`, `"text"`, `"bool"`, `"list"`, `"dict"`, `"nothing"`, `"function"`, `"result"`, `"pointer"` or a type's name | |
| `ok(value)` | a result that worked | |
| `err(why)` | a result that failed | |
| `spawn call` | start a call as a task (Chapter 15) | |
| `await task` | what a task gave back; a list of tasks gives a list, and `await first(tasks)` the first one done | |
| `attempt(f)` | run `f`; `ok(what it gave back)`, or `err(why)` if it stopped | `place` |
| `stop(message)` | stop the program with this message | |

## Settings of the built-ins

```text
Settings for sort()
  order    low_first | high_first                     default: low_first
           smallest first, or biggest first
  method   auto | quick | merge | insertion | radix   default: auto
           which sorting method to use (radix works on numbers and text)
  stable   yes | no                                   default: yes
           keep items that tie in the order they were in (no lets auto pick a faster method)
  by       a function                                 default: the item itself
           a function that picks what to sort by

  Tip: sort(x) <by: fn(row) = row[1]> sorts a list of lists by their second item.
```

```text
Settings for print()
  end   new_line | space | nothing   default: new_line
        what to write after the values
  to    output | errors              default: output
        where it goes: the program's output, or its errors (standard error), which a pipe doesn't capture
```

```text
Settings for values inside { } in text
  digits   a number                default: as many as needed
           how many digits to show after the decimal point
  width    a number                default: 0
           pad with spaces so it takes at least this many characters
  align    left | right | center   default: left
           which side to line up on when padding

  Tip: print("Average: {avg <digits: 1>}") shows one digit after the point.
```

```text
Settings for take()
  from   start | end   default: start
         take from the start or from the end
```

```text
Settings for join()
  with   some text   default: ", "
         what goes between the items
```

```text
Settings for round()
  digits   a number   default: 0
           how many digits to keep after the decimal point
```

## Methods on text

| Method | Gives back |
| --- | --- |
| `.length` | how many characters |
| `.upper()`, `.lower()` | in capitals, or small letters |
| `.trim()` | without spaces, tabs and new lines at either end |
| `.split(sep)` | a list of the parts between each `sep` |
| `.words()` | a list of the words |
| `.lines()` | a list of the lines |
| `.contains(t)`, `.starts_with(t)`, `.ends_with(t)` | `true` or `false` |
| `.find(t)` | the position of the first `t`, counted from 0, or `nothing` |
| `.slice(from, to)` | the characters from `from` up to (not including) `to`, or to the end without `to`; negative positions count from the end |
| `.replace(old, new)` | every `old` replaced by `new` |
| `.repeat(n)` | the text `n` times |
| `.code()` | a single character's number |
| `.slice_bytes(a, b)` | like `.slice`, with positions that count bytes, for a file that isn't text |
| `.bytes()` | its bytes, as a list of numbers |
| `.matches(pattern)` | `true` if all of the text fits a pattern like `"[0-9]+"` |
| `.find_all(pattern)` | a list of every part that fits a pattern |

`text[n]` is the character at position `n`. A `for` loop over text goes
through its characters.

## Methods on lists

| Method | Does |
| --- | --- |
| `.length` | how many items |
| `.add(x)` | add `x` to the end (`var` lists only) |
| `.pop()` | take off the last item and give it back (`var` lists only) |
| `.remove(x)` | remove the first item equal to `x` (`var` lists only) |
| `.contains(x)` | `true` if `x` is in the list |
| `.find(x)` | the position of the first `x`, or `nothing` |
| `.slice(from, to)` | the items from `from` up to (not including) `to`, or to the end without `to` |

`list[n]` reads an item; `list[n] = x` sets one; negative positions count
from the end. `a + b` joins two lists.

## Methods on dictionaries

| Method | Does |
| --- | --- |
| `.length` | how many keys |
| `.get(key, default)` | the value, or `default` if the key isn't there |
| `.contains(key)` | `true` if the key is there |
| `.keys()`, `.values()` | lists of the keys and values, in the order they were added |
| `.items()` | a list of `[key, value]` lists |
| `.remove(key)` | remove a key (`var` dictionaries only) |

`dict[key]` reads a value (stopping if it's missing); `dict[key] = x` sets
one. A `for` loop over a dictionary goes through its keys.

## Built-in libraries

### `math`

```text
  math.sqrt(x)               the square root
  math.abs(x)                the distance from zero: abs(-3) is 3
  math.floor(x)              the whole number at or below x
  math.ceil(x)               the whole number at or above x
  math.sin(angle)            sine of an angle in radians
  math.cos(angle)            cosine of an angle in radians
  math.tan(angle)            tangent of an angle in radians
  math.atan2(y, x)           the angle (in radians) from the x axis to the point (x, y)
  math.hypot(x, y)           the length of the line from (0, 0) to (x, y)
  math.pow(x, n)             x to the power n: math.pow(2, 10) is 1024
  math.exp(x)                e to the power x
  math.log(x)                the natural logarithm of x, or another with <base: 10>
  math.clamp(x, low, high)   x, kept between low and high
  math.radians(degrees)      turn degrees into radians
  math.degrees(radians)      turn radians into degrees
  math.pi                    half a turn in radians, 3.14159...
  math.tau                   a whole turn in radians, 6.28318...
  math.e                     2.71828...
```

### `files`

```text
  files.read(path)                        all the text in a file
  files.lines(path)                       the lines of a file, as a list of text
  files.write(path, text)                 make or replace a file holding this text
  files.append(path, text)                add text to the end of a file, making it if needed
  files.exists(path)                      true if there is a file or folder at this path
  files.delete(path)                      delete a file, or a folder with nothing in it
  files.list(folder)                      the names in a folder, in order ("." is the folder it runs in)
  files.is_folder(path)                   true if this path is a folder
  files.make_folder(path)                 make a folder, and any folders above it that are missing
  files.copy(from, to)                    copy a file, or a folder with everything in it
  files.move(from, to)                    move or rename a file or folder
  files.delete_folder(path)               delete a folder and everything in it
  files.size(path)                        how many bytes a file holds
  files.modified(path)                    when a file last changed, in seconds since 1970 (like time.seconds())
  files.full_path(path)                   the full path of a file or folder, from the top of the disk, with any links followed; nothing if it isn't there
  files.temp_folder()                     make a new, empty folder for temporary files, and give back its path
  files.wait_for_change(paths, seconds)   wait until a file in a path or list of paths (folders all the way down) changes, appears or goes, and give back which; [] if the seconds pass first (0 waits as long as it takes)
```

### `time`

```text
  time.now()            seconds since the program started, as a decimal
  time.sleep(seconds)   wait this many seconds (decimals are fine)
  time.seconds()        seconds since 1 January 1970, the usual clock time
  time.date(seconds)    a moment as a dictionary: year, month, day, hour, minute, second, weekday, month_name,
                        day_of_year, zone and offset_minutes. Setting: zone ("local", "UTC" or a name like
                        "Asia/Kolkata"), default "local"
```

### `random`

```text
  random.number(low, high)   a decimal from low up to (not including) high
  random.whole(low, high)    a whole number from low to high, both included
  random.pick(items)         one item of a list, chosen at random
  random.shuffle(items)      put a list in a random order (a let list gives back a shuffled copy)
  random.seed(n)             start the same random numbers every run, for tests
  random.token(bytes)        random text for secrets like session ids, from the system's secure source, as hex (2 letters a byte)
```

### `json`

```text
  json.parse(text)     the value JSON text holds: objects become dictionaries, arrays lists, null nothing
  json.text(value)     a value written as JSON, on one line
  json.pretty(value)   a value written as JSON, over several lines with indents
```

### `system`

```text
  system.run(command, options)    run a program and wait. command is text for the shell, or a list like ["ls", "-l"]; options is a dictionary of "input", "seconds" (a time limit), "folder", "env", "memory" and "most_output" (megabytes), "keep_input_open", "terminal" and "passthrough". Gives back a dictionary: output, errors, code, timed_out, output_cut, signal, seconds, cpu_seconds, memory (peak megabytes), input_used and stopped_while
  system.run_all(jobs, at_once)   run several programs at once: jobs is a list of commands, or dictionaries with a "command" and any of run's options; at_once 0 means one per processor. Gives back run's results (each with its "command"), in order
  system.args()                   the words typed after the program's name, like rove run app.rv these words
  system.env(name)                an environment variable's text, or nothing if it isn't set
  system.exit(code)               end the program now; 0 means it went fine
  system.is_terminal()            true if what the program prints goes to a terminal, not a file or pipe
  system.is_testing()             true while rove test runs this program for its tests: put what should only happen for real, like starting a server, under if not system.is_testing():
  system.input_ended()            true once input() has met the end of the input (Ctrl-D, or the end of a file piped in), to tell that apart from an empty line
  system.folder()                 the folder the program is in now, as a full path
  system.change_folder(path)      go into another folder, like a shell's cd: files and programs run after it start from there
  system.set_env(name, value)     set an environment variable for this program and every program it runs; nothing as the value takes it away
  system.ignore_interrupts(on)    true: Ctrl-C no longer ends this program, nor Ctrl-Z stops it (programs it runs still get them); false: they do again
  system.pipeline(commands, options)  run programs joined by pipes, like a shell's a | b | c; options: "from", "to", "append", "errors_to", "capture", "folder" and "env". Gives back code, codes, signal, output, errors, seconds and stopped (a job number if Ctrl-Z stopped them)
  system.start(command, options)  start a program, or a list of commands joined by pipes, in the background and give back its job number; options as for pipeline, without "capture"
  system.wait(job, seconds)       wait for a job to end or be stopped, and give back its code, signal, seconds, command and stopped; nothing if the seconds pass first (0 waits as long as it takes)
  system.end(job)                 end a job, and everything it started, and give back what system.wait would
  system.resume(job, front)       let a stopped job go on: front true gives it the terminal and waits (like fg); false lets it run in the background (like bg)
  system.jobs()                   the jobs running or stopped, and those that ended since the last look, with job, command, state, code and signal
  system.read_key()               wait for one key and give back its name: "a", "enter", "up", "ctrl-c" and the like; nothing at the end of the input
```

### `net`

```text
  net.listen(host, port)                     start a server on a port and give it back; host "localhost" lets only this computer connect, "" any computer; port 0 picks a free one
  net.accept(server, seconds)                wait for the next connection to a server and give it back; nothing if the seconds pass first (0 waits as long as it takes)
  net.connect(host, port, seconds)           connect to a server, like ("example.com", 80, 10), and give back the connection
  net.send(connection, text)                 send text; false if the other side has hung up
  net.receive(connection, seconds)           the text that has arrived (maybe only part of a message), "" once the other side hangs up, or nothing if the seconds pass first (0 waits as long as it takes)
  net.send_file(connection, path)            send everything in a file, straight from the disk (pictures too); false if the other side has hung up
  net.ready(handles, seconds)                wait until any of a list of servers and connections has something to read, and give back those that do; [] if the seconds pass first (0 waits as long as it takes)
  net.byte_size(text)                        how many bytes text takes when it's sent (letters like é take two or more)
  net.close(handle)                          hang up a connection, or stop a server
  net.port(server)                           the port a server is listening on
  net.peer(connection)                       the address of who is on the other end, like "127.0.0.1"
  net.websocket(connection, key)             answer a browser's request for a WebSocket (key is its Sec-WebSocket-Key header) so the connection carries whole messages; false if the other side has hung up
  net.send_message(connection, text)         send one text message over a WebSocket; false if the other side has hung up
  net.receive_message(connection, seconds)   the next whole message from a WebSocket, "" once the other side hangs up, or nothing if none came before the seconds passed (0 waits as long as it takes; pings are answered for you)
```

## The standard library, written in Rove

These have more functions than are listed here (the helpers they're built
from); `rove settings NAME` shows them all, with a description of each.

| Library | Main functions |
| --- | --- |
| `process` | `run(command, input, seconds, options)`, `run_all(jobs, at_once)`, `summary(result)`, `output(command)`, `succeeds(command)` |
| `cli` | `paint(text, style)`, `show(markup)`, `render(markup)`, `table(rows)`, `box(message)`, `rule(title)`, `progress(done, total)`, `success(text)`, `failure(text)`, `status`, `spinner`, `colors(on)`, `width()`, `args()` |
| `compare` | `check(name, expected, actual)`, `same`, `differences`, `diff`, `explain`, `first_difference`, `visible` |
| `http` | `get_json(url)`, `post_json(url, value)`, `request(method, url, body, headers)`, `encode`, `decode`, `parse_query`, `make_query`, `parse_url`, `status_text`, `read_request`, `write_response` |
