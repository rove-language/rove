#!/bin/sh
# Run Rove programs with memory checkers turned on, to catch the kind of
# bug that only sometimes shows: reading past the end of something, using
# memory after it was handed back, or C code whose answer the C standard
# leaves open (like a whole number that overflows).
#
#   tests/memory_check.sh                 every example, as tests
#   tests/memory_check.sh FOLDER_OR_FILE  also every program there, through three_ways.js
#
# Programs are built by gcc with AddressSanitizer and
# UndefinedBehaviorSanitizer; any report stops the program, so it shows up
# as a failed example or a difference. It needs gcc with libasan and
# libubsan (on Debian or Ubuntu they come with gcc), Node.js, and a
# release build (cargo build --release).
#
# RV_CHECK_COPIES also makes each `let` that is given a remembered copy look
# through it, and stop the program if it's out of date.
set -e
repo=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
flags="-g -fsanitize=address,undefined -fno-sanitize-recover=undefined -fno-omit-frame-pointer -DRV_CHECK_COPIES"
printf '#!/bin/sh\nexec gcc %s "$@"\n' "$flags" > "$work/cc"
printf '#!/bin/sh\nexec g++ %s "$@"\n' "$flags" > "$work/c++"
chmod +x "$work/cc" "$work/c++"
export ROVE_CC="$work/cc" ROVE_CXX="$work/c++" ROVE_CACHE="$work/cache"
# Leaks aren't mistakes here: the collector hands memory back, and the
# program's exit hands back the rest.
export ASAN_OPTIONS="detect_leaks=0${ASAN_OPTIONS:+:$ASAN_OPTIONS}"
export UBSAN_OPTIONS="print_stacktrace=1${UBSAN_OPTIONS:+:$UBSAN_OPTIONS}"
status=0
"$repo/target/release/rove" test "$repo/examples" || status=1
if [ $# -gt 0 ]; then
    node "$repo/tests/three_ways.js" --no-wasm "$@" || status=1
fi
exit $status
