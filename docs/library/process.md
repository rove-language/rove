# `process`: run programs and check what they did

```text
use process
let result = process.run(["python3", "hello.py"], "Mia\n")
print(result.output)
if not result.ok:
    print("it failed with code {result.code}: {result.errors}")
```

A command is either a list, like ["ls", "-l", "my folder"], which runs the program with exactly those words, or text, like "ls -l | sort", which the shell reads (so pipes and * work, and spaces split words). Text that is just one program and its words runs as that program, so a crash shows as the program's own signal.

run waits until the program ends and its output is closed. A program that leaves something running in the background (like "sleep 60 &") keeps its output open, so run waits for that too, unless there's a time limit. Python's subprocess does the same.

This file is written in Rove, on top of system.run from the built-in system library.

## Example

```rove
use process

let r = process.run(["sh", "-c", "echo hi; exit 3"])
print(r.output.trim(), r.code, r.ok)
print(process.summary(r))
print(process.run(["tr", "a-z", "A-Z"], "typed in\n").output.trim())
let slow = process.run(["sleep", "5"], "", 0.2)
print(slow.timed_out)
```

```output
hi 3 false
it ended with exit code 3.
TYPED IN
true
```

## Types

### `process.Run`

What happened when a program ran.

| Field | About |
| --- | --- |
| `command: any` |  |
| `output: text` | Everything it printed. |
| `errors: text` | What it printed as errors (its "standard error"). |
| `code: any` | Its exit code: 0 means it went fine. nothing if it was stopped for taking too long. |
| `timed_out: bool` | True if it ran past its time limit and was stopped. |
| `output_cut: bool` | True if it printed more than "most_output" allows, and was stopped. |
| `ok: bool` | True if it ended by itself with exit code 0. |
| `seconds: number` | How long it ran, in seconds, and how much of that the processor spent on it. |
| `cpu_seconds: number` |  |
| `memory: number` | The most memory it used at once, in megabytes. |
| `input_used: number` | How many bytes of its input it read. |
| `stopped_while: any` | When it timed out: "reading input" (it wanted more input than it was given), "running" (busy, maybe in a loop that never ends) or "waiting" (for something else). nothing otherwise, or where the computer can't tell. |
| `signal: any` | The signal that stopped it, like "SIGSEGV" for a crash, or nothing. |


## Functions

### `process.run(command, input = "", seconds = 0, options = {})`

Run a program and wait for it to end. `input` is typed into it, as if someone typed it on the keyboard. `seconds` is the time limit: 0 means no limit. `options` can also say:

```text
"folder"   the folder it runs in
"env"      environment variables to set, like {"LANG": "C"};
           nothing as a value takes one away
"memory"   the most memory it may use, in megabytes
"most_output"  the most it may print, in megabytes, errors included
"keep_input_open"  true leaves its input open after `input`, so a
           program that wants more waits instead of seeing it end
"terminal" true runs it on a terminal instead of pipes, as if a
           person were typing: a program that holds back output for
           pipes (C's printf does) prints each line at once, shows a
           question before waiting for the answer, and loses nothing if
           it crashes or runs out of time. Its errors show in its
           output, as they would on a screen.
"passthrough"  true lets it use this program's own input, output and
           errors, as if run directly: output and errors are "", but
           its time, memory, code and signal are measured

process.run(["python3", "game.py"], "5\n", 2, {"folder": "game"})
```

### `process.run_all(jobs, at_once = 0)`

Several programs at once. Each job is a command, or a dictionary with a "command" and any of run's settings, like

```text
{"command": ["python3", "a.py"], "input": "5\n", "seconds": 2}
```

at_once is how many run together: 0 means one per processor. The results come back in the same order as the jobs.

### `process.summary(result, input = "")`

One plain sentence on how a run ended, like "it was stopped after 2 seconds while it was waiting for more input (it had read all 6 bytes it was given)."

### `process.output(command, input = "")`

Just what a program prints. If it fails, the program stops and shows why, which is what you want most of the time.

### `process.succeeds(command, input = "")`

True if the program ran and ended with exit code 0.

### `process.shown(command)`

A command as it would be typed.


---

*This page is made from the comments in `library/std/process.rv`. Read the file itself for every detail.*
