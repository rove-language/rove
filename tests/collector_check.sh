#!/bin/sh
# Check the memory cleaner that works while the program goes on.
#
#   tests/collector_check.sh [FOLDER...]     the examples, and every folder's own tests
#
# It looks at a copy of the program's memory, so it must never take
# something for garbage that the program still holds. Programs are built so
# that they take such a copy all the time, however little they hold, and
# before anything is cleaned up, they look through all their memory for
# something that would be lost. If they find it, they stop, which shows up
# as a failed test. It's for 64-bit Linux, and needs a release build
# (cargo build --release).
set -e
repo=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# Names that were never given a value start as zero, so that they can't hold
# the remains of a value that's gone.
for name in cc c++; do
    real=clang
    [ $name = c++ ] && real=clang++
    printf '#!/bin/sh\nexec %s -g -DRV_CHECK_SHOTS -ftrivial-auto-var-init=zero "$@"\n' "$real" > "$work/$name"
    chmod +x "$work/$name"
done
export ROVE_CC="$work/cc" ROVE_CXX="$work/c++" ROVE_CACHE="$work/cache"
# The system's loader writes old registers to the stack the first time each
# C function is called, and they look like values. Now it's done at the start.
export LD_BIND_NOW=1
rove="$repo/target/release/rove"
status=0
"$rove" run "$repo/tests/collector_stress.rv" || status=1
"$rove" test "$repo/examples" || status=1
for folder in "$@"; do
    (cd "$folder" && "$rove" test) || status=1
done
exit $status
