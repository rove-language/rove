# `system`: arguments, the environment and other programs

The program's own surroundings. For running other programs with more detail, see [`process`](process.md).

```rove
use system
```

## Contents

### `system.run(command, options)`

Run a program and wait. command is text for the shell, or a list like ["ls", "-l"]; options is a dictionary of "input", "seconds" (a time limit), "folder", "env", "memory" and "most_output" (megabytes), "keep_input_open", "terminal" and "passthrough". Gives back a dictionary: output, errors, code, timed_out, output_cut, signal, seconds, cpu_seconds, memory (peak megabytes), input_used and stopped_while.

### `system.run_all(jobs, at_once)`

Run several programs at once: jobs is a list of commands, or dictionaries with a "command" and any of run's options; at_once 0 means one per processor. Gives back run's results (each with its "command"), in order.

### `system.args()`

The words typed after the program's name, like rove run app.rv these words.

### `system.env(name)`

An environment variable's text, or nothing if it isn't set.

### `system.exit(code)`

End the program now; 0 means it went fine.

### `system.is_terminal()`

True if what the program prints goes to a terminal, not a file or pipe.

### `system.is_testing()`

True while rove test runs this program for its tests: put what should only happen for real, like starting a server, under if not system.is_testing():.

### `system.input_ended()`

True once input() has met the end of the input (Ctrl-D, or the end of a file piped in), to tell that apart from an empty line.

### `system.folder()`

The folder the program is in now, as a full path.

### `system.change_folder(path)`

Go into another folder, like a shell's cd: files and programs run after it start from there.

### `system.set_env(name, value)`

Set an environment variable for this program and every program it runs; nothing as the value takes it away.

### `system.ignore_interrupts(on)`

True: Ctrl-C no longer ends this program, nor Ctrl-Z stops it (programs it runs still get them); false: they do again.

### `system.pipeline(commands, options)`

Run programs joined by pipes, like a shell's a | b | c: each one's output flows into the next as it's printed. options is a dictionary of "from" (a file for the first one's input), "to" (a file for the last one's output), "append", "errors_to" (a file, or "output"), "capture" (true gives the output back instead of printing it), "folder" and "env". Gives back a dictionary: code (the last one's), codes, signal, output, errors, seconds and stopped (a job number if Ctrl-Z stopped them, for system.resume; otherwise nothing).

### `system.start(command, options)`

Start a program, or a list of commands joined by pipes, in the background and go on at once; gives back its job number for system.wait, system.end and system.resume. options: "from", "to", "append", "errors_to", "folder" and "env", as for system.pipeline.

### `system.wait(job, seconds)`

Wait for a job from system.start to end, or to be stopped, and give back a dictionary of its code, signal, seconds, command and stopped; nothing if the seconds pass first (0 waits as long as it takes).

### `system.end(job)`

End a job from system.start, and everything it started, and give back what system.wait would.

### `system.resume(job, front)`

Let a stopped job go on. front true: it gets the terminal and this waits for it, like a shell's fg, giving back what system.pipeline would; false: it runs in the background, like bg, and this gives back nothing.

### `system.jobs()`

The jobs that are running or stopped, and those that ended since the last look (each listed once), as dictionaries of job, command, state ("running", "stopped" or "done"), code and signal.

### `system.read_key()`

Wait for one key and give back its name: a character like "a", or "enter", "tab", "backspace", "escape", "up", "down", "left", "right", "home", "end", "delete", "ctrl-c" and the like; nothing at the end of the input. Typed keys don't show while a program reads keys.

## Example

```rove args="report.csv --quiet"
use system

print(system.args(), system.env("SURELY_NOT_SET"))
print(system.input_ended())
let r = system.run(["echo", "hi"], {})
print(r["output"].trim(), r["code"])
```

```output
["report.csv", "--quiet"] nothing
false
hi 0
```
