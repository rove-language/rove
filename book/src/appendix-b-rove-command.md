# Appendix B: The `rove` Command

Everything is done with one program, `rove`. Typing `rove` on its own
lists its commands.

| Command | What it does |
| --- | --- |
| `rove new NAME` | make a folder to start a project in: a program, its tests, and `AGENTS.md`, a one-page guide to Rove for AI tools |
| `rove run FILE.rv [WORDS...]` | compile and run a program; words after the file are its arguments (`system.args()`). The build is cached, so an unchanged program starts instantly. |
| `rove FILE.rv` | the same as `rove run FILE.rv` |
| `rove build FILE.rv [-o OUT]` | make a fully optimized program file |
| `rove build FILE.rv --static` | ...with everything it needs inside, to run on computers without Rove |
| `rove build FILE.rv --target KIND` | ...for another kind of computer, like `aarch64-linux-musl` (uses `zig cc`, or the compiler in `ROVE_CC`) |
| `rove build FILE.rv --web` | ...for web browsers: a folder with the page, the program as JavaScript, and `rove-web.js` (Chapter 18) |
| `rove build FILE.rv --web --wasm` | ...the same, with the program as WebAssembly, for heavy work (needs clang and lld) |
| `rove build FILE.rv --godot` | ...as a part of a game made in Godot, put in the Godot project the file is in. With `--target` too, for other computers, like `x86_64-windows-gnu` (needs `zig`) |
| `rove web FILE.rv [--port N] [--wasm]` | try a program in the browser: build it, serve it at `http://localhost:8000`, and build again when a file in its folder is saved |
| `rove check FILE.rv` | look for mistakes without running anything: every mistake, lines sure to stop the program and broken promises too, then notes, like values nothing uses |
| `rove check` | ...the same for every Rove file in this folder and the ones inside it, without the packages |
| `rove check --fix` | ...and put right what has only one meaning, like `None` for `nothing`, showing the lines it changed |
| `rove check FILE.rv --json` | ...the same as JSON, for programs and AI tools |
| `rove test` | run every test in the current folder and the folders inside it |
| `rove test FOLDER` or `rove test FILE.rv` | run the tests in a folder or file: `test` blocks, and every `.rv` with a `.out` file next to it |
| `rove test --all` | show every test, also those that pass in a folder's files |
| `rove test FILE.rv NAME` | only the tests with `NAME` in their name, or in a section like `'<setup>'` |
| `rove time FILE.rv` | run, then show how long each named section took |
| `rove guide WORD...` | show the guide's pages with that word in their name, like `rove guide tasks`; alone, it lists them |
| `rove settings` | list the built-in functions and libraries |
| `rove settings NAME...` | explain built-ins and their settings (`rove settings sort`), actions (`rove settings split`) or a library (`rove settings files`), as many as you name |
| `rove c FILE.rv` | show the C code Rove makes from a program |
| `rove cheats ROWS.jsonl COMMAND...` | try known cheats on a grader you already have, in any language, like `rove cheats answers.jsonl python3 score.py`; exit code 1 if one works |
| `rove cheats RIGHT_FOLDER COMMAND...` | the same for a grader that scores a folder, with `WORK` in the command where the folder goes |
| `rove add` | list Rove's packages |
| `rove add NAME` | download one of Rove's packages into this project, in `rove_packages/NAME` |
| `rove add FOLDER` | add a package from a folder, like `rove add ../my_lib` |
| `rove add NAME --update` | replace a package with a fresh copy |

## Environment variables

| Variable | What it does |
| --- | --- |
| `ROVE_PATH` | more folders to look in for packages, after `rove_packages` |
| `ROVE_CC` | the C compiler to use for `--target` builds |
| `ROVE_WEB_CC` | the clang to use for `--wasm` builds (it must be able to make WebAssembly) |
| `ROVE_WASI_SYSROOT` | a WebAssembly C library already on this computer, instead of the one Rove downloads |
| `ROVE_HOME` | Rove's own folder: `--web` builds keep the C library they download there (`~/.rove` unless set), and `rove add` uses packages in its `packages` folder, if there are any, instead of downloading |
| `ROVE_PACKAGES_URL` | where `rove add` downloads packages from (`https://github.com/rove-language` unless set) |
| `NO_COLOR` | when set, the `cli` library prints no colors |

## Exit codes

| Code | Means |
| --- | --- |
| 0 | the program finished, or every test passed |
| 1 | a mistake was found before running (`Error:`), the program stopped (`Stopped:`), or a test failed |
| other | whatever your program passed to `system.exit(code)` |

## Files

- Rove files end in `.rv` or `.rove`. The tools refuse other names.
- `NAME.out` next to `NAME.rv` is what `rove test` expects it to print.
- `rove_packages/` holds packages added with `rove add`.
