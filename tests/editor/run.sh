#!/bin/sh
# rove lsp in a real editor: Neovim (0.9 or newer) opens a Rove file,
# starts `rove lsp`, and checks what an editor shows: the mistake
# underlined, hover, completion inside < >, go to definition, and the
# mistake going away once it's fixed, and a warning for a promise that
# isn't kept. tools/tests/lsp.rs checks the same
# messages one by one; this checks them through an editor that isn't ours.
#
#   tests/editor/run.sh [path/to/rove]
set -e
here=$(cd "$(dirname "$0")" && pwd)
rove=$(cd "$here/../.." && pwd)/target/release/rove
[ $# -gt 0 ] && rove=$1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cat > "$work/main.rv" <<'ROVE'
fn double(n) = n * 2
var scores = [88, 42, 97, 65]
sort(scores) <order: high_first>
print(double(scores[0]))
print(scroes)
ROVE
cat > "$work/want.txt" <<'WANT'
mistake on line 5, column 7: I don't know anything called "scroes". (did you mean "scores"?)
hover on sort: sort(list) <order: low_first, method: auto, stable: yes, by: the item itself>
completion inside < >: by, method, order, stable
go to definition of double: line 1
after fixing the typo: no mistakes
mistake on line 6: less doesn't keep this promise when n is 0: it gives back -1.
WANT
cd "$work"
timeout 60 nvim --headless --clean \
    -c "lua rove_file='$work/main.rv'; rove_path='$rove'; result_file='$work/got.txt'" \
    -c "luafile $here/neovim.lua" </dev/null
if diff -u "$work/want.txt" "$work/got.txt"; then
    echo "ok      rove lsp works in Neovim"
else
    echo "FAILED  rove lsp in Neovim (above: - expected, + got)"
    exit 1
fi
