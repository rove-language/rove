# What's Coming Next

Rove is young. Everything in the earlier chapters works today, and every
example was tested against the current compiler. This chapter is
different: it describes parts of Rove's design that are **planned but not
built yet**. The code here is marked as not tested, because it won't run
today.

Knowing what's coming helps you see where the language is going, and why
some things are the way they are now.

## Doing many things at once: `spawn` and `await`

Today, a Rove program does one thing at a time. (`system.run_all` and
`process.run_all` can run several *other programs* at once, and `net.ready`
lets a server juggle many connections, but your own Rove code runs in one
line of work.)

The design adds tasks. `spawn` starts one, and `await` waits for its
answer:

```rove ignore
let weather = spawn fetch("weather.api/today")
let news    = spawn fetch("news.api/top")

print(await weather)   # both downloads ran at the same time
print(await news)
```

Planned alongside it:

- `await all([a, b, c])` for every result, and `await first([a, b])` for
  whichever finishes first.
- A `parallel` setting on loops: `for photo in photos <parallel: yes>:`
  spreads the work across every processor core.
- `channel()`, a safe pipe for tasks to pass messages.
- Tasks tied to the block that started them, so unfinished work can't
  leak into the background, and a checker that refuses to build code
  where two tasks could change the same data at once.

This will also let `harbor` run routes side by side.

## Windows

Rove runs on Linux and macOS today. Windows support, for both the `rove`
tool and the programs it builds, is planned. Until then, WSL (the Windows
Subsystem for Linux) runs Rove well.

## A package registry

Today `rove add` gives you Rove's own packages, or adds one from a folder on your computer. The plan is a registry on the
web, so that anyone can publish packages and everyone can add them by
name.

## Optional and failing types: `text?` and `Config!`

Chapter 10 showed `nothing`, `ok`/`err` and `?`, which work today and are
checked while the program runs. The design also lets a function's *type*
say that a value might be missing (`?`) or that a call might fail (`!`),
so the checker can make sure every caller handles it before the program
runs:

```rove ignore
fn find_email(name) -> text?:
    ...

let email: text? = find_email("Ava")

if email is some(e):
    send(e)
else:
    print("No email on file")

let shown = email or "unknown"

fn load_config(path) -> Config!:
    let text = read_file(path)?
    return parse(text)?
```

Writing types on `let` lines (`let price: number = 9.99`) is part of the
same work.

## Memory choices: `owned` and `manual`

Today every value is managed by the garbage collector (Chapter 15). The
design gives each value a `memory` setting with two more choices:

- `owned`: one owner, freed the moment it's no longer needed, like Rust,
  with the checker proving it's safe.
- `manual`: you decide when it's freed, like C, allowed only inside a
  function marked `<memory: manual>` so it's easy to find and review.

```rove ignore
let frame = buffer(1920 * 1080) <memory: owned>
```

## More settings on more things

The design has settings in places that don't have them yet:

- **Lists:** `list() <growth: fixed, size: 1000>` for a list that never
  needs to grow, and `<keep_last: 100>` for one that keeps only the newest
  items.
- **Numbers:** `<size: 8>` (or 16, 32, 64, `big`) and
  `<overflow: error | wrap | clamp>` on one number, for hardware code and
  hashing.
- **Loops and lists:** `<bounds: unchecked>` on one hot loop that has been
  measured and proven safe, and `<simd: yes>` to use special processor
  instructions.
- **Types:** `type Pixel <layout: packed>` to control exactly how a record
  sits in memory.
- **Live settings**, which can change while the program runs:
  `set cache <max_items: 20>`.
- **`settings(value)`** to ask a value for its current settings.

Every one of them follows the same rules as the settings you know: a
sensible default, set on one thing, and the closest one wins.

## Borrowing from Python and C headers

Chapter 16's `c fn` and `cpp fn` lines work today. The design goes further:

```rove ignore
import c "sqlite3.h" as sql          # read the header directly, no c fn lines
import python "numpy" as np          # use Python libraries

let grid = np.zeros([3, 3])
```

## More tools

- `rove new myapp` to start a project folder.
- `rove fmt` to tidy code into the standard style.
- `rove fix` to apply the fixes that error messages suggest, and to turn
  line numbers into named sections.
- `rove` on its own as an interactive playground.
- An editor plugin where typing `sort(x) <` pops up every setting.

## Open questions

A few parts of the design are still being decided, and you may have
opinions:

- Should several settings be groupable under one name, like
  `<preset: low_memory>` for a single function?
- Which first big project should prove Rove: scripts, games or web
  servers?

## Rove's rules for new features

Whatever gets added, it has to pass Rove's five design rules (Appendix D):
defaults first, settings are local, closest wins, readable out loud, and
nothing hidden. A feature that breaks one doesn't go in.

That's the end of the book. You know enough Rove now to build real
programs, and to read the code of Rove's own libraries and packages, which
is the best next step. Happy roving!
