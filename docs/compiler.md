# How the Rove compiler works

A Rove program goes through five stages. Each is its own Rust crate, and
each only talks to the next through plain data, so you can read (and test)
them one at a time.

## Where to start reading

About 13,000 lines in all. A good order, each step building on the last:

1. **Write Rove first.** Run the files in `examples/` and change them.
   `library/std/` is Rove too, and so are the packages (each in its own
   repository, like https://github.com/rove-language/rove/tree/main/packages/harbor), for bigger programs.
2. **`reader/src/token.rs` and `lexer.rs`**: text into words and symbols.
   Small, and nothing else needs to be known first.
3. **`reader/src/ast.rs`**: the shapes a program is made of. Skim it, then
   `rove c` and `show.rs` (which prints a tree back as Rove) make it real.
4. **`reader/src/parser.rs`**: how the words become that tree. Each kind of
   statement has its own function, so read the ones you're curious about.
5. **`library/runtime/rove.c`**: the C every program runs on. Run
   `rove c examples/hello.rv` and read the end of the output next to it.
6. **`translator/src/lib.rs`**: how each kind of statement becomes C.
7. **`checker/`**, then **`settings/`**: the mistakes caught before running,
   and how each call's settings are worked out.
8. **`tools/src/`**: the `rove` command that ties it together.
9. **`library/web/rove-web.js`** and the `js` section of `rove.c`: how a
   program built with `--web` runs in a browser (see `docs/browser.md`).

To add something small, like a text method, follow one that exists from
`library/src/catalog.rs` to the runtime. `starts_with` is one line in the
catalog and one function, `rv_m_starts_with`, in `rove.c`; the checker and
translator handle every method the catalog lists. Then add a test, and run `cargo test`
and `rove test examples`.

## 1. Reader (`reader/`)

Text in, syntax tree out. The lexer turns indentation into `Indent`/`Dedent`
tokens; the parser is plain recursive descent, one method per precedence
level. Every node keeps its line and column, so later stages can point at
the exact spot. See [`reader/README.md`](../reader/README.md).

A `<` is a settings tag only when it's followed by `name:` and a value and
closes on the same line; otherwise it means "less than".

## 2. Checker (`checker/`)

Walks the whole tree before anything runs, with the same scope rules the
program will have: every block is a scope, functions can be called above
where they're written, and a function body sees every name its block makes.

It reports every mistake it is **sure** about, in the order they are in the
file. After one, it carries on with the next line, treating what it couldn't
work out as unknown, so one mistake isn't reported as several:

- a name that doesn't exist, with "did you mean" (typos and swapped letters)
- changing something made with `let`
- an unknown setting, or a choice that isn't one of the setting's choices
- the wrong number of values for a function
- type mistakes it can prove, like `"Total: " + 42`, or sorting `[1, "a"]`
- `return`, `break` and `continue` in the wrong place
- `pretend` outside a test, or for something it can't stand in for
- a result that can be `err(...)` and that nobody looks at, and a `test` with
  no `expect` (`results.rs`)

Types in Rove are optional, so the checker only knows a type when it is
certain. A `var` that gets a whole new value somewhere, a parameter, or the
result of your own function is "unknown", and is checked while the program
runs instead. Apart from failures nobody looks at, the checker never rejects a program
that would have worked. A call it can't follow (a function kept in a
dictionary, say) goes through `rv_heard` in the runtime, which stops the
program if the result is an `err(...)` being thrown away.

A value nothing uses is a note: worth a look, but the program still runs.
So is a line that would stop the program whenever it runs (`certain.rs`),
like `days[9]` for a list of two written out in the file, or a loop that goes
one past the end of its list. What a function's own lines and its other
calls say about each value it takes (`shapes.rs`) gives a note for a value
in the wrong place.

