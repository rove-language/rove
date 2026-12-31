# How stable is Rove?

Short answer: **Rove is v0.x. It is well tested, but it is not stable yet**,
and this page says exactly what that means: which parts you can build on,
which parts may still change, and what we haven't been able to check.

## What "stable" would mean

A language is stable when two things are true:

1. **It does what it says.** Programs give the right answers, on every
   computer, and the compiler doesn't crash or build broken programs.
2. **It keeps doing it.** Code that works today still works, unchanged,
   after you update Rove.

Rove 1.0 will promise both for every 1.x release. Until then, this page is
the promise.

## The promise for 0.x

From 0.1 on, the parts listed as **settled** below don't change in a way
that breaks working code without all three of these:

- a **Breaking** entry in [CHANGELOG.md](CHANGELOG.md) that shows the code
  before and after;
- a checker message for the old way, with a `Fix:` line that says what to
  write instead, for at least one release;
- the change going through a [proposal](CONTRIBUTING.md#proposing-a-language-change)
  first.

**What counts as breaking.** A change is breaking if a program that ran
before now stops, is refused by the checker, or prints something
different. There is a simple test for it: every example in `examples/`, in
the Rove Book and in the docs is run on every change, and checked against
the output written next to it. A change that has to edit one of those
outputs (other than an error report's wording) is a breaking change.

**What isn't.** Better error messages, new built-ins, new settings with a
default that keeps the old behaviour, faster programs, and bug fixes where
Rove disagreed with its own docs. Those can come in any release.

## Settled

These are described in the [reference](docs/reference/index.md)
and haven't changed shape since they were built. Build on them.

| Part | What's promised |
| --- | --- |
| Blocks and names | indentation, `#` comments, `let` and `var`, a `let` list can't change |
| Control | `if` / `else if` / `else`, `for ... in`, `while`, `break`, `continue` |
| Ranges | `a...b` includes both ends and only counts up: it is empty when `b` is smaller, so `0...n - 1` with `n` at 0 runs no times |
| Functions | `fn`, defaults, functions without names, closures, recursion |
| Numbers | whole numbers are 64-bit and stop instead of overflowing; decimals are 64-bit; `/` gives a whole number when exact; `%` takes the sign of the number on its right; dividing by zero stops; `math.floor(a / b)` and `math.ceil(a / b)` are exact for whole numbers |
| Text | `"..."` with `{slots}`, positions count characters (not bytes), `+` joins |
| Lists and dictionaries | positions from 0, `-1` is the last, a missing position stops; dictionaries keep the order keys were added; `==` compares deeply |
| Settings | `<name: value>` tags on calls and in slots, `using` blocks and lines, `using ... in <section>`, closest wins; each built-in's settings and defaults as `rove settings` lists them |
| Types and `match` | `type` records with fields and defaults; `match` patterns (values, ranges, `\|`, names, `if`, lists, records, `ok`/`err`) |
| Errors | `ok`, `err`, `?`, `attempt`; a failure nobody looks at is a mistake; checks before running; a stop report names the line |
| Organising | `use`, your own files as modules, named sections, `\|>` |
| Tests | `test` blocks, `expect`, `.out` files, `rove test` |
| Built-ins | the names and behaviour in the Rove Book, Appendix C, first table |
| Libraries | `math`, `files`, `time`, `random`, `json`, `system` |
| Commands | `rove run`, `rove build` for this computer, `rove test`, `rove check` |
| Saved words | `import` can't be a name, so it can be added later without breaking code |

## May still change

These work and are tested, but they are new, or we already know we may
want them different. Use them, but expect to update code that uses them.

| Part | Why it may change |
| --- | --- |
| Calling C and C++ (`use c`, `c fn`, `use cpp`, `cpp fn`) | `import c`, reading C headers directly, is planned and may replace some of this |
| Operators on types (`+ = plus` in a `type`) | new; comparing (`<`) and reading with `[ ]` may get lines like these too |
| C pointers that Rove frees (`-> pointer <free: ...>`, `rove_memory`) | new; the moment Rove frees one may change |
| The `tensor` and `llm` packages | new; their names may still be adjusted, and graphics card (GPU) support is still to come |
| The `clockwork` package (jobs that run by themselves) | new; its names, and the words `every` and `at` take, may still be adjusted. Not yet tried on a Mac |
| `net`, `http`, `process`, `cli`, `compare`, `js`, `board` | the newest libraries; their names and results may still be adjusted |
| Browser builds (`--web`, `--wasm`, `rove web`) and boards (`--board`) | new, and used far less than native programs |
| Notes about values never used and lines that would stop, and `rove check --json` | new; which things are worth a note may change, and the JSON may gain fields |
| `rove lsp` (editor help) | what it shows and offers is still growing |
| Error and stop messages | they will keep getting clearer; don't read them from a program |
| What `rove c` and `rove js` show | the C and JavaScript Rove writes are not a format to build on |
| `math` functions in the browser | `math.cos`, `math.sin` and friends come from the computer's maths library natively and from JavaScript's in a browser; the two can differ in the last bit, which a huge number like `math.cos(7e14)` makes visible. Making them match exactly needs Rove's own versions. |
| A tag on a call inside `{ }` | a setting the call takes goes to the call, and only the rest format the result (`"{round(x) <digits: 2>}"`); sending it to both, or making it always formatting, are the other ways this could go |
| `using` on a library's function (`using time.date <zone: "UTC">`) | written as the call is, `library.function`; a `using` for a whole library at once (`using time <zone: "UTC">`) is the other way this could have gone, and may come later as well |
| `time.date`'s `"zone"` field | named by its distance from UTC (`"UTC+05:30"`) so it is the same everywhere; short names like `"IST"` may come back as a separate field |
| WebSockets (`net.websocket`, `net.send_message`, `net.receive_message`) | the server's side only, and text messages only; a client side and binary messages may come; `net.close` on a WebSocket sends a close (code 1000) first, and the names may still be adjusted |
| HTTPS for `harbor` apps (`harbor.serve(app) <proxy: https>`) | harbor speaks plain HTTP and a proxy in front of it does the HTTPS; HTTPS inside Rove itself may come later, and the setting may then gain more choices |
| Pages a server sends (`page.document`, `page.to_html`, and `page.form` with an address) | `harbor.html(page.document(piece))` keeps the two packages apart; `harbor.serve(routes, page.reply)` is the short way since December 2026, and buttons that call the server by themselves may come |
| `server fn` | new; a page gets nothing of it today, and can't call it. Calling one from a page, which then asks the server by itself, is planned; the word may still change |
| Kinds for parameters (`fn add(item: text)`) and names (`let price: number`), `or nothing`, lists of words (`state: new | paid`), `list of text`, `dict Message:`, and values given to a function by name | new in December 2026; a way to say what a function gives back may come |
| `math.pow`, `math.exp`, `math.log`, and numbers written with e (`1e-4`) | new in December 2026. A power of whole numbers is whole and stops when it's too big; the names are the usual ones and will likely stay |
| How a decimal below 0.0001 is shown | its first 10 digits, like `1.234e-07`, since December 2026; it was rounded to 10 places before, so it could be shown as 0 |
| What a function needs and promises (`needs`, `promises`) | new; which values `rove test` makes up will grow (whole numbers, text, true or false, and lists of numbers or text today), a way to turn the checks off for speed may come, and `rove check` will prove more of them (whole numbers and the length of lists today) |
| Tests for any values (`test "..." for any a, b:`) | new in December 2026; the same values as for promises are made up, for at most 4 names, and only code that stays inside the program can be tested this way. More will be proved over time, and a test that is proved today stays right |
| Stand-ins in tests (`pretend`) | new in December 2026; a stand-in for a function that comes with Rove has to give back the same kind of value, and `math` and the parts of the language itself can't be pretended. Those limits may loosen |
| Tasks (`spawn`, `await`, `await first`) | new in December 2026. Tasks wait at the same time but take turns to work things out, on one processor core; in JavaScript, in a browser and on a board they run one after another. Channels, a limit on how many run at once, and loops spread over every core may come |
| Limits | how deep functions can call themselves (100,000 on a computer, 8,000 in a browser, 200 on a board), and how much memory a program may use |
| An `if` that gives a value, `or else`, and adding dictionaries | new; what they do is settled, but their error messages may improve |
| Short web apps (`page.edit`, `page.entry`, `page.keep`, `page.reply`, `wire.ask`, `wire.show`, `harbor.fields`, routes in a dictionary) | new in December 2026; names may still change |
| Packages (`harbor`, `cellar`, `page`, `robot`, ...) | each has its own version and its own changelog |

Things that are planned but **not built** (loops spread over every processor core, `set`, `T!` types, the `memory` setting, Windows) are listed in the
[status page](docs/status.md).

## How Rove is checked

Rove is checked in all of these ways. The first two run by themselves on
every change, on Linux and macOS; the others are run by hand, before changes are
published.

| Check | What it does |
| --- | --- |
| `cargo test` | the reader, checker, settings, translator and tools, piece by piece |
| `rove test examples` | every example runs and prints exactly its `.out` file |
| `rove test` on the book and docs | every Rove example on every page runs and prints what the page shows |
| `tests/three_ways.js` | every program runs as C, as JavaScript and as WebAssembly, and all three must print the same |
| `tests/memory_check.sh` | every program runs under memory checkers, which stop it on any out-of-bounds read, use of freed memory, or C the standard leaves open |
| `tests/fuzz.js` | thousands of random programs run as C and JavaScript and must agree; thousands of broken programs must get an error report, never a crash |
| `selfhost/compare.rv` | a second compiler, written in Rove, must read, check and translate every program exactly as the Rust compiler does, byte for byte |
| `tests/editor/run.sh` | Neovim starts `rove lsp` and must show the mistake, hover, completion and go to definition |
| `tests/board/run.sh --check` | programs built for a board run on an emulated chip and must print what they print on a computer |

Each bug these find is fixed with a test that would have caught it, so it
can't come back unnoticed.

## What we can't check yet

Some things can only be learned from people using Rove, and we won't call
Rove stable until they have been:

- **Real users.** So far Rove has been written and used by the people who
  make it. The examples, the book and the tests are all programs we
  wrote, so they share our blind spots. Real projects find different
  bugs.
- **Real hardware.** Board programs are tested on an emulated chip, not on
  a real ESP32 or Pico with real sensors and timing.
- **Real editors.** `rove lsp` is tested message by message, and inside
  Neovim, a real editor we didn't write (`tests/editor/run.sh`). It
  hasn't been tried inside a real VS Code with the Rove extension.
- **Other computers.** The checks above run on Linux, with gcc. macOS is
  supported, but checked far less, and Windows isn't supported yet.
- **Time.** A promise is only worth something once it has been kept for a
  while. Rove is weeks old.

If you use Rove for something real, please tell us what broke or
surprised you. That is the evidence this page is still missing.
