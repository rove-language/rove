# Changelog

Every release of Rove is listed here, newest first. Versions follow
[semantic versioning](https://semver.org): until 1.0, a `0.x` release may
change the language.

## [Unreleased]

## [0.8.0] - 2027-01-02

### Added
- **`rove check` follows what functions give back.** What each function gives back
  is worked out from its own lines, so adding 1 to a function that gives text, a
  field that the record it gives back doesn't have, and a function with the wrong number
  of values handed on to `map` are mistakes before anything runs. A call that can
  give back nothing, used at once as if it couldn't, gets a note.
- **`system.is_testing()`**: true while `rove test` runs a program for its tests.
- **`rove cheats answers.jsonl python3 score.py`** tries known cheats on a grader
  you already have, in any language: answers that are right and wrong at once, every
  number, code to run, odd files. It says which ones got a high score. Nothing to
  install but Rove; it's the grade package's `cheats.rv`.
- **`rove check` says what it can't prove.** A function whose promises it can't
  prove or show to break is named, instead of only "No mistakes found", and is in
  `"unproved"` with `--json`.
- **`harbor.choices(request, "topping")`**: every value of a field sent several
  times, like boxes to tick. `request.form` has only the last one.
- **`rove guide`** shows one part of the guide for AI tools, like `rove guide tasks`.
  The `AGENTS.md` that `rove new` writes is now one short page, with the rest a
  command away.
- **Packages in groups.** `rove add` lists them by what you're making: web, data,
  business, AI, games, automation or robots. The docs have the same groups, and
  [`packages/README.md`](packages/README.md) says where a new one goes. No package
  moved or changed its name.
- **Games: the [`game`](packages/game) package.** 3D games from one file, for
  the browser and as an app. Roads, land, houses, trees, people, cars, sky, sea,
  weather, sound and touch controls are one line each, and so is physics: crates
  tumble, stack and break into planks, cars ride on springs and jump ramps, things float, hang on
  ropes and blow up. Tests play the game with no screen. `rove add game`, and
  [examples/smash.rv](packages/game/examples/smash.rv) is a whole game in about 50 lines.
- **Better pictures in `game`.** Rain and wet streets that mirror what's above them
  (`sky(22) <rain: 0.6>`), light that bounces, lamps that glow in fog, clouds with
  depth, rooms behind windows, eight new looks (marble, rust, chrome, ice, lava…)
  and a film camera (`lens`). Slower computers leave out the costly parts by themselves.
- **Cities in `game`.** `game.city(3, 3)` is streets with lights, shops, towers and a
  park to drive round. `game.neon("OPEN")` bends words out of glass tubes, and a
  house can have a shop: `<shop: "RAMEN">`. `route` shares its work, so twenty
  cars after the same goal cost as much as one. Cars that hang on an edge get free.
- **`rove settings` knows packages.** `rove settings game` lists a package's functions,
  `rove settings game.walk` explains one with all its settings, and
  `rove settings game.camera` finds what's about a word. No need to read its source, or
  to add the package first.
- **`game` without a graphics card.** In such a browser it draws plainer pictures from
  the start, about six times as many a second as before.
- **Evenings and hunters in `game`.** A low sun lights the clouds and the land in
  gold, and `sky(17.3) <west: 0.2>` says where it goes down. `game.hunt(wolf, hero, dt)`
  is an enemy that wanders, chases and gives up; `game.creature("wolf")` is a wolf.
  `follow(hero) <style: fixed>` is a camera that never turns and sees through what
  stands before the hero. `add(crate, x, z) <slides: yes>` can be pushed dead straight,
  and `walk(hero, dt) <swim: no>` keeps out of the sea. Apps can write ♥ and ★. A slow computer gets lighter
  pictures within seconds, and the game keeps its own speed there.
- **More physics in `game`.** Hinges, sliders and ball joints with motors, ends and a
  breaking force (`joint`), springs, platforms that carry people and things
  (`held: yes`), people who go limp when hit and get up again, and `ray`.
  [examples/night.rv](packages/game/examples/night.rv) is a city to smash up with the police
  after you, and [plays in the browser](https://rove.conorg.live/midnight).
- **Models and sounds from files in `game`.** `game.model("fox.glb") <tall: 0.9>`
  reads a 3D model as Blender saves it, with its pictures, bones and movements.
  Standing, walking and running play by themselves as it moves, `game.act` plays
  the others, and `game.sound_file` and `game.music` play sound files.
- **Whole levels from Blender in `game`.** `game.scene("level.glb", ["coin", "door"])`
  puts a scene there as it was laid out, with its lights, and gives everything in it by
  name. Custom properties come along, and what's solid is as it looks, arches and hills too.
- **`rove build --web` takes along the models, sounds and pictures a program names**, and
  `rove web` reloads the page when another tool saves one.
- **Rove inside Godot: the [`godot`](packages/godot) package and `rove build --godot`.**
  Keep the editor, the scenes and the rest of your project, and write the code in
  Rove: `godot.node("Coin", "Area3D", ready: ready, frame: frame)` is a kind of node in
  Godot's list, with its settings in the inspector, signals, and functions that
  GDScript can call. The editor loads a new build by itself. Mistakes say which
  name you meant, and are shown with their file and line. Godot 4.4 or newer.
- **Block worlds in `game`.** `game.blocks(10)` is a world of blocks with hills,
  woods, lakes and caves that goes on as far as you walk, and `game.mine` gives
  the player hands to dig and build with. Torches light caves, water runs into
  what you dig, and explosions leave holes. [examples/blocks.rv](packages/game/examples/blocks.rv)
  is a whole game with it in under a hundred lines: tools to make,
  animals, things that hunt in the dark, goals and an ending, from
  `game.craft`, `game.wild`, `game.goals`, `game.nature` and `game.remember`.
- **`rove check --fix` writes what was meant.** Code written from memory of
  Python or JavaScript has the same mistakes again and again: `None`, `elif`,
  `len(x)`, `x in xs`, `[f(x) for x in xs]`, `'text'`, `a && b`, `x => x + 1`.
  Rove now puts about 60 of them right by itself, and shows the lines it changed.
  What could mean two things is told, and left to you. `number(t) or else 0`
  becomes `attempt(fn() = number(t)) or else 0`.
- **`system.run` and `process.run` take `"most_output"`**, in megabytes: a program
  that prints more is stopped, and `output_cut` says so.
- **Messages that say what was meant** for `&`, `"x".join(list)`, `return a, b`, a
  dictionary given to `files.write`, a function inside a type and `Optional[...]`.
  `rove build` and `rove test` refuse options they don't know.
- **`rove check` finds more**: `attempt(number(x))`, which hands over a number
  instead of a function to run, and a `match` case like `circle =>` where the
  word `"circle"` was meant.
- **`rove settings` explains more, and several things at once.** `rove settings
  number split math.floor` says how to call each, what it gives back and when it
  stops. It had nothing to say about `number`, and didn't know actions.
- **[`benchmarks/loop`](benchmarks/loop)** times changing a line, checking and
  testing in Rove, Rust, Go, Python and TypeScript.
- **`rove check` tells every mistake in how a program is written at once**, not only the
  first one.
- **More is noticed before running**: comparing text with a number (`guess == 7`, which
  is never true), adding text to a `list of number`, a `using` whose setting means
  something else where a call is, and a function with `using` settings that's handed to
  `map`. `del`, `global`, `with`, `from ... import` and `sorted` say what to write.
- **evals**: `<price: "4 20 0.4 5">` also has the prices of tokens read from a cache and
  written to it.
- `http.waits_to_send` and `http.GO_AHEAD`, for a server whose visitors ask before they
  send something big. `harbor` and `http.read_request` answer them by themselves.

### Changed
- **Reading text letter by letter, `min([a, b, c])` and lists kept with `let` are faster.**
  Edit distance between two words takes a third of the time it did.
- **`data.csv` reads a big file three times as fast.** Only a column that holds codes,
  like zip codes with a 0 in front, stays text; the others are looked at one by one.
- **The first run of a program with a big package that uses C is much quicker.** Such a
  package is compiled in parts, as many at once as the computer has processors: a first
  run with `game` took 43 seconds on four, and takes 16. `rove build` went from 54 to 17.
- **The guide for AI tools is shorter.** `AGENTS.md`, which `rove new` writes,
  starts with the language alone, and `rove add page` puts page's part in it.
  It asks for promises and tests for any values first, and has the settings that
  were looked up most. For a package without a part, it says which page to read.
- **`rove test` is much quicker in a real project, and says less.** Packages in
  `rove_packages` are tested by the people who make them, so they're left out
  unless you name one. In a folder, a file whose tests all pass takes one line,
  and one with a failure shows only what failed; `--all`, or naming the file,
  shows every test. Each file is read and built once instead of three times.
- **A long file is built in parts, at the same time**, by `rove run` and
  `rove test`.
- **A mistake made in several places is told once**, with the lines of the
  others, instead of with the same words each time. `--json` has them in `also`.
- **`rove check` takes about a third of the time it did on a whole project.**
- The docs and the book say which patterns can hang a browser, like
  `([a-z]+)*`, and what to write instead.
- **secrets** (and so login): inside a `test` block, new passwords get a light
  hash. Everywhere else they get the full one, as before.
- **Number work in the browser is about 5 times faster.** Lines that only do
  sums become plain JavaScript numbers, with a quick check in front that keeps
  Rove's answers and messages the same.

### Breaking
Most of these gave a wrong answer without a word, or a different one in C and
in JavaScript.
- **`rove test` does nothing for real outside your tests.** It runs a file's other lines
  too, so testing a file could send its invoice or start its server. A line outside a
  test that writes, moves or deletes a file, runs a program or opens a connection now
  stops the run and says so. Put it under `if not system.is_testing():`.
- **`rove check` fails on what's sure to go wrong.** A line that can only stop the
  program (`days[2]` in a list of 2, text given to a function that does sums with
  it), a promise that can be broken and a test for any values that can fail were
  notes, above "No mistakes found". They're mistakes now: it ends with 1 and
  `--json` says `"ok": false`. `rove run` and `rove build` still take such a
  program. For a line that should stop, write `attempt(fn() = days[2])`.
- **Patterns follow the same rules everywhere.** `.` stops at the end of a line,
  `a|b` takes the first choice that fits, `\x7f` and `\f` work, and a backslash
  before a letter without a meaning is refused instead of ignored.
- **A whole number too big to keep exactly stops the program**, in `json.parse`
  and `number(...)`. It was rounded, so two ids could become one. Ask for it as text.
- **A whole number and a decimal are compared exactly**, also past 2^53, in `==`,
  `sort` and dictionary keys, and `round` leaves whole numbers as they are.
- **Output that can't be written ends the program with exit code 1**, like when
  the disk is full.
- **http**: an answer that broke off, or took longer than `<seconds>` in all, is an
  `err` instead of half a page. An address with a space or a new line is refused.
- **Failures in a list are heard**: `await map(jobs, ...)` and `map(rows, save)` on a
  line of their own stop if one of them failed.
- **Promises hold when `?` hands back `nothing`**, and are checked after the tasks
  the function started have ended.
- `files.list(...) <deep: yes>` doesn't follow links that lead back to a folder it's in.
- **rove_grade.py** refuses a dataset column called `answer`, which the completion
  replaced: rename it. **evals** refuses `<at_once: 0>` and `<tries: 0>`.
- **A test whose `expect` lines never ran fails**, as in a loop over an empty list: it
  tested nothing. So does `rove test` when no test has the name it was given, and a
  program that leaves before its tests under `--js`.
- **`sort(xs)` and `random.shuffle(xs)` on a line of their own stop for a `let` list**
  that reached them through a function. They did nothing there, without a word.
- **`a == b == c` is refused**, like `a < b < c`: it compared `true` with `c`. Write
  `a == b and b == c`.
- `b = xs`, and a record made straight into a `var`, can change even if `xs` was made
  with `let`: it's a copy then, as with `var b = xs`.
- `take(xs, 1.5)` stops, `settings.n = 2` inside a function is a mistake (it crashed the
  compiler), and a `dict` can't have a key called `length`, which was read as how many keys it has.
- Text with a zero character in it isn't cut off there when it's given to the system or
  to C: the program stops. `"a.txt\u{0}.png"` wrote to `a.txt`. A C function that's told
  the text's size, in a value named `size` or `length` after it, still gets all of it.
- `math.floor` and `math.ceil` give a whole number up to 9 quintillion, not only to 9
  quadrillion.
- `rove build` doesn't overwrite an `index.html` that isn't its own.
- **harbor**: `harbor.folder` leaves out files and folders whose names start with a dot,
  like `.env` (but for `.well-known`).

### Fixed
- **A sum or text of more than about 250 parts didn't build on a Mac**, or anywhere
  with clang as the C compiler: "bracket nesting level exceeded".
- A value held in one processor register alone could be taken for garbage, on 64-bit Intel
  and AMD processors. A new check, `tests/collector_check.sh`, found it.
- **A `harbor` server could stop answering forms for good** when several arrived at
  once and a visitor hung up meanwhile. `net.ready` no longer stops when another
  task closes one of its connections.
- **`.upper()` and `.lower()` lost letters** beside a byte that isn't UTF-8, like the
  é in a file from an old Windows program.
- **Tasks that lost a race end.** `await first(...)` left the thread and connection
  of each loser behind, and a long-running server ran out.
- **Going through a text by position** takes as long as the text, not its length
  times itself, and turning decimals into text is several times quicker.
- **http** puts joined pieces together, keeps bytes that aren't text whole, and
  sends the port in `Host`.
- **Proofs**: `rove check` no longer calls a promise proved that `?` or `nothing` can
  break, and no longer warns about writing a new key.
- A pipeline step can be used above where it's written, and can use itself; `if`
  works after any pattern in `match`; settings are worked out after the values.
- `files.move` works from one disk to another, and a program started with its
  output closed no longer prints into its own files.
- **Nothing is left running.** A program that's ended with Ctrl-C or `kill` takes
  the programs it's waiting for along, and `kill` on `rove run` ends the program.
- **clockwork**: a job's limit ends the programs it waits for too. A full disk or a
  clock that's set back no longer stops the jobs, and a day that starts at 1:00,
  like in Cairo in April, isn't skipped.
- **data** keeps small numbers, like 0.0000006, instead of making them 0.
  `data.power` takes powers below 0, two columns never get the same name in
  `combine` and `group`, and a row of empty values in a tab-separated file stays.
- **money** takes large amounts times long decimals, like a third of ₹10 crore.
- **tensor**: totals, means and gradients over many thousands of numbers are added up in
  64 bits (the mean of 20 million ones along a dimension was 0.84), and `relu`
  keeps what isn't a number.
- **llm.write** reads a long start whole. It used only the last half of what a
  Llama or Qwen model can remember.
- **A big table written in a program compiles in seconds**: 4,000 rows took 34 s and
  now take 3.
- With many `rove`s at work at once, a program that was just built could be cleaned
  away before it started.
- `cli.table` shows `nothing` and `true`, `process.shown` puts quotes around what needs
  them, and an empty WebSocket message no longer hangs up.
- `random.number(low, high)` never gives `high`, for big numbers too.
- **cellar**: changes that tasks make at the same time no longer undo each
  other: each `cellar.together` has its turn. Text keeps its zero bytes.
- **grade**: `grade.run` sees links however they're named, stops a program that prints
  without end, and big numbers no longer stop `grade.close`. `grade.prove` accepts
  right graders that also read a file of working. A `print` left in a scorer isn't
  taken for a score. Half an emoji in an answer no longer hangs training.
- **evals**: answers of one server aren't used for another, and a program's answers
  are saved one by one, so a long run that's cut short loses nothing.
- **evals** no longer waits forever after a busy or failing server when curl is
  8.18, which Ubuntu 26.04 has. It now goes back for missing answers up to 5
  times instead of 3.
- **Patterns can't hang.** One like `(a+)+` on a text that almost fits took time that
  doubled with each letter in JavaScript, and could in C. Both now take time in step
  with the text's length.
- **Mathematics gives the same last digit everywhere**: `math.sin`, `exp`, `pow`, `log`
  and the others are Rove's own now, the same in C, in JavaScript and on every computer.
- `xs += [x]` in a loop no longer copies the list each time, and taking the oldest key out of
  a big dictionary is quick.
- **`rove build app.rv` leaves your `app.c` alone.** It wrote over it and then deleted it.
  `-o` with the program's own file is refused.
- `rove check` no longer runs out of memory on `best = if x > best: x else: best`.
- **Proofs**: a promise isn't called proved when a kind (`let t: text = v`), a list that
  can't change, or a record's field could stop the program.
- A record's field that has the name of an action, like `get` or `add`, can be called with any
  number of values.
- `-9223372036854775808` can be written, and a setting's choice can be picked with `if`.
- `using text <digits: 2>` leaves text in slots as it is, where it stopped the program.
- `rove check --fix`: a name set in a function inside a function stays its own, as in
  Python; `x = 5` then `x = 6` gets one `var`; `a if x else b if y else c` comes out right;
  and `{name!r}`, `max(xs, key=len)` and names first set inside an `if` are left to you.
- A function that calls itself without end is named, not a small one it calls. In
  JavaScript it stops in seconds, and running out of memory is told.
- Killing `rove run` ends its program too, also with `kill -9` on Linux.
- Files whose names aren't text can be read, copied and deleted in JavaScript.
- A failed `expect` shows all the digits when two numbers look the same, "skipped" says what
  stopped, and sorting `true` and `false` says that they have no order.
- `json.parse` reads text that starts with a byte order mark.
- **harbor**: pages no longer wait for a whole line of slow requests that change
  something, only for the one that's going on. A socket message that isn't text closes
  that visitor's socket, and nobody else's.
- **data.rolling** takes the same time whatever the size, and no longer loses digits.

## [0.7.0] - 2026-12-31

### Added
- **Rove's packages come with the installer.** They're in this repository now,
  in [`packages/`](packages), and `rove add harbor` copies one into your
  project without a network. Have Rove already? Run the installer again to get
  them.
- **The Rove Book and the docs are in this repository**, in [`book/`](book) and
  [`docs/`](docs/index.md).
- **A skill that teaches coding agents Rove**, in `skills/rove`:
  `npx skills add rove-language/rove` adds it to a project. It has what to
  write instead of Python's or JavaScript's way, the mistakes `rove check`
  can't see, and examples that `rove test skills` runs.
- **Tests for any values, proved when they can be.** Say what should be true
  whatever the values are, and leave picking them to Rove:

  ```rove
  fn bigger(a, b) = if a > b: a else: b

  test "the order doesn't matter" for any a, b:
      expect bigger(a, b) == bigger(b, a)
  ```

  `rove check` tries to prove such a test for every whole number, and shows
  numbers that make it fail when there are any. `rove test` says `(proved)`,
  tries those numbers, or tries the test 200 times with whole numbers, text,
  true or false, and lists of numbers or text, and shows the smallest values
  it fails for. `needs b > 0` at its start leaves values out, and
  `for any words: text` says what kind they are. A test is only proved when
  nothing in it can stop, or keep going forever, either. See
  `examples/for_any.rv`.
- **Doing several things at once: `spawn` and `await`.** `spawn` starts a call
  as a task and goes on, and `await` waits for its answer:

  ```rove
  use http

  let one = spawn http.get("https://example.com")
  let two = spawn http.get("https://example.org")
  print((await one)?.status, (await two)?.status)
  ```

  That takes as long as the slower page, not as long as both. `await tasks`
  waits for a whole list, and `await first(tasks)` takes the first one that's
  done and cancels the rest. A function waits for the tasks it started before
  it ends, and a task that fails is never missed. Waiting happens at the same
  time, for a website, a program or `time.sleep`; working things out doesn't,
  so two tasks can't change a list at the same moment. In JavaScript, in the
  browser and on boards its tasks run one after another: the answers are the
  same, except that `await first` always gives the first one in the list. See `examples/tasks.rv`.
- **One file for the computer and the browser, even when it calls C.**
  `use c "draw.h" <link: m, web: "draw.js">` calls the C on a computer, and
  in a page the plain JavaScript functions with the same names in `draw.js`.
  A function that `draw.js` lacks is a mistake when the page is built. See
  `examples/calling_c_and_js`.
- **`pretend`: tests without the real file, clock or network.** Inside a
  test, a function does something else until the test ends, wherever it's
  called from. The code being tested stays as it is:

  ```rove
  use files

  fn page_size() = number(files.read("page_size.txt").trim())

  test "the page size comes from a file":
      pretend files.read(path) = "50\n"
      expect page_size() == 50
  ```

  It works for functions of libraries and packages, for your own, and for
  `input`. `stop("no such file")` in a stand-in is how it fails, and inside
  it the name means the real function.

### Changed
- **`harbor` answers other visitors while a route waits.** A page that asks a
  website, runs a program or sleeps no longer holds up the rest. Routes that
  change something (every method but GET) still take turns, so two people
  can't buy the last ticket; `serve(app) <changes: together>` lets them
  overlap too. Run `rove add harbor --update` to get it in a project.
- **`rove test` uses what `rove check` proves.** A function whose promises are
  proved is marked `(proved)`, and numbers that break one are tried first, so
  a mistake for one number in a million is found by `rove test` too.
- **`rove test` also tries long lists and texts** on functions that promise
  something, up to 100 items, so `promises result.length <= 10` is seen to
  break too. What it finds is still shown as short as it can be. The
  longest it tried before was 8.
- **`rove test` builds the programs of a folder side by side**, so a first run
  over many files takes less than half as long on four cores. The tests still
  run one after another.
- **Lines of sums on decimals are faster**, like
  `let far = dx * dx + dy * dy` followed by `body.vx -= dx * pull`, with the
  fields of records or without. A program that moves planets around takes
  about a third less time when it's built, and less than half with
  `rove run`. The answers are the same to the last digit.

### Fixed
- **On a Mac, one visitor who stops reading no longer freezes a server.** It
  waited for that visitor before it did anything for the others.

## [0.6.0] - 2026-12-29

### Breaking
- **Two kinds of patterns are refused because they meant different things in
  programs and in the browser.** `.*?` asks some languages for as little text
  as possible, but a Rove program took as much as possible without saying so.
  Use something narrower, like `[^"]*` for the text up to the next `"`. And a
  `)` with no `(` before it has to be written `[)]`.
- **Giving something made with `let` to a function that always changes it is
  a mistake before running.** It stopped the program before, on a line far
  from the `let`. Make it with `var`:

  ```rove
  let me = Me(request, "Ana")   # before: stopped inside greet
  var me = Me(request, "Ana")   # now
  greet(me)                     # greet sets a cookie on me.request
  ```

  When the function only sometimes changes it, `rove check` shows a note and
  the program runs as before.
- **`nan` isn't less than, more than or equal to anything**, as in other
  languages. `nan <= 1` and `nan >= 1` were true, a `match` range like
  `1...5` took it, and a list with it in could stay unsorted. Now those are
  false, `max` and `min` of such a list give `nan`, and a sort puts it at the
  end, after infinity.

### Added
- **`rove check` shows when `xs[i]` can miss**, in a function that says what
  it `needs` or `promises`, with the values that do it:
  `there's no item at xs[i + 1] when xs has 1 item and i is 0`. When the
  `needs` lines rule that out, it says nothing.
- **It shows examples from inside loops too**, by going through the first few
  rounds one by one: `total doesn't keep this promise when n is 4: it gives
  back 10`.
- **`rove check` proves promises about how long lists are**, whatever lists a
  function is given: that a page never holds more than was asked for, that
  nothing is lost or added, or that a place is inside the list. It knows that
  two names can hold the same list. When a promise can break, it shows when:
  `when xs has 0 items`.
- **`rove check` proves promises about divisions that are rounded**, with
  `math.floor(a / b)` and `math.ceil(a / b)`: how many pages a list needs, the
  middle of two numbers, or a percentage that can't go past 100.
- **Editors show what `rove check` notes, while you type**: a line that's sure
  to stop the program, a value that may be nothing, a promise that isn't kept.
  They come as warnings, beside the mistakes that were there before. Hovering
  over a function shows what it needs and promises, and says when that's
  certain to hold.
- **`rove check` proves promises.** For functions on whole numbers it follows
  every way through, and says which ones keep their promises whatever they're
  given. For the others it shows the exact values that go wrong, even one in
  millions, before anything runs:

  ```
  Note: bonus doesn't keep this promise when points is 4096: it gives back -1.

  larger keeps its promises, whatever whole numbers it's given.
  ```

  It also shows when a call can break what the called function `needs`. It's
  only ever about whole numbers and the length of lists, and says nothing when
  it isn't sure.
- **`server fn`** marks a function that only a server runs:
  `server fn save(note):`. In a program it's a function like any other. A
  page built with `--web` or `--wasm` gets nothing of it, nor of what only
  the server's functions use, like a password or an open database, so the
  page and the server can `use` the same file. A page whose own code calls
  one is a mistake before it's built. (Calling one from a page is planned.)
- **A function can say what kind of value it takes.**
  `fn add(item: text, price: number)`: a call that gives something else is a
  mistake before running when Rove can tell, and otherwise the program stops
  at that call. `rove check` uses it in every file, so more values in the
  wrong place are found. A function that says nothing works as before, and
  saying it doesn't make a program slower. A type from a library is written
  `geo.Point`.
- **`or nothing`** after a kind, for a value that has to be given but may be
  missing: `fn greet(name: text or nothing)`. It works for a type's fields
  too. A default of `nothing` now means the same, so a field written
  `note: text = nothing` can hold text later.
- **Functions take values by name**, as types do:
  `add(price: 3, item: "tea")`, in any order. What's left out has its
  default.
- **A second name for a function is checked like the function.** After
  `let part = look.part`, `rove check` knows what `part(...)` takes and
  whether it can fail, and `part` takes a settings tag and values by name.
- **`rove add evals`**: a new package that asks a model many questions, saves
  every answer as it arrives, and gives no score when some are missing.
- **`rove add talk`**: a new package for asking AI models, with answers word by
  word, pictures, and functions of yours a model may call.
- **`rove add photo`**: a new package for smaller copies of pictures, the
  right way up and without where they were taken.
- **A program can hear another program, or another website, while it does
  other things.** `net.run(command, options)` starts a program and gives a
  connection to it, for `net.ready` and `net.receive`; `net.outcome` says how
  it ended, and `net.close` stops it. `http.start` asks a server for something
  without waiting, and `http.more` gives the answer piece by piece as it's
  written. harbor uses them so that a server waiting for another server keeps
  serving everyone else.
- **Asking a website no longer starts a program.** `http` uses the library
  curl is made of where the computer has it, and the curl program otherwise.
  A server with 30 long answers coming in at once takes less than half the
  processor time. A header with a new line in it is refused with `err`, and
  `http.request("HEAD", ...)` works with https addresses.
- **`rove check` reads your SQL.** What a program asks through cellar is
  tried on an empty database in memory with the project's own tables, so
  `SELECT titel FROM notes` gets a note, with "did you mean "title"?", and so
  does a misspelt key in `cellar.insert`. It follows functions of your own
  that pass SQL on. It needs SQLite on the computer, as cellar does.
- **A program can write down what a dictionary holds.** `dict Message:` with a
  key on each line, like `id: number` and `role: user | assistant`, and then
  `fn shown(m: Message)`. It's still a plain dictionary and may hold more, but
  the keys on the list have to be there, and `m.roel` is a mistake before
  running, with "did you mean "role"?". It works for data from a database, a
  file or another website, which is checked where it's said what it should be.
- **`Message.from(value)` checks what comes from outside**, all of it at once:
  `ok(message)`, or an `err` that says where it's wrong, like
  `parts[0].size should be a number, but it's "two"`. The message has only the
  keys that `dict Message:` lists, so what else somebody sends goes no
  further. A key that's `or nothing` may be missing. In a harbor route:
  `let sent = Rename.from(harbor.json_body(request)?)?`. With a `type` it
  makes a value of that type, and what wasn't sent gets its default.
  `Message.list_from(value)` checks a whole list.
- **`rove check` knows what a query's rows hold.** After `SELECT id FROM
  notes`, `row.title` gets a note, and so does giving the row to a function
  that reads its title or says it needs a `Note`. It follows rows through
  names, loops, `map`, and functions of your own. SQL with a part that's only
  known later, like `WHERE {which}`, is looked at too.
- **`list of Message`**: a list can say what's in it, also `list of text`.
  Rove then knows what `m` is in `for m in messages`, in `messages[0]` and in
  `map(messages, fn(m) = m.id)`.
- **`let` and `var` can say what they hold:** `var last: Message or nothing =
  nothing`. A `var` keeps to it: another kind of value is a mistake, before
  running where Rove can tell.
- **`rove check` notices more values in the wrong place**: an open database
  given for a table's name, or a name for the database; a table that isn't
  one in `cellar.delete` and `cellar.update`; and both sides of
  `if a: x else: y` where a value is given. It also looks for a slip in the
  keys and the words that a `dict` or a type lists.
- **A function or a type can list the words it takes.**
  `state: writing | done | failed = writing` in a type, or
  `fn part(tag: div | p | span, class: text)`: any other word stops the
  program, and one that's written out is a mistake before running, in a
  call, in `job.state == "dnoe"` and in the cases of a `match`. It's written
  like a setting's choices. A word that isn't a plain name, or that is also a
  kind, goes in quotes: `"in progress" | "text"`.
- **A misspelt choice in a comparison is a mistake.** After
  `<look: plain | primary>`, `settings.look == "primry"` was never true.
- **`rove check` on its own checks the whole project**: every Rove file in
  the folder and the ones inside it, without the packages, and side by side.
  `rove check FOLDER` does the same somewhere else. A mistake in a file that
  several others use is shown once.
- **`rove check` looks at the whole folder.** A word like "cutt" that's put
  in `state` in one program, where another one looks for "cut", gets a note,
  also inside SQL. So does `row.words - 1` when words is text everywhere
  it's made. A key that's made and never read, or read and never made, and
  is one slip away from one that is, gets one too; and so do a page's tags,
  attributes and events, and classes that no style sheet has.
- **`rove check` notices a dictionary without a key.** When `rename(chat,
  title)` always reads `chat.id`, `rename({"title": "Tea"}, chat)` gets a
  note.
- **`rove check` notices a mistyped key from another file.** `row.nmae` gets
  a note when a file this one uses makes `name`. It looked within one file
  before, and only at names of five letters or more.
- **Pages that hear a lot stay quick.** What comes over `wire.connect` is
  drawn once for each frame of the screen, not once for each message. A
  long answer arriving in 1,950 pieces is on the page after 4 seconds, not 14.
- **`page.instead()`**, called while hearing an event, keeps the browser from
  doing what it does by itself, like a new line for Enter.
- **Files in browser apps.** page's `page.file_box` lets somebody choose
  files, `page.on(piece, "drop", ...)` and `"paste"` hear about others, and
  wire's `wire.form` sends them, to a harbor route's `request.files`.
- What a harbor route refuses with, like `err("a note needs some words")`,
  arrives in the browser as those words, without "400 Bad Request: " before
  them.
- **Commas in big numbers**: `{total <commas: yes>}` is 1,234,567, and
  `<commas: lakhs>` is 12,34,567. They go with `digits` and `width`.
- `.is_text()` says whether text is really text, and not the bytes of a
  picture or another file.
- **An `if` can give a value.** `let word = if late: "evening" else:
  "morning"` works anywhere a value goes: in a list, in `{ }` inside text,
  in a setting, after `return`. It always has an `else`, and `else if` adds
  more questions. Only the side that's picked runs.
- **`or else` gives another value when the first one failed or is
  missing.** `read_age(words) or else 0` is what's inside `ok(...)`, or 0
  for an `err(...)` or `nothing`. Values like 0, "" and false stay.
- **A dictionary's values can be read with a dot.** `row.total` is
  `row["total"]`, and `row.total = 5` sets it, so rows from a database or
  answers from a website read like any other value. A key that isn't there
  stops the program, as before. `.length` is still how many keys there are;
  a key called "length" needs `row["length"]`. Special words are fine after
  a dot, as in `row.type`.
- `.slice(2)` goes from there to the end, for lists, text and
  `.slice_bytes`.
- `take(text, 10)` gives the first ten letters, and `<from: end>` the last.
- An `if` in a settings tag can ask with `>`:
  `<title: if n > 1: "Notes" else: "Note">`.
- **`rove check` points out a value that may be nothing.** When a name holds
  what a lookup gave back, that lookup can give back `nothing`, and no line
  compares the name with `nothing`, there's a note at the first `row.name`.
  Check it, or say that it has to be there:
  `let row = find(id) or else stop("there's no {id}")`.
- **`rove check` points out values given in the wrong order.** Nothing has to
  be written for it: what a function does with a value says what it needs,
  and so do the other calls to it. `grid(shop, found)` gets "grid needs a
  list for things, but shop is a dictionary or a record", and
  `move(to, from)` gets "move gets "to" where "from" goes". It's a note, and
  nothing is said when a value could be several things.
- `rove check` points out mistyped keys. A name that's written after a dot
  once, and is one slip away from another name in the file, gets a note:
  `row.prise`, where the rest says `row.price`.
- Two dictionaries can be added with `+`. The result is a new one, and where
  a key is in both, the second one's value is used.
- `rove check` finds lines that would stop the program, before it runs: a
  position outside a list or text, a loop that goes one past the end of its
  list, a missing dictionary key, dividing by something that is 0, the
  biggest item of an empty list, and a call that breaks a `needs` line. They
  are notes, only for what is certain, so every program still runs.
- `attempt(f) <place: shown>` ends the reason with the file and line where it
  stopped, for a log.
- `text.slice_bytes(from, to)` counts positions in bytes, and `text.bytes()`
  gives the bytes as numbers, for files that aren't text.

- **`math.pow(2, 10)`, `math.exp(x)` and `math.log(x)`**, with
  `<base: 10>` or any other base for the logarithm. Powers of whole numbers
  are exact.
- **Numbers can be written with e**, like `1e-4` or `6.02e23`, as Rove shows
  very small and very big ones. They are always decimals.
- **`<align: center>`** in a `{slot}` in text.

### Changed
- **Adding up long lists of numbers is up to 40% faster**, once the total is a
  decimal: `total += xs[i]`, or `total += a[i][k] * b[k][j]` when multiplying
  two grids. The answers are the same to the last digit.
- **`math.floor(a / b)` and `math.ceil(a / b)` are exact for whole numbers**,
  however big. Past about 9 thousand million million they could be off by
  one, because `a / b` was rounded first.
- **Showing a decimal, as in `"{total}"`, is more than 10 times faster.** Nearly
  every decimal from 0.0001 up to 1e15 gets its digits in one step instead of
  by trying one length after another. The digits are the same as before.
- **Programs that keep a lot in memory are faster.** Finding what's still in
  use takes about half as long, and a little less memory. The compiler
  written in Rove checks a whole app in a fifth less time.
- **`let part = big.part` in a loop is quick.** A `let` promises that what it
  holds never changes, so it copied everything inside each time. The copy is
  now remembered, and used again until something in it changes. Reading parts
  of a list of 1,000 dictionaries 3,000 times went from 0.9 seconds to less
  than 0.01. Programs mean the same as before, in C, WebAssembly and
  JavaScript.
- **Sorting a long list of numbers is about five times faster**, and takes
  less than half the memory: a million whole numbers in 0.04 seconds.
- **A long list with both whole numbers and decimals takes half the memory**,
  as a list of one kind of number already did. Dividing often gives both:
  `5 / 10` is 0.5 and `10 / 10` is 1. Multiplying two grids of such numbers
  is about 30% faster.
- **`for line in files.lines(path)` reads a big file a piece at a time.** A
  file of 2 million lines (276 MB) needs 13 MB of memory instead of 1,166
  MB, in about half the time. The program is written the same way and gets
  the same lines. In JavaScript the whole file is still read first.
- **Programs that read and change the fields of a type in a loop are about
  three times faster.** Each `body.x` remembers where the field is instead of
  looking for its name again. Function calls are about 10% faster, and long
  lists can take less memory.
- **Reading and changing fields is faster**, up to 30% in a program that does
  little else, like one that moves planets around. When only one type has a
  field called `score`, Rove looks for it there first.
- **Loops that read from lists inside lists are about a third faster**, like
  multiplying two grids. When nothing in a loop can change a list, Rove finds
  the list once instead of every time round.
- **Functions that work with numbers are up to 40% faster to call.** Rove works
  out by itself which ones only ever get whole numbers, decimals or bools, so
  nothing has to be said about it.
- Comparing two pieces of text, and looking for one in a list, is faster.
- Programs that make many small values are faster, servers most of all: a
  [harbor](https://github.com/rove-language/rove/tree/main/packages/harbor) server answers about
  40,000 requests a second where it answered about 30,000. Small
  dictionaries take less memory and time, `.lower()`, `.trim()` and
  `.slice()` make no copy when nothing changes, reading from a connection
  asks the system fewer questions, and `http` reads and writes headers in
  fewer steps.
- A page drawn from a long list passes by the items with a key that say the
  same as before, so a small change in 1,000 rows takes about a fifth less
  time.
- Number work is 10 to 25% faster in native programs, and multiplying
  grids of decimals kept in lists of lists about a quarter faster.
- The first `rove run` after installing or updating Rove takes under a
  second, down from more than two, and the first one after adding packages
  is several times shorter: more is compiled at the same time.
- A name after a dot that no type in sight has was a mistake. It can be a
  dictionary's key now, so it isn't one any more.
- `rove test FILE` runs only that file's own tests. It used to run the
  tests of every file and package it uses as well. Give `rove test` a
  package's own file to run those.
- Big programs build faster. Each file and package is compiled on its own,
  several at once, and kept until it changes. An app of 40 files that took
  33 seconds to build takes 11 the first time and 1 to 4 after an edit.

### Fixed
- On a Mac, a pattern with `\1` in it, for the same text as the first `( )`
  found, never matched. It works as on Linux and in browsers now.
- **A program that keeps many copies made by `let` could crash.** It was rare:
  Rove looked for a copy in memory it had just moved.
- **An address with broken letters in it says so.** `http.decode` left out
  bytes that aren't a letter, so `a%ffb` became `ab`. They are now shown as
  `\u{FFFD}`, and so is a `/` or a `.` written the long way (`%C0%AF`), a
  trick for getting past a server that looks for them.
- **A server refuses headers that can be read in two ways**, like
  `Content-Length : 5` with a space before the `:`. Behind a proxy, the two
  could see different requests in the same words.
- A program that uses `random` builds for a board. It stopped with an error
  about `clock_gettime`.
- **A small number is never shown as 0.** `print(0.00000000001)` said `0`, and
  `text(...)` and `"{x}"` too, so writing one to a file lost it. Numbers below
  0.0001 now show their first 10 digits: `1e-11`. A sum that should be 0 and
  isn't quite, like `0.1 + 0.2 - 0.3`, now shows `5.551115123e-17`.
- **Comparing lists or records that hold themselves crashed the program**
  (`==`, `.contains()`, `.find()`, `sort`). They compare like any other now.
- **The character `\u{0}` no longer ends a text early.** `.matches()` said yes to
  `"abc\u{0}<script>"` for `"[a-z]+"`, `number("5\u{0} apples")` was 5, and
  `files.read("secret.txt\u{0}.png")` read secret.txt. Paths, commands,
  patterns, addresses and environment variables with one in them are refused.
- `map` and `filter` go through the list as it was when they started, also when
  the function changes it; a program and a browser gave different answers.
  `sort` stops when its `<by>` function makes the list longer or shorter.
- `time.date` stops for a moment too far away, instead of giving the 32,508th
  of August.
- `.matches()` takes patterns that repeat a group, like `"([a-z])\\1"`.
- `rove run app.rv | head` no longer blames a bug in Rove when head has seen
  enough, nor does ending a program with `kill`.
- A file that isn't UTF-8 is reported as that, not as missing. `rove new ""`
  no longer fills the folder you're in, and `rove run .` and unknown options
  get an answer that makes sense.
- Mistakes that come from other languages say what Rove writes instead:
  `**`, `^`, `//`, `<>`, `in`, `is`, `f"..."`, `lambda`, `class`, `try`,
  `raise`, `pass`, `0xff`, `1_000`, `for k, v in`, `a, b = b, a`, lists made
  with `for`, and `1 < x < 10`.
- **What's wrong with a broken pattern is said in Rove's words**, the same
  in programs and in the browser: `"[a" isn't a pattern I can read: a [ is
  never closed with a ].` It was the C library's or JavaScript's own words.
- **A function of `board` can be given to another one.** `let turn = board.write`
  passed `rove check`, but the program couldn't be built.
- **`\` inside `[ ]` in a pattern works, as in every other language.**
  `[^\]]`, `[a\-z]` and `[\s\S]` quietly meant something else in a built
  program than in a browser. A range can also have letters of any
  language, like `[à-ü]`, and `\w` in a browser takes letters like é, as it
  always did elsewhere.
- **Keys in an https request could be seen by others on the same computer.**
  `http` gave its headers and body to curl on its command line, which shows
  in the list of running programs. It now gives them through curl's input.
- A program in a folder of its own name, like `shop/shop.rv`, used a package
  from a folder next to it (`cellar/`) before the copy in its own
  `rove_packages`. Its own copy comes first now.
- `let b = a or []` made the list in `a` unchangeable too, because the two
  were the same list. It is a copy now, as `let b = a` is.
- `let all = xs + ys` locked the lists inside `xs` and `ys` too, so
  `xs[0].add(1)` stopped the program. It keeps copies of them now.
- `.slice()` and positions lost the first bytes of a file that isn't text,
  like the first one of every PNG.
- `me.request.query` was called a mistake when the type of `request` comes
  from a library this file doesn't `use` itself. In a file made for others to
  use, a field nothing in sight has is a note now, not a mistake.
- A broken promise like `n > 1` with 1 on both sides no longer says the two
  "differ by a rounding too small to show".
- A function kept in a field called `add`, `find` or another action's name
  could be refused for the number of values it was given.

## [0.5.0] - 2026-12-27

### Breaking
- **A piece of a page has all its parts.** In a view, a dictionary counts
  as a piece only with "tag", "on" and "kids" in it, as `page.element`
  makes them. Others are shown as text, and data from a server can never be
  a piece, so a visitor can't put a script on someone else's page.

### Added
- A type can say what `+`, `-`, `*`, `/` and `%` do to its records, with
  lines like `+ = plus` that name a function in the same file.
- `c fn new() -> pointer <free: done>`: Rove calls `done` once nothing in
  the program holds the pointer. C code can report big blocks of memory with
  `rove_memory(bytes)`.
- `rove add tensor` and `rove add llm`: number arrays that can learn, and
  small language models built from them.
- Pages load and draw faster. A web build is made smaller (a to-do app is
  about 37 KB to download), pieces reach the page without going through
  JSON, and only what changed in a long list is touched. Dictionaries are
  quicker too.
- A form's function can give back `err(why)`: the page shows the words and
  keeps what was typed. Newer `page`, `wire` and `harbor` packages use it,
  along with `page.edit`, `page.entry`, `page.keep`, `wire.ask` and
  `harbor.serve({"/": home})`, to make apps about half as long as the same
  ones in TypeScript and React.
- `net.byte_size(text)`: how many bytes a text takes when it's sent.
- Looking for text in a long text (`.contains`, `.find`, `.replace`,
  `.split`) is many times faster, and so is making small values. With the
  newest `harbor`, a web server answers about twice as many requests.
- Pages with long lists draw changes about a third faster.

### Changed
- A program that uses packages also starts about 0.1 seconds after an
  edit. The packages are compiled once and kept, so a program with `tensor`
  no longer waits almost 3 seconds each time.
- A long list of only whole numbers, only decimals or only true/false
  takes much less memory in native programs: 8 bytes for a number and 1
  for true/false, down from 16. Finding the primes up to 5 million runs
  more than three times as fast and uses 17 MB instead of 256. Nothing
  you can see changes, and any list can still hold anything.

### Fixed
- **One visitor could freeze a server.** In a program that uses
  `net.ready`, as `harbor` does, sending now never waits for someone who
  has stopped reading, and a half-sent WebSocket message holds up nobody.
  What can't go out yet is sent while the program waits for others; a
  connection that takes nothing for 30 seconds is hung up. `net.close`
  still sends what was sent before it.
- Running out of open files no longer stops a server from answering, and
  it can have up to 10,240 connections open.
- A page built as JavaScript could show data from a server as a piece of
  the page, scripts and all, if the data had a "tag" but no "on". Now it
  is shown as text.
- A page whose view gives back nothing says so in the browser's console.
- `rove run` and `rove test` build again when a C or C++ header next to the
  program changes. They used to run the old program.
- Collecting unused values skips memory that has nothing in it, so a
  program that once used a lot and then little no longer pays for it.

## [0.4.0] - 2026-12-27

### Breaking
- **A failure can't be ignored.** Calling a function that can give back
  `err(...)` and doing nothing with the result is now a mistake that
  `rove check`, `rove run` and `rove build` refuse. It used to carry on as
  if it had worked. Keeping the result in a name nothing reads is refused
  too.

  Before:

  ```rove
  save(note)
  print("saved!")       # printed even when save failed
  ```

  After, one of these:

  ```rove
  match save(note):
      ok(_) => print("saved!")
      err(why) => print("not saved: {why}")

  save(note)?           # inside a function that can fail itself

  let _ = save(note)    # it really doesn't matter
  ```

  The same goes for `attempt(...)` on a line of its own. When the checker
  can't know which function is called, the program stops at the line if
  the result turns out to be an `err(...)`.
- **A test has to check something.** A `test` block with no `expect` is a
  mistake: it passed whatever the code did. If running without stopping
  is the whole test, end it with `expect true`.

### Added
- `rove check` shows every mistake in the file at once, instead of the
  first. So do the editor help and the playground.
- `rove check --json`: the mistakes as JSON (line, column, message, fix),
  for programs and AI tools.
- `rove check` notes values that are made or given to a function and
  never used. A note doesn't stop the program. A name that starts with
  `_` isn't noted.
- `let _ = ...` can be written more than once in a block.
- `rove new my_app`: a folder to start a project in, with a program, its
  tests, and `AGENTS.md`, a one-page guide to Rove for AI tools.
- `install.sh` installs or updates Rove with one line, and a release
  workflow builds the programs it downloads.
- `rove add` knows the packages `calendar`, `grade`, `login`, `mail`,
  `money`, `pay` and `secrets`.
- Functions can say what they need and what they promise, in lines at the
  top: `needs marks.length > 0` and `promises result <= price`, where
  `result` is the value the function gives back. Both are checked each
  time it's called. A call that breaks a `needs` stops, and the report
  points at the call. `rove test` then tries to break every promise: it
  calls the function with up to 200 sets of made-up values and shows the
  smallest that go wrong. Functions that reach files, the network or
  anything else outside the program are never called this way. An `err`
  isn't held to the promises, and an `ok` is checked by the value inside.
  Both words are still ordinary names everywhere else.
- WebSockets, the server's side, in the `net` library:
  `net.websocket(connection, key)` answers a browser's request for one
  (key is its `Sec-WebSocket-Key` header), then `net.send_message` and
  `net.receive_message` send and receive whole text messages. Pings are
  answered for you; a message over 16 MB, or a broken frame, ends the
  connection. The `harbor` package builds its socket routes on them.
  `net.close` on a WebSocket hangs up politely: it sends a close
  (code 1000) and lets the browser answer before letting go, so the page
  sees a clean close instead of a dropped connection.
- `rove build --web` and `rove web` now write a source map next to the
  program (`app.js.map`), so a browser's developer tools show the .rv
  file and its line in an error's stack, and can stop on a line of
  Rove. The JavaScript itself is unchanged.
- `using` works on a library's functions: `using time.date <zone: "UTC">`
  (after `use time`), or a function from your own file, like
  `using shapes.label <style: long>`. It used to be refused with "using
  doesn't work on functions from a library, yet". Without the `use`
  line, the checker now says which line to add.

### Changed
- `rove run` and `rove test` start a program about 0.1 seconds after an
  edit, down from 0.5. Rove's own C code is now compiled once and kept,
  so only your program is compiled again. The first run after installing
  or updating Rove takes a second or two longer while that happens.
- Heavy number work is faster in native programs: a loop over a long list
  about twice as fast, decimals in lists of lists more than three times,
  and reading and changing a record's fields a third quicker. The
  compiler written in Rove runs a fifth faster. What programs print hasn't
  changed.
- Rove and its packages are now under the Apache License 2.0 only. They
  used to be under either the MIT license or Apache 2.0, at your choice.
- JavaScript builds (`rove build --web`, `rove web`, `rove js`, `rove run
  --js`) leave out the parts of the runtime a program never uses. "hello"
  went from 153 KB to 43 KB of JavaScript, and a `page` app like the todo
  list from 356 KB to 279 KB. Programs run the same.
- JavaScript builds also leave out a library's or package's functions
  the program never reaches, and the lines of their source that no error
  report can show. The todo list went from 279 KB to 199 KB; the orrery
  site from 519 KB to 445 KB.
- Builds for a page (`rove build --web`, with or without `--wasm`, and
  `rove web`) leave out `test` blocks, the program's own and its
  packages', with every function only they call. A page can't run them.
  The todo list went from 208 KB to 139 KB of JavaScript, and from
  583 KB to 509 KB of WebAssembly. `rove js` and `rove test --js` still
  have them.
- `time.date`'s `"zone"` now names the zone by its distance from UTC,
  like `"UTC+05:30"` or `"UTC-04:00"` (`"UTC"` when there is none),
  everywhere. It used to be a short name that depended on where the
  program ran: `"IST"` natively but `"GMT+5:30"` in a browser.

### Fixed
- `rove add clockwork` knows the new `clockwork` package: jobs that run
  by themselves.
- `rove add motion` knows the `motion` package (animation for `page`
  apps), and `rove add` lists it. It used to say there's no package
  called that. A program that says `use motion` without having it is
  now told to run `rove add motion`.
- In a browser, `wire.say(socket, data)` after `wire.close(socket)` gives
  `false`, as it does for any socket that isn't open. It used to stop the
  program with "there's no socket 1".
- `time.sleep` in a WebAssembly build (`rove build --wasm`) returned at
  once without waiting. It now stops with the same message as the
  JavaScript build: a browser page mustn't freeze. Its Fix: line now
  points to `page.after` and `page.every` instead of the js library.
- In an editor (`rove lsp`), hovering over `time.date` or one of its
  settings in `using time.date <zone: "UTC">` now shows what it is, and
  go to definition works on `using shapes.label <...>` for your own
  files. Before, the editor knew nothing about a dotted `using` name.
- A setting in a text slot now reaches the call it is written on when
  that call takes it: `"{round(x) <digits: 2>}"` rounds to 2 places
  (it used to round to a whole number and then show `3.00`). Settings
  the call doesn't take still format the result, as before, and a
  `using text` line no longer formats a setting the call took.
- WebAssembly builds (`rove build --web`, `--wasm`) work again: since
  time zones came in, every one stopped with a C error about `tzset`.
  In WebAssembly, `time.date` now asks the browser, as a JavaScript
  build does, so `"local"` is the visitor's own time zone.

## [0.3.0] - 2026-12-08

### Added
- `system.read_key()` reads one key as it's pressed, for line editors
  and menus: a character like `"a"`, or a name like `"enter"`, `"up"`,
  `"ctrl-c"`, `"alt-x"`, `"shift-tab"` or `"f5"`; nothing at the end of
  the input. Typed keys don't show while a program reads keys; `input()`,
  running a program and the end of the program put the terminal back.
- Job control, as a shell has it. Ctrl-Z stops the programs a
  `system.pipeline` is running and gives the terminal back: the result's
  `"stopped"` is then a job number. `system.resume(job, true)` lets the
  job go on with the terminal and waits for it (like `fg`);
  `system.resume(job, false)` lets it run in the background (like `bg`).
  `system.jobs()` lists the jobs that are running or stopped, and those
  that ended since the last look. Under Node (`--js`), programs are
  never stopped, so resuming one in front is waiting for it.
- `system.start` takes a list of commands too, joined by pipes, like a
  shell's `a | b &`.

### Changed
- `system.ignore_interrupts(true)` keeps Ctrl-Z from stopping the
  program too, as it keeps Ctrl-C from ending it.
- A pipeline, a background job or `system.wait` gives the terminal's
  settings back as they were before the programs ran, so a program that
  crashed or was stopped can't leave the terminal in its own mode.
- Programs that a `rove test` run starts no longer inherit its
  `ROVE_TESTING` mark, so a Rove program they start runs as itself
  rather than as a test.
- Results of `system.pipeline`, `system.wait` and `system.end` have a
  `"stopped"` field (nothing unless the programs were stopped). Stop
  signals have names (`"SIGTSTP"`, `"SIGTTIN"`, `"SIGHUP"`, ...).

## [0.2.0] - 2026-12-08

### Breaking
- A range only counts up. `a...b` with `b` smaller than `a` is now empty,
  so `for i in 0...n - 1` runs no times when `n` is 0 (it used to run for
  0 and -1). A range written with two numbers that can't count up, like
  `5...1`, is a checker mistake whose `Fix:` line shows how to count down:

  ```rove
  # before
  print(5...1)
  # after
  print(sort(1...5) <order: high_first>)
  ```

### Added
- `rove version` says which Rove this is, so a project can check it
  has the Rove it was written for.
- Tools for the command line, in `system`: `system.folder()` and
  `system.change_folder(path)` (like `cd`), `system.set_env(name, value)`,
  `system.pipeline(commands, options)` (programs joined by pipes, like
  `a | b | c`, with `"from"`, `"to"`, `"append"`, `"errors_to"` and
  `"capture"`), `system.start`, `system.wait` and `system.end` (programs
  in the background), `system.input_ended()` (tells Ctrl-D from an empty
  line) and `system.ignore_interrupts(on)`. As C and as JavaScript.
  (`examples/command_line.rv`.)
- `time.date(seconds) <zone: "Asia/Kolkata">`: a moment as its date, time
  and weekday, in the computer's own time zone, UTC or any named one.
- Using a built-in library without `use`, like `math.sqrt(9)`, gets a
  `Fix:` line that says to put `use math` at the top of the file.
- A record that goes to the page and back (`page.save` and `page.load`,
  `js.set` and `js.get`) comes back as the same type, not a dictionary,
  when its fields are exactly that type's. So `page.load("todos", [])`
  gives `Todo`s. As JavaScript and as WebAssembly; anything else stays a
  dictionary, as before. (`library/web/tests/apps/records.rv`.)
- Calling a built-in as if it were an action, like `scores.filter(...)`,
  `scores.sum()` or `scores.sort()`, gets a `Fix:` line that shows how:
  `filter isn't an action: it's a built-in, used like filter(list, function)`.
  (`examples/errors/method_is_builtin.rv`; both compilers.)
- `js.call(module, values)` calls a module loaded with `js.load` when its
  main thing is one function (its default export), so
  `js.call(confetti, [])` works where it took
  `js.call([confetti, "default"], [])`, which still works too.
  `js.method` and `js.new` find functions on a default export the same way.
- The compiler for web pages (`wasm/`, `rove_wasm.wasm`) takes packages
  from the page with `rove_add_package` before it compiles, so a page
  like the playground can run programs that `use page`. A missing
  library's `Fix:` line names the packages it was given.
- `STABILITY.md`: which parts of Rove are settled, which may still change,
  how Rove is checked, and what can't be checked yet.
- `tests/memory_check.sh` runs every example, and the programs in any
  folders given, under memory checkers (AddressSanitizer and
  UndefinedBehaviorSanitizer).
- `selfhost/`: the start of a Rove compiler written in Rove. Its tokenizer
  and parser read every Rove file exactly like the Rust ones, and its
  checker finds the same mistakes as `rove check`, word for word, and
  it writes the same C as `rove c`, byte for byte. It builds itself:
  `selfhost/bootstrap.rv` builds it with itself twice, and every stage
  writes the same C.
- `files.full_path(path)`: the full path of a file or folder, with links
  followed, or `nothing` if it isn't there.
- Programs for web browsers: `rove build app.rv --web` makes a folder for
  any web host, and `rove web app.rv` serves it and reloads on save.
- `js`, for any JavaScript from Rove: browser objects and npm packages.
- `rove add NAME` downloads one of Rove's packages from its repository.
- Rove compiles to JavaScript as well as C: `rove run --js`, `rove js` to
  see it, and `rove test --js`, which runs every test and example that way.
  Programs print the same and stop with the same reports either way.
- `rove test` runs the Rove examples in Markdown pages and checks their
  output (`--fix` rewrites output blocks that differ).
- `files.list(folder) <deep: yes>` lists the files in the folders inside
  too.
- `tests/three_ways.js` and `tests/fuzz.js`: compare C, JavaScript and
  WebAssembly on every program, and throw random programs at the
  compiler.
- Web builds: `input()` asks the page for a line when the page gives a
  way (the playground's answers box).
- `use cpp` and `cpp fn` call C++ libraries directly: functions in
  namespaces, overloads, classes and their methods, `std::string`, and
  exceptions, which become Rove stops. No C wrapper needed.
- `rove build FILE.rv --board esp32` (or `pico`, `teensy41`, ...) makes an
  Arduino sketch that runs the program on a microcontroller board, and
  builds and uploads it with `arduino-cli` when it's there (`--upload
  PORT`). `rove build --board list` shows the boards.
- `board`, for a board's pins: `board.output`, `board.write`,
  `board.read`, `board.analog_read`, `board.analog_write` and more. On a
  computer it pretends, so programs can be tried and tested first.
- `tests/board/run.sh` runs programs as they would run on a board, in
  QEMU.
- `rove lsp`: help for code editors (the Language Server Protocol).
  Mistakes are underlined as you type, hover explains built-ins, settings
  and your own functions, completion knows each function's settings and
  their choices inside `< >`, and go-to-definition reaches into libraries.


### Changed
- `spawn`, `await` and `import` are saved for planned parts of Rove and
  can't be used as names; the checker says so, with a `Fix:` line.
- Web builds are JavaScript, so they need nothing beyond `rove`;
  `--wasm` still builds WebAssembly.
- The packages moved out of this repository, each into its own at
  github.com/rove-language/NAME: harbor, cellar, robot and robot_sim,
  joined by page, wire, kit, shape, markdown and chart for web apps.
- Building text with `name += ...` is fast in native programs: the text
  keeps spare room at its end and fills it in place (200,000 additions
  went from about 11 seconds to a few milliseconds).
- Clearer errors for habits from other languages: `0..3`, `range()`,
  `len()`, `None`, `True`, `i++`, `s[1:3]`, types on parameters, `1e20`,
  `.push()` and `d.key` each say what Rove writes instead.
- `rove test` on a Markdown page inside a package lets its examples `use`
  that package.

### Fixed
- Ctrl-C while a program started with `system.run` and `"passthrough"`
  is running now stops that program, not the Rove program too (and not
  `rove run` either). Programs started by `system.run` no longer inherit
  an ignored SIGPIPE, so `yes | head` in a shell command ends as it should.
- In JavaScript, a program stopped by its time limit is no longer always
  called busy (`stopped_while` is `nothing` there, as the docs say).
- A program built with AddressSanitizer no longer loses memory still in
  use when the collector runs.
- A program whose code mentions the line that marks the start of the
  C++ part of the C builds; it used to be cut in two there.
- When two names are equally close to a misspelled `use`, the same one
  is suggested on every computer (folders are read in name order).
- Sections inside a `test` block work; the compiler used to crash on
  them.
- A `#` inside a quoted text inside `{ }`, like `"{join(["#1"])}"`, is
  now just a character; it used to be refused as a comment.
- `ok`, `err` and `attempt` can be handed around as values, like
  `map(xs, ok)`, in native programs; the C compiler used to refuse them.

## [0.1.0], first public release

### Added
- The `rove` compiler: Rove to C to a native program, on Linux and macOS.
- Settings tags on calls and in text slots, `using` blocks and lines, and
  functions' own settings.
- `let`/`var`, numbers that never silently overflow, text with `{slots}`,
  lists, dictionaries, `type` records, `match`, closures.
- Errors as values: `ok`, `err`, `?`, `attempt`.
- `test` blocks, `.out` output tests and `rove test`.
- `use c` and `c fn` for calling C.
- Libraries: math, files, time, random, json, system, net, process, cli,
  compare, http.
- Official packages: harbor, cellar, robot, robot_sim.
- Commands: `run`, `build` (`--static`, `--target`), `check`, `test`, `time`,
  `settings`, `c`, `add`.
- The Rove Book and the Rove docs.

### Thanks
Everyone who tried Rove early and reported what confused them.