`rove check` also asks `proofs.rs` about functions with `needs` and
`promises`. It follows each way through a function with its parameters left
open, keeping what it knows as sums that are 0 or more (`a - b - 1 >= 0`),
and solves those by adding them up until a name drops out (Fourier-Motzkin,
rounded for whole numbers). A promise that can't be broken on any way is
proved; when one can, the solution is an example. For a loop it guesses facts
that stay true each time round and crosses out those that don't. Anything
else is unknown, which proves nothing and is never shown as an example.
Of a list only its length is known. A name holds which list it is, since two
names can hold the same one, and anything that could change a list without
being followed makes its length unknown again. A second look, only for examples, goes through
the first few rounds of each loop one by one. `node tests/proofs.js` makes up
functions and runs what was said about them.

It also records which function every call and `using` line refers to
(`Checked`), keyed by source position, so later stages don't repeat that.

## 3. Settings resolver (`settings/`)

For every call to a function with settings, and every `{slot}` in text, it
works out the full list of settings:

1. a tag on the call itself wins,
2. then the innermost `using` that covers the call (a `using ...:` block, or
   a `using` line, which lasts to the end of the block it's in, so the rest
   of the file when it's at the top),
3. then the function's default.

Each value remembers where it came from, so tools can explain it.

## 4. Translator (`translator/`)

Writes one C file: the runtime, then the program.

- Every value is an `RV`, a 16-byte tagged union (see the runtime).
- A top-level `let`/`var` is a C global; other variables are C locals.
- A top-level function is a C function, called directly by name.
- Another first pass (`numbers.rs`) finds the functions at the top of the
  program whose values are certain to be numbers or bools, from what every
  call hands them and every `return` gives back. Those are written as C
  functions with plain C numbers, `static int64_t fw_fib(int64_t a0)`, which
  stay in registers. One used as a value, with settings or with promises is
  written the usual way, since anything may call it.
- A field whose name is in only one type of the file and the libraries it
  uses (`likely.rs`) is read with `rv_field_likely`, which tests for that
  type and reads the field from its place. It's a guess: anything else is
  found by name, as `rv_field_get` does.
- In a loop where nothing can change a list (`looks.rs`), the lists it reads
  and rows like `a[i]` are looked up once before it, with `rv_peek` and
  `rv_view`. Those never stop the program: an index that isn't there is
  reported by the line that reads it, when it runs.
- A loop with a running total, like `total += a[i] * b[i]`, is written twice:
  once for packed lists, where a decimal total takes each number as a decimal
  without asking its kind, and once for any others ("Running totals" in
  `rove.c`).
- Lines of sums on decimals, one after another (`straight.rs`), are written
  twice too: with plain C numbers, for when every record is of the likely type
  and every number is the kind these lines need, which is asked once before
  the first line; and the usual way. `RV_QUICK=0` leaves the quick way out,
  as on a board. `node tests/straight.js` checks that both give the same.
- Functions inside functions and `fn(x) = ...` values are closures. A first
  pass (`captures.rs`) finds the variables they capture; those live in heap
  cells so every closure shares them, and each loop round gets a fresh one.
- A built-in call becomes a direct runtime call with its settings resolved
  at compile time: `sort(x) <order: high_first>` becomes
  `rv_sort(x, 1, 0, 0, rv_nothing(), RW(3, 1, 4))`. The last argument is
  where to point if it fails.
- C may evaluate arguments in any order, so anything with side effects goes
  through a temporary to keep Rove's left-to-right order.

## 5. Library and runtime (`library/`)

`catalog.rs` lists every built-in once: its parameters, what it returns,
and its settings with their kinds, choices and defaults. The checker, the
resolver, the translator and `rove settings` all read it.

`runtime/rove.c` is the C side: values, arithmetic (whole numbers stop with
an error instead of overflowing), text (UTF-8, counted in characters),
lists, closures, the built-ins, and the `Stopped:` reports. Programs run on
a thread with a 1 GB stack, so runaway recursion stops at 100,000 calls with
a clear message.

## match

The reader turns each case into a `Pattern`: `_`, a name, a value written
out, a range, a list (with `...rest`), or several joined with `|`. The
checker rejects cases that can never fit (a number case when matching
text), cases after one that fits everything, a value that is already a
case, and a name used twice. The translator tries each case with a C test
(`rv_equal`, `rv_in_range`, list length checks), binds the names, checks
the `if`, runs the body and jumps past the rest. If nothing fits, the
program stops with `rv_no_match`.

## Named sections (`reader/src/lower.rs`)

`<setup>:` is read as a `Section`. Before checking, `lower` turns each one
into a function called `<setup>` (brackets keep it apart from every other
name), with `it` as its one parameter if its code uses `it`; its last line,
if it's a value, is returned. A section without `it` also gets a call right
where it's written. `<setup>` on its own line and `data |> <setup>` are
calls. `using X <...> in <setup>` becomes a `using` line at the top of that
section. The translator gives each section an `RvSection` record: the
runtime keeps a stack of running sections, so reports say "in <setup>", and
adds up the time in each for `rove time` (`ROVE_TIME=1`).

Settings aimed at a section with `using ... in <name>` apply to the code
written inside it (they're lexical), while ", in <name>" in a report names
the section that was running (it's dynamic), even when the problem is in a
function the section called.

## Tests

`test "name":` blocks and `expect` lines are compiled into every program but
only run when `ROVE_TESTING` is set, which `rove test` does. Each test runs
where it's written. While testing, what the program prints is held back and
shown only under a failing test. A failed `expect` (a comparison shows both
sides) or a `Stopped` inside a test jumps back to the test with `longjmp`,
records the failure and lets the program go on. The program ends with a
`#rove-tests passed failed` line that `rove test` reads. `ROVE_TEST_ONLY`
picks tests by part of their name, or by the `<section>` they're in.

`pretend files.read(path):` is read as two statements: a `Pretend`, and a
function called `pretend files.read` (no program can name one like that). The
checker lists which functions a program's tests stand in for (`stand_ins`),
and the place of each in the list is its number in the runtime. The `Pretend`
puts the closure in that place of `rv_pretends`; the end of the test puts
back what was there. A function written in Rove asks when it starts whether
something stands in for it, so it doesn't matter who calls it or how; one that
comes with Rove is C, so its calls ask (`stand_ins.rs`). While a stand-in
runs, its own place is set aside, so the name means the real function there.
Only functions on the list get the question: a program whose tests pretend
nothing gets the same C as before.

`test "name" for any a, b:` is a `Test` with `params`. `promises.rs` in the
reader makes a function of it named `"name"`, with the quotes, so nothing in
a program can have the same name, and adds a `TryPromises` for it. From there
it's a function that's tried like any other with promises (below), with two
differences in the runtime (`rule`): any stop fails it, and one that can't be
tried fails too. The checker's `is_rule` lets it use `expect`.

`proofs.rs` proves one only when every way through it reaches its end:
`Way.sure` says that nothing met on a way could stop it, and `stuck` is set
where a way ends early, or where a `while` might never end. `rove test` gives
the program what was found in `ROVE_PROVED` and `ROVE_EXAMPLES`; it still
runs what's proved.

## Operators on types

`+ = plus` in a type is an `OperatorDecl`. The checker makes sure `plus` is
a function at the top of the file, and gives `a + b` no known kind when
either side is such a type. In a file that has or uses one, arithmetic on
values whose kind isn't known gives no known kind either, and `+=` can change
what a `var` holds. The C for a type then has a table, `TO_<type>`, with the
five functions or NULL. The runtime's `rv_add` and friends look at numbers
first, so ordinary arithmetic costs the same as before; only what isn't a
number reaches `rv_by_type`.

## C pointers that Rove frees

`c fn new() -> pointer <free: done>` becomes `rv_from_c_owned(new(),
CF_done)`. That makes an `RvOwned` on the heap, which the pointer value
holds, and lists it in `rv_owned_all`, which the collector doesn't look
through. After marking, `rv_free_owned` calls the function for each one that
wasn't marked. Passing such a pointer to `done` by hand goes through
`rv_c_give_up`, which empties the `RvOwned` first. `rove_memory` counts
memory outside the heap and brings the next collection forward.

## Needs and promises

`reader/src/promises.rs` runs after sections are lowered. The `needs` lines
stay at the start of their function. The `promises` lines move to a function
of their own next to it, called `mean's promises`, and every `return x` in
`mean` becomes `return mean's promises(x, marks)`. `rove-read --lowered`
shows the result. A call to a function with a `needs` line first sets
`rv_called_from`, so the report can point at the call.

For each function at the top of a file with either line, the program ends
with a call to `rv_try_promises`, which does nothing outside `rove test`.
There it works out which kinds of value each parameter takes by trying them
(numbers, lists of numbers, text, lists of text, true or false), calls the
function up to 200 times (every tenth one, later on, with lists and texts of 10
to 100 items), and makes any values that break a promise as small
as it can. The random numbers start from the same place every time, so a run
can be repeated. `checker/src/tries.rs` decides which functions may be called
this way: only those that can't reach a file, the network, input, C, or a
top-level `var`.

## Kinds of parameters

`fn add(item: text)` keeps its kind in `Param.kind` (and `maybe` for
`or nothing`). `records.rs` in the checker has one pair of functions for
fields and parameters, `kind_exists` and `wrong_kind`; `FnInfo.kinds` holds
them for each function. A kind can be a list of words, like
`plain | primary`: `kind_words` in the reader takes it apart, `known_words`
in the checker looks for text that isn't among them, and everything else
sees text. `slots` says which parameter each value of a
call is for, since values can be given by name.

In the C, the function tests each such parameter with `rv_fits_kind` as it
starts, and stops with `rv_wrong_kind`. The call tests the same values and,
only when one doesn't fit, notes where it is in `rv_called_from` for the
report. Two tests of a value's tag cost nothing that can be measured; noting
the place at every call, as a function with a `needs` line has done, made
`fib(40)` 38% slower. A value left out before one that's given by name is
`RV_UNSET` (`undefined` in JavaScript), which the default replaces.

### What dictionaries and lists hold

`dict Message:` is a `TypeDecl` with `dict` set, and the name is a kind like a
type's. The value stays a dictionary, so the translator only writes the
description (`RvType.is_dict`) and no function that makes one. `dicts.rs` in
the checker has the rest. `Said` is a kind that a value is known to have, with
the file it comes from: `Entry.said` for a name, `said_at` for a field that's
read, and `said_of` puts them together for `m`, `chat.messages[0]`, `a or else
stop(...)` and what `sort` and `filter` give back. `given_to` compares what is
given with what is said, as far as it's written out or known. A `dict` from
another file is found in `Checked.dicts`, by file and name, since `use` only
names the file next to this one.

While the program runs, `rv_fits_kind` looks for each key and at its value,
where a function is called, a record is made or a `let` with a kind runs. It
goes one level down. What's in a list is not looked at, and neither are the
keys of a dictionary inside the dictionary: a call must not cost more when a
list is longer. They are looked at when one of them is given to something that
says what it takes.

`Message.from(value)` is the other way: it looks at everything, once. The
checker records it as `Callee::From`, and `rv_make_fit` in the runtime makes a
new dictionary with the listed keys, and stops at the first part that doesn't
fit. For a `type` it calls the same `make_` function as `Order(...)` does, so
defaults work the same (`RvType.make` and `.defaults`). Only there does it
matter what a list holds, so only fields and keys have it in their description
(`RvFieldKind.of`), and parameters don't.

## Running soon after an edit

Every program starts with the runtime, about 7,800 lines of C. `rove build`
compiles the two together. `rove run` and `rove test` don't: the first time,
`tools/src/pieces.rs` splits the runtime into four files, compiled at the
same time to `runtime-1.o` to `runtime-4.o`, and a header with the types, macros and short inline functions,
which the C compiler reads ahead of time. Both stay in a `runtime-...` folder
in the cache ($ROVE_CACHE, or `rove-cache-<user>` in the temporary folder).
If a C compiler can't use them, the program is compiled whole. Programs with
C++ always are.

The split goes by how `rove.c` is laid out: top-level lines start at the
edge, and a function or struct ends with a `}` there. A test in `pieces.rs`
fails if that stops being true.

Each file and package of a program is kept too, as an object of its own
(`file-....o`, made by `tools/src/files.rs`), and several are compiled at
once. In the C, everything one file does comes after a mark,
`/* rove-file: harbor__ */`. A file is compiled with a header for each file
it uses, so changing the inside of a function compiles only that file again.
Two files that use the same C header are compiled as one, because the header
can keep something in a variable and there would be two of it. `rove build`
does the same for a big program (`BIG` in `pieces.rs`), with `-O2`.

For `rove run` and `rove test`, a file with more than about 1,000 lines of C
(`LONG` in `files.rs`) is compiled in parts, at the same time. A part ends at
a function, and where depends only on what comes before, so changing something
near the end of a file leaves its first parts as they were. If parts can't be
joined, the program is compiled whole, and an `apart-....whole` file in the
cache says so: if one turns up for an ordinary program, something is wrong.
`rove build` keeps files whole, as the C compiler makes quicker programs when
it sees all of one.

## Calling C

`use c "h.h" <link: lib>` and `c fn name(p: type) -> type` are read into
`StmtKind::UseC` and `StmtKind::CFunction`. The checker defines each `c fn`
as `MadeWith::CFn` (so it can only be called, never used as a value),
records it in `Checked.c_functions`, and checks calls: the exact number of
values and sure kind mistakes (an `int` needs a number). Calls resolve to
`Callee::C`.

The translator writes each file's `#include` lines and `/* rove-link: lib */`
marks at the top of the C program. A file with no header gets a
declaration for each `c fn` under its own name, `rv_c_fn_<name>`, joined to
the real symbol with `RV_C_SYMBOL` (an `__asm__` label), so it can't clash
with the declarations in the C headers the runtime includes. A call becomes
`rv_from_c_<kind>(name(rv_c_<type>(value, "p in name", where), ...))`: the
`rv_c_*` helpers in the runtime check the value and its range, and
`rv_from_c_*` turn the result back (text is copied; NULL becomes nothing).
A C pointer is `RV_POINTER`. `tools/src/compile.rs` reads the link marks,
and adds `-I` for the folder of every file that has a `use c` line.

## type

`type Player:` lists fields, each with an optional kind (`number`, `text`,
`bool`, `list`, `function`, `any`, or another type) and default. The checker
knows the fields of every type in the file (`Checked.types`) and of types
from libraries (`imported_types`); it checks `Player(...)` calls (named or in
order, nothing missing or given twice, sure kinds), field names on values it
knows are Players, and `Player(name: n)` cases in a match. A value whose type
it can't pin down may use any field some visible type has.

At run time a record is `RV_RECORD`: a pointer to its `RvType` (name, field
names, kinds) and its field values. `make_<type>` fills in defaults (worked
out fresh each time, so every Player gets its own list) and checks kinds.
`let` locks records like lists, and `let` / `var` copies follow the same rules.

## The standard library

Two layers. Built-in libraries (`math`, `files`, `time`, `random`, `system`)
are C functions in the runtime, listed in `library/src/catalog.rs`; a call
`files.read(p)` becomes `rv_files_read(p, where)`, and the same function as
a value is `rvb_files_read`. On top of them, `process`, `cli` and `compare`
are written in Rove, in `library/std/`, and built into the `rove` command
with `include_str!` (`STANDARD_LIBRARY`). The loader treats them like any
library file, named like `cli.rv (standard library)` in reports. A file of
your own with the same name is an error, so it's always clear which one is
meant.

`system.run` and `system.run_all` are the one tricky piece of C. Each
program is an `RvJob`: it forks, connects the program's input, output and
errors to three pipes, and one `poll` loop watches every running job's
pipes, so a program that prints a lot can't get stuck waiting for us and
several can run at once. A close-on-exec pipe tells us if the program (or
its folder) couldn't be reached at all. `wait4` gives the time and peak
memory. When a time limit runs out, `/proc/PID/stat` and
`/proc/PID/syscall` for every process in the job's group tell whether it
was reading its input, running, or waiting; `FIONREAD` on our copy of the
input pipe tells how much input it took. Options and results are
dictionaries.

## Libraries (`tools/src/load.rs`)

`use NAME` is resolved before checking. A built-in library (`math`, listed
in `catalog.rs` under `MODULES`) needs no file. Otherwise the loader finds
`NAME.rv`: next to the file that uses it, then in `rove_packages/NAME/` in
that folder or any folder above, then inside the package's own folder (so a
package's examples can use it), then in `$ROVE_PATH`.

Libraries are told apart by their full path, so two folders can each have
a `helper.rv`. A file next to a program with the name of a built-in library
(`math.rv`) is an error rather than a silent choice. `use` lines go before
any other code.

Each library is read, checked and resolved on its own, after the libraries
it uses; a circle of libraries is an error. The checker sees a library only
through its interface (`checker::interface`): its top-level functions, with
their parameters and settings, and its top-level values. A call like
`robot_sim.follow(...)` is recorded as `Callee::Module { unit, name }`.

The translator gets every file as a `Unit` and writes one C program. Each
library's C names start with its own tag (`robot__`), so names never clash;
each file's top-level code becomes `start_<tag>()`, and `rove_main` calls
them libraries first. Errors at run time name the right file.

`rove add` (`tools/src/add.rs`) copies a package into `./rove_packages/`:
one of Rove's, from the `packages` folder, or one in a folder given by path.

## Errors

Mistakes found before running start with `Error:`; ones hit while running
start with `Stopped:`. Both point at the line and column, and most suggest a
fix. Because the checker runs first, a typo on line 50 is reported before
lines 1 to 49 run.

## Choices worth knowing

- `let` locks the list too: `let xs = [1]` then `xs.add(2)` or `xs[0] = 5`
  is an error before running. The checker catches the direct cases; at run
  time a locked list (`RvList.locked`, set by `rv_lock`, lists inside too)
  stops any change made through another name. `let copy = xs` takes a
  locked copy (`rv_snapshot`), so a `var` list stays changeable, and
  `var ys = xs` of a let list takes a copy that can change (`rv_unlocked`).
- `sort(xs)` sorts in place and gives the list back. On a let list it gives
  back a sorted copy and leaves the original alone; `sort(xs)` on its own
  line, on a let list, is an error, because it would do nothing.
- `xs[-1]` is the last item, `xs[-2]` the one before, and so on.
- A list that grows past 32 items (`RV_PACK_FROM`) and holds only whole
  numbers, only decimals or only true/false is packed: it keeps the bare
  numbers, and `RvList.packed` says which kind. The first item of another
  kind turns it back into an ordinary list for good. In the runtime, read
  an item with `rv_item(list, i)`, change one with `rv_put(list, i, v)`,
  copy with `rv_list_part`, and use `rv_items(list)` only when the code
  needs a real array of `RV`s, because it unpacks the list.
- `sort` is stable unless you say `<stable: no>`. `<method: radix>` works on
  whole numbers, decimals and text.
- Memory is cleaned up automatically by a conservative garbage collector
  (the design's `memory: auto`). The program
  waits while it looks. A program compiled with `-DRV_BESIDE`, on 64-bit
  Linux, doesn't: with 48 MB or more in use, a copy of the process (`clone`,
  so the pages are shared until they change) marks what's in use while the
  program goes on, and the program then sweeps a page at a time
  (`rv_shot_...` in `rove.c`). That's new, and not the default yet.
  `tests/collector_check.sh` checks that nothing in use is swept. The `owned` and `manual` choices
  are still to come.

## Adding a built-in

1. Describe it in `library/src/catalog.rs`.
2. Write `rv_NAME` (and `rvb_NAME`, for using it as a value) in
   `library/runtime/rove.c`.
3. Add its call to `builtin_call` in `translator/src/lib.rs`.
4. Add an example with its `.out` in `examples/`.

### Fields

`body.x` is written as `rv_field_get(body, "x", ...)`, and `body.x = 1` as
`rv_field_set`. Each place in the program has an `RvSpot` that remembers the
type it last met and the field's position in it. The same type again needs
one comparison. Another type, or a dictionary, goes through `rv_get_field`,
which looks for the name. On a board there are no spots, since each takes 16
bytes of memory.

Reports that hold their text in an array (`rv_too_deep`, `rv_not_made_yet`)
stay in functions of their own. Written inside `rv_enter`, that array took
room on the stack in every Rove call.

### The lines of a file

`for line in files.lines(path)` is written with `rv_lines_open`,
`rv_lines_next` and `rv_lines_close` instead of a list. Only a loop straight
over that call is: `files.lines(path).slice(1)` still makes the list. The
lines are those of the file when the loop began: `rv_lines_before_writing`
takes in the rest before this program writes over the same file. A file of up
to 1 MB is read at once. The C compiler's `cleanup` closes the file when the
loop is left, and `attempt(...)` closes the ones a stop jumped out of.

### Tasks

The reader turns `spawn f(x)` into a call of the built-in `spawn` with a
function that has no name and makes the call, `await t` into a call of
`await`, and `await first(ts)` into one of `await first`, a name no program
can write. The rest of the compiler sees ordinary calls. A function that has
a `spawn` in it (`starts_tasks` in the checker) gets `rv_task_mark()` at its
start and `rv_tasks_end()` everywhere it leaves.

In C each task has a thread, but only the one that has the turn runs Rove
code, so nothing else in `rove.c` needs a lock. The turn is handed on in
`rv_turn_away` and taken back in `rv_turn_back`; between the two, nothing may
touch a Rove value or a global. **Code in the runtime that waits for something
outside the program goes through `rv_wait_time`, `rv_wait_poll` or that
pair**, or every other task stands still. After a wait, another task may have
changed or moved anything: look `rv_net_lines[fd]` up again. What belongs to
one task (its stack for the collector, depth, open `attempt`s, sections,
stand-ins) is put away and brought back in `rv_runner_leaves` and
`rv_runner_returns`; add new state of that kind there.

A thread whose task is done waits a while for the next one (`rv_idle`), and
one that waits for the turn looks for a moment before it sleeps: together
that brings a task from 42 to under 2 millionths of a second.

A cancelled task ends where it would get the turn back, by jumping to
`rv_task_run`. What it opened is closed by `rv_net_drop_task` and
`rv_jobs_drop_task`. `rove.js`, WebAssembly and boards run a task from start
to end where it's spawned.

### Lists of numbers

From 32 items on, a list of only whole numbers, only decimals or only
true/false is packed: 8 bytes or 1 for each item instead of 16. A list with
both kinds of number is packed as `RV_NUMBERS`: a whole number of up to 48
bits is put inside a "not a number" decimal (`rv_number_pack`). Only
`rv_item` and `rv_put` know how items are kept. `sort` without settings
sorts a packed list of one kind with a radix sort, in `rv_sort_packed`.
