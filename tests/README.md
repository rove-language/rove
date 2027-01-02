# Testing Rove three ways

Besides `cargo test`, `rove test examples` and the browser tests in
`library/web/tests/`, two scripts here check that the C, JavaScript and
WebAssembly builds of a program agree, and that the compiler doesn't
break on odd input. Both need Node.js and a release build
(`cargo build --release`).

    node tests/three_ways.js examples path/to/book/src path/to/docs/src

runs every program (each `.rv` file, and each ```` ```rove ```` block
in `.md` files) natively, as JavaScript and as WebAssembly, and shows
any difference. Differences a way can't avoid (C code, the network,
files in a browser, unseeded random numbers) are listed with the reason
instead.

    node tests/fuzz.js make 1000
    node tests/fuzz.js mangle 1000 examples path/to/book/src

`make` writes random programs and runs each as C and as JavaScript.
`mangle` takes real programs, breaks them a little, and checks the
compiler answers with an error report, never a crash; what still
compiles must build as C, parse as JavaScript, and print the same both
ways. A problem is saved in `tests/fuzz-found/` with the command that
shows it again (`--seed N`); `node tests/fuzz.js show N` prints the
program `make` wrote for seed N.

    node tests/proofs.js 100

makes up functions with `needs` and `promises`, asks `rove check` which
ones hold, and runs what it said: a proved function may never break a
promise, and every example has to.

    node tests/straight.js 40

makes up lines of sums on decimals, whole numbers and other values, which
the C holds twice (see `translator/src/straight.rs`), and builds each
program with the quick way and without it. Both have to print the same, to
the last bit of every number.

## On a board, without a board

    tests/board/run.sh examples/board/blink.rv
    tests/board/run.sh --check

builds programs with `rove build --board` and runs them in QEMU, on an
emulated ARM Cortex-M3 (the kind of chip in a Raspberry Pi Pico), with a
pretend Arduino core (`Arduino.h`, `fake.cpp`) that prints what the pins
do and gives the program 200 KB of memory (`FAKE_RAM_KB` changes it).
`--check` runs every example that doesn't need files or other programs,
and checks it prints exactly what it prints on a computer. It needs
`arm-none-eabi-gcc` with newlib and `qemu-system-arm` (on Debian or
Ubuntu: `apt install gcc-arm-none-eabi libnewlib-arm-none-eabi
libstdc++-arm-none-eabi-newlib qemu-system-arm`).

## Memory checkers

    tests/memory_check.sh [FOLDER_OR_FILE...]

runs every example, and the programs in any folders given (through
`three_ways.js`), built with gcc's AddressSanitizer and
UndefinedBehaviorSanitizer. Reading past the end of something, using
memory after it was handed back, or C the standard leaves open stops
the program, so it shows up as a failure.

## The memory cleaner

    tests/collector_check.sh [FOLDER...]

runs every example, and the tests of any packages given, so that memory is
cleaned up all the time while the program goes on. Before anything is
taken, the program looks for it in everything it still holds, and stops if
it's there.

## In a real editor

    tests/editor/run.sh

opens a Rove file in Neovim (0.9 or newer), which starts `rove lsp`, and
checks what an editor shows: the mistake underlined, hover, completion
inside `< >`, go to definition, and the mistake going away once fixed.
