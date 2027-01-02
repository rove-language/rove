# Rove: Language Design

Nov 28, 2026

## The big idea

Rove reads like Python and runs like Rust or C. Everything works well out of the box, and when you need more control you change one setting on one thing, right where you use it.

To see it in action, the companion page [Rove by example](../demo/index.html) shows 25 small programs next to the output each one would print.

Most languages force a choice. Easy languages (Python, JavaScript) are pleasant but slow and hide the details. Deep languages (Rust, C) are fast and powerful but make you spell out every detail, even for a five-line script. Rove removes that choice:

- **Beginner or small script:** write plain code. Every built-in uses smart defaults, so `sort(scores)` just works.
- **Big or speed-critical project:** open a *settings tag* on the exact thing you care about, like `sort(scores) <method: quick>`, and tune it. Nothing else in your program changes.

The same program can start as a quick script and grow into a serious system without being rewritten in another language. That is Rove's promise.

**Who it is for:** students and hobbyists, data and automation work, web back-ends, games, tools, and systems code that needs speed.

**The name:** to *rove* is to wander freely. You can wander as deep into the details as you want, and come back up whenever you like.

## Settings tags: the heart of Rove

A settings tag is a pair of angle brackets after something, holding `name: value` pairs. It changes how that one thing behaves, and nothing else.

```
let scores = list() <growth: fixed, size: 1000>
sort(scores) <method: quick>
let page = fetch(url) <timeout: 5s, retries: 3>
```

There are no global switches or modes. You never flip one button that changes the whole program. Every setting belongs to one feature or one function.

### Where a tag can go

The same tag works at three sizes. When two disagree, the closest one wins.

1. **On one use:** `sort(scores) <method: quick>` affects only this call.
2. **On a block of code:** everything indented under `using` gets the setting.
3. **On a whole file:** a `using` line at the top applies to every use of that feature in the file.

```
using sort <method: quick>          # whole file: every sort is quick

fn report(rows):
    using fetch <timeout: 2s>:      # just this block
        let a = fetch(url_a)
        let b = fetch(url_b) <timeout: 10s>   # closest wins: 10s here
    sort(rows)                      # quick, from the file
```

Notice that even the file-level line names one feature (`sort`). It is a setting for sort, not a mode for the program.

### Your own functions get settings too

Any function can declare its own settings with defaults. Callers use them with the same tag syntax.

```
fn greet(name) <style: friendly | formal = friendly>:
    match settings.style:
        friendly => print("Hey {name}!")
        formal   => print("Good day, {name}.")

greet("Mia")                    # Hey Mia!
greet("Mia") <style: formal>    # Good day, Mia.
```

`friendly | formal` lists the allowed values, and `= friendly` is the default. Rove checks every tag before the program runs, so `<style: formel>` is caught immediately with a suggestion.

A setting can also hold any number or any text:

```
fn serve(app) <port: number = 8000, host: text = "localhost">:
    print("serving on {settings.host}:{settings.port}")

serve(app) <port: 9000>
```

Number and text settings always have a default, so they always hold a value.

### Finding settings without reading manuals

- In the editor, typing `sort(x) <` pops up every setting `sort` has, its choices, its default, and a one-line explanation.
- In the terminal, `rove settings sort` prints the same list.
- In code, `settings(scores)` returns the current settings of a value.

### Changing settings while the program runs

Some settings can change while the program is running. These are called **live** settings. Others are **fixed** at build time so Rove can optimize around them. The settings list marks which is which.

```
let cache = map() <max_items: 100>
# later, when memory is tight:
set cache <max_items: 20>
```

### Common built-in settings

| Feature | Setting | Choices | Default |
| --- | --- | --- | --- |
| `list()` | growth | double, fixed, step | double |
| `list()` | size | any number | 0 |
| `list()` | keep_last | any number (live) | keep all |
| `sort()` | method | auto, quick, merge, radix | auto |
| `sort()` | order | low_first, high_first | low_first |
| `sort()` | stable | yes, no | yes |
| `number` | size | 8, 16, 32, 64, big | 64 |
| `number` | overflow | error, wrap, clamp | error |
| `number` (in text) | digits | any number | as needed |
| `fetch()` | timeout | any duration | 30s |
| `fetch()` | retries | any number | 0 |
| `memory` (per value) | managed | auto, owned, manual | auto |
| `loop` | parallel | no, yes, cores(n) | no |
| `print()` | color | auto, on, off | auto |

## Named sections: tags for parts of your program

*Akshaj's idea.* Any part of a program can be given a name with a tag. You can then use that part anywhere by its name, aim settings at it, and the tools can test, time and report on it by name.

### Naming a part

A tag with no settings inside, followed by a colon, names the indented code under it.

```
<keep_passing>:
    filter(it, fn(s) = s > 50)
```

The two kinds of tag are easy to tell apart. `<order: high_first>` has a colon inside, so it is a **setting**. `<keep_passing>` has none, so it is a **name**.

### Using it anywhere

Write the name without the colon to use that part. In a pipeline, the incoming data arrives as `it`, and the section's last line is passed on.

