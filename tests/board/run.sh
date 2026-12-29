#!/bin/bash
# Run Rove programs as they would run on a board, without a board.
#
#   tests/board/run.sh FILE.rv...      build each for a board, run it in QEMU, show what it prints
#   tests/board/run.sh --check         the same for every example with a .out, and compare
#
# Needs a release build, arm-none-eabi-gcc with newlib, and qemu-system-arm
# (on Debian or Ubuntu: apt install gcc-arm-none-eabi libnewlib-arm-none-eabi
# libstdc++-arm-none-eabi-newlib qemu-system-arm). Set FAKE_RAM_KB to give
# the board less memory (200 by default).
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
ROVE="$ROOT/target/release/rove"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
F="-mcpu=cortex-m3 -mthumb -Os -ffunction-sections -fdata-sections -w"

run_one() { # run_one FILE.rv: prints what the program printed
    local sketch="$WORK/$(basename "$1" .rv)"
    (cd "$(dirname "$1")" && "$ROVE" build "$(basename "$1")" --board pico -o "$sketch" >/dev/null)
    arm-none-eabi-gcc $F -std=gnu11 -c "$sketch/rove_program.c" -o "$WORK/p.o"
    arm-none-eabi-g++ $F -std=gnu++17 -fno-exceptions -fno-rtti -I"$HERE" -include Arduino.h -x c++ -c "$sketch"/*.ino -o "$WORK/ino.o"
    arm-none-eabi-g++ $F -std=gnu++17 -fno-rtti -DFAKE_RAM_KB=${FAKE_RAM_KB:-200} -I"$HERE" -c "$HERE/fake.cpp" -o "$WORK/fake.o"
    arm-none-eabi-gcc $F -c "$HERE/start.c" -o "$WORK/start.o"
    local bridge=""
    if [ -f "$sketch/rove_bridge.cpp" ]; then
        arm-none-eabi-g++ $F -std=gnu++17 -fno-rtti -I"$sketch" -I"$HERE" -c "$sketch/rove_bridge.cpp" -o "$WORK/b.o"
        bridge="$WORK/b.o"
    fi
    arm-none-eabi-g++ $F --specs=rdimon.specs -T "$HERE/link.ld" -Wl,--gc-sections "$WORK/start.o" "$WORK/p.o" \
        "$WORK/ino.o" "$WORK/fake.o" $bridge -lm -o "$WORK/board.elf"
    timeout 120 qemu-system-arm -M mps2-an385 -nographic -semihosting-config enable=on,target=native \
        -kernel "$WORK/board.elf" -monitor none -serial none || true
    rm -f "$WORK"/*.o
}

if [ "$1" != "--check" ]; then
    for file in "$@"; do run_one "$file"; done
    exit 0
fi

# Every example that doesn't need files or other programs (a board has
# neither) must print the same on the board as on a computer. Time zones
# by name need the computer's zone database, which a board doesn't have
# either (only "UTC" and "local" work there), so those are listed as
# skipped with the reason.
failed=0
for file in "$ROOT"/examples/*.rv "$ROOT"/examples/*/main.rv; do
    out="${file%.rv}.out"
    [ -f "$out" ] || continue
    grep -qE '^use (files|process|system|net|http|cli|js)|files\.|process\.' "$file" && continue
    if grep -qP 'zone: *(?!"(UTC|local)")' "$file"; then
        echo "skip    ${file#$ROOT/} (time zones by name: a board has no zone database)"
        continue
    fi
    if [[ "$file" == */copies_remembered.rv ]]; then
        echo "skip    ${file#$ROOT/} (it keeps 4,000 lists: more than a board has room for)"
        continue
    fi
    if [[ "$file" == */c_memory/main.rv ]]; then
        echo "skip    ${file#$ROOT/} (it takes 8 MB at a time: more than a board has)"
        continue
    fi
    if [[ "$file" == */lists_of_numbers.rv ]]; then
        echo "skip    ${file#$ROOT/} (its lists are longer than a board has room for)"
        continue
    fi
    if [[ "$file" == */let_keeps_its_value.rv ]]; then
        echo "skip    ${file#$ROOT/} (it holds more copies at once than a board has room for)"
        continue
    fi
    if grep -qE '\.(matches|find_all)\(' "$file"; then
        echo "skip    ${file#$ROOT/} (patterns, which boards don't have yet)"
        continue
    fi
    got=$(run_one "$file" 2>&1 | grep -Ev '^\[(pin|heap|stopped)' || true)
    if [ "$got" == "$(cat "$out")" ]; then
        echo "ok      ${file#$ROOT/}"
    else
        echo "FAILED  ${file#$ROOT/}"
        diff <(echo "$got") "$out" | head -10
        failed=1
    fi
done
exit $failed
