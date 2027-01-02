# Tasks

> `spawn` *call*
> `await` *task*
> `await` *list of tasks*
> `await first(`*list of tasks*`)`

A task is a call that goes on while the rest of the program does too.
`spawn` starts one and gives back a task; `await` waits for a task and
gives what its call gave back.

```rove
use time

fn load(name):
    time.sleep(0.02)
    return "the {name} page"

let home = spawn load("home")
let shop = spawn load("shop")
print(await home)
print(await shop)
```

```output
the home page
the shop page
```

Both are loaded in the time it takes to load one.

## Starting

`spawn` needs a call after it. The task starts at once, and runs until it
first waits for something; then the code after the `spawn` goes on. So the
values given to the call are the ones they have at the `spawn`.

A task is a value like any other: it can be in a list, and `kind(task)` is
`"task"`. `map(urls, fn(url) = spawn fetch(url))` starts one for each item.

## Waiting

- `await task` gives what the call gave back. If the task stopped, the
  program stops there with the task's own message and line. It can be
  awaited more than once.
- `await tasks` waits for every task in a list and gives a list of the
  answers, in the same order. `await all(tasks)` is another way to write it.
- `await first(tasks)` gives the answer of the first task that's done and
  **cancels** the others. If the first one done stopped, so does this.
- `await task?` is `(await task)?`: it passes an `err(...)` or `nothing` up.
  For a part of the answer, write brackets: `(await task).status`.

A cancelled task ends where it is waiting. The programs it runs are ended
and its connections are closed. Awaiting it afterwards stops the program.

```rove
use time

fn answer(name, seconds):
    time.sleep(seconds)
    if name == "broken":
        stop("{name} doesn't answer")
    return name

print(await map(["a", "b", "c"], fn(name) = spawn answer(name, 0.01)))
print(await first([spawn answer("near", 0.01), spawn answer("far", 9)]))

let broken = spawn answer("broken", 0.01)
print(attempt(fn() = await broken))
```

```output
["a", "b", "c"]
near
err("broken doesn't answer")
```

## Nothing is left behind

A function waits for the tasks it started before it ends, and so do a test
and the program. (A function without a name leaves that to the function it's
in.) If one of them stopped, or gave back an `err(...)`, and nothing awaited
it, the program stops there and says so. That's why a function can't give
back a task it starts: give back the answer, and write `spawn` where the
function is called.

When something stops inside `attempt(...)` or a test, the tasks started
there are cancelled.

## What overlaps

Tasks go on at the same time where they **wait**: `time.sleep`, the `http`
and `net` libraries, running programs with `system` or `process`,
`files.wait_for_change`, and `await` itself. Everything else, like working
something out, reading a file or waiting for `input`, is done by one task at
a time, on one processor core. So between two waits nothing else can change
a list or a `var` a task is using, and tasks need no locks. After a wait,
another task may have changed what they share.

Tasks don't make calculations faster. Inside a task, functions can call each
other 6,250 deep instead of 100,000.

In JavaScript (`rove run --js`), in the browser and on boards, a task runs
from start to end where it's spawned. Programs give the same answers there,
but take as long as all the tasks together, and `await first` gives the first
task of the list. Only what a task changes shows the difference: read a list
it adds to after you `await` it, as before that a task may have done all of its
work or only the start. A task that never ends, like a server, needs the C version.