```
let top3 = scores
    |> <keep_passing>
    |> sort() <order: high_first>
    |> take(3)

let art_top = art_scores |> <keep_passing>     # reused, no copy-paste
```

On its own line, `<setup>` runs that section right there.

### Settings aimed at a section

A settings tag can be aimed at one named part. It is still a setting for one feature, just limited to that section.

```
using sort <method: radix> in <reports>
```

### The tools understand names

- `rove test <load_settings>` runs only the tests for that section.
- `rove time` shows how long each named section took, so the slow part is obvious.
- Error messages say which section they came from, like "in <load_settings>, line 3".
- The editor lists every section, so you can jump to one by name.

### Why names instead of line numbers

Pointing at `line 50` breaks the moment someone adds a line above it, and nobody can tell what line 50 does from the number alone. A name stays correct when code moves and explains itself. If you do point at a line, `rove fix` offers to turn it into a named section for you.

## Everyday syntax tour

Rove uses indentation like Python, a few short keywords, and no semicolons or curly braces. Types are optional: Rove works them out, and you add them only when you want to be explicit.

### Values and variables

```
let name = "Ava"          # can't be changed later
var count = 0             # can be changed
count += 1
let price: number = 9.99  # type written out (optional)
print("Hi {name}, you have {count} item")
```

`let` means "this stays the same" and `var` means "this can vary". Curly braces inside text drop a value in.

### Decisions and loops

```
if count > 10:
    print("lots")
else if count > 0:
    print("some")
else:
    print("none")

let word = if count == 1: "item" else: "items"    # an if can give a value

for fruit in ["apple", "kiwi"]:
    print(fruit)

for i in 1...5:           # 1, 2, 3, 4, 5 (three dots)
    print(i)
```

### Functions

```
fn area(width, height):
    return width * height

fn double(x) = x * 2      # one-line version
```

### Shapes of data (records)

A `type` groups related values under one name, like a form with fields.

```
type Player:
    name: text
    score: number = 0

let p = Player(name: "Zed")
print(p.score)            # 0
```

### Pattern matching

`match` checks a value against several shapes and runs the first that fits. Rove warns you if you forgot a case.

```
match weather:
    "sun"           => print("Go outside")
    "rain" | "snow" => print("Take a coat")
    _               => print("Check the sky")
```

### Pipelines

The `|>` arrow passes a result to the next step, so data reads top to bottom like a recipe.

```
let top3 = scores
    |> filter(fn(s) = s > 50)
    |> sort() <order: high_first>
    |> take(3)
```

## Safety: no null, errors as values

Rove removes the two most common causes of crashes: "nothing" values that sneak in unnoticed, and errors that nobody handles.

### Maybe a value: `?` types instead of null

Many languages have a "null" value meaning "nothing here". Forgetting to check for it is one of the most common bugs in software. Rove has no null. If something might be missing, its type says so with a `?`, and Rove makes you deal with that before using it.

```
let email: text? = find_email("Ava")    # might be missing

if email is some(e):
    send(e)
else:
    print("No email on file")

let shown = email or "unknown"           # quick default
```

### Errors are values you can see

A function that can fail says so with `!` in its result. The caller can handle the error, or pass it upward with a single `?`.

```
fn load_config(path) -> Config!:
    let text = read_file(path)?      # if this fails, stop and return the error
    return parse(text)?

match load_config("app.cfg"):
    ok(cfg)  => start(cfg)
    err(e)   => print("Couldn't load settings: {e}")
```

There are no hidden exceptions that fly out of nowhere. If a function can fail, you can see it in one character.

### Safe by default, deep on request

Numbers that overflow raise a clear error instead of silently wrapping. Lists check their bounds. Memory is cleaned up automatically. Each of these is a per-feature setting you can loosen for speed, such as `<overflow: wrap>` on one number or `<bounds: unchecked>` on one hot loop, and the tooling can list every place you did.

## Speed and depth: how Rove gets fast

Rove gives you Python's *ease* with Rust-like *speed*, because it turns your code into real machine instructions instead of reading it line by line while it runs.

A quick note on words: Python is easy to write but actually quite slow to run (often 10 to 100 times slower than C). Rove aims for C-like running speed while keeping Python-like writing speed.

### Two ways to run the same code

| Command | What happens | Best for |
| --- | --- | --- |
| `rove run app.rv` | Starts instantly, light optimization | Trying things, scripts, learning |
| `rove build app.rv` | Fully optimized program file | Shipping, heavy work |

Same code, same results. You only choose how much time to spend optimizing.

### Why settings tags make Rove fast

When you write `list() <growth: fixed, size: 1000>`, Rove knows at build time exactly what you want. It can build a list specialized for that case, with no extra checks or guessing at runtime. A tag costs nothing to use. It is information that helps the compiler.

### Memory, three levels deep

Memory is where a program keeps its data. Rove lets each value choose how its memory is handled, through the `memory` setting:

1. **auto** (default): Rove cleans up automatically. Fine for nearly everything. It stops the program while it looks, longer the more it holds: about 0.05 seconds with 2 million records, and 0.2 with 8 million.
2. **owned**: each value has exactly one owner and is freed the instant it is no longer needed, like Rust. Zero overhead, and Rove checks it is safe.
3. **manual**: you decide when memory is freed, like C. Only allowed inside a function marked `<memory: manual>`, so it is easy to find and review.

```
let frame = buffer(1920 * 1080) <memory: owned>
```

### Going all the way down

For code that talks to hardware or needs every last bit of speed, Rove offers fixed-size numbers (`<size: 8>`), direct memory layout control on types (`type Pixel <layout: packed>`), and access to special CPU instructions (`<simd: yes>` on a loop). All of these are settings on one thing, never a program-wide mode.

## Doing many things at once

Rove makes it simple to do several things at the same time: `spawn` starts a task, and `await` waits for its answer.

```
let weather = spawn fetch("weather.api/today")
let news    = spawn fetch("news.api/top")

print(await weather)   # both downloads ran at the same time
print(await news)
```

A few more tools cover almost every need:

- **Wait for all:** `await all([a, b, c])` returns every result.
- **First one wins:** `await first([a, b])` takes whichever finishes first and cancels the rest.
- **Parallel loops:** `for photo in photos <parallel: yes>:` spreads the work across every CPU core.
- **Channels:** a `channel()` is a safe pipe for tasks to pass messages to each other.

Tasks are tied to the block that started them. When a block ends, its unfinished tasks are cleaned up, so you cannot accidentally leave work running in the background. Rove also refuses to build code where two tasks could change the same data at once, a bug class called a *data race* that is notoriously hard to find in other languages.

## Tooling and friendly errors

Everything you need comes in one program called `rove`. There is nothing extra to install or configure.

| Command | What it does |
| --- | --- |
| `rove new myapp` | Creates a ready-to-go project folder |
| `rove run` | Runs your program right away |
| `rove test` | Runs every test in the project |
| `rove build` | Makes a fast, finished program file |
| `rove add web` | Downloads and adds a library |
| `rove fmt` | Tidies your code into the standard style |
| `rove settings sort` | Lists every setting a feature has |
| `rove` (alone) | Opens an interactive playground to try code line by line |

### Error messages that teach

When something is wrong, Rove explains it in plain English, points to the exact spot, and suggests a fix.

```
Error: "emial" isn't a name I know.

  --> shop.rv, line 12
   |
12 |     send(emial)
   |          ^^^^^ did you mean "email"? (defined on line 8)

Fix: rename it to `email`, or run `rove fix` to apply this automatically.
```

### Tests live next to code

```
fn add(a, b) = a + b

test "adding works":
    expect add(2, 3) == 5
```

### Functions say what they need and promise

```
fn sale_price(price, percent):
    needs price >= 0 and percent >= 0
    promises result <= price
    return price - price * percent / 100
```

Both lines are checked while the program runs, and `rove test` looks for values that break them. A comment can go out of date; these can't.

### Small core, rich library

The language itself stays small enough to learn in a weekend. Extra power lives in a well-organized standard library (files, web, JSON, dates, math, testing) and in packages added with `rove add`.

## Working with Python, C, and the web

A new language is only useful if it can use the huge amount of code that already exists. Rove can borrow from Python and C directly, and it runs almost anywhere.

### Using Python libraries

```
import python "numpy" as np

let grid = np.zeros([3, 3])
print(grid.shape)     # (3, 3)
```

This gives Rove access to Python's giant library collection on day one (data science, AI, plotting). These calls run at Python speed, so Rove code around them stays fast while the borrowed parts work as they always have.

### Using C libraries

```
import c "sqlite3.h" as sql
```

Rove reads the C header file and lets you call its functions with no glue code. C calls run at full speed.

### Runs everywhere

`rove build` can produce a program for Windows, macOS, Linux, phones, small devices, and **WebAssembly**, which is a format that runs inside web browsers. You choose the target when you build:

```
rove build app.rv --target web
```

The same Rove code can power a command-line tool, a server, and a web page.

## Design rules and open questions

These five rules settle arguments when new features are proposed. A feature that breaks one does not go in.

1. **Defaults first.** Every feature must work well with zero settings.
2. **Settings are local.** A setting belongs to one feature or function. No program-wide modes or master switches.
3. **Closest wins.** A tag on a call beats a block, which beats a file.
4. **Readable out loud.** If a line can't be read aloud in plain words, simplify it.
5. **Nothing hidden.** Errors, missing values, and risky settings are always visible in the code.

### Open questions to decide next

- [ ] Should tags use `< >` or another bracket? `<` also means "less than", so the rule would be: a tag is `<` straight after a call or value with a `name:` inside. Square brackets `[ ]` or `#{ }` are alternatives.
- [ ] Should a library author be able to group several settings under one name, like `<preset: low_memory>` for a single function? (Still per function, not global.)
- [x] What does the file extension look like: `.rv` or `.rove`? **`.rv` or `.rove`**, both work for every Rove file: programs, libraries and packages. The standard library uses `.rv`. The tools refuse any other name.
- [ ] Which first project should Rove target to prove itself: scripts, games, or web servers?
- [ ] Build a tiny prototype (a few hundred lines that run `let`, `print`, and one settings tag) to test how it feels.
