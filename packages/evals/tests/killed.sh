#!/bin/sh
# Kill a run of 2,000 questions with kill -9 and start it again. The answers
# that had arrived must be kept, and curl must not go on without it.
#   sh tests/killed.sh
cd "$(dirname "$0")/.." || exit 1
rove build examples/sums.rv >/dev/null || exit 1
here=$PWD
work=$(mktemp -d)
cd "$work" || exit 1
ANY_KEY=1 python3 "$here/tests/server.py" port >/dev/null 2>&1 &
server=$!
while [ ! -s port ]; do sleep 0.1; done
url=http://127.0.0.1:$(cat port)
"$here/examples/sums" "$url/v1" m >first 2>&1 &
run=$!
sleep 0.9
kill -9 $run
sleep 1
kept=$(wc -l <runs/sums-m.jsonl)
before=$(curl -s --noproxy '*' "$url")
sleep 1
after=$(curl -s --noproxy '*' "$url")
"$here/examples/sums" "$url/v1" m >second
kill $server
echo "kept $kept answers when it was killed"
[ "$kept" -gt 0 ] && [ "$kept" -lt 2000 ] || { echo "FAILED: it wasn't killed halfway"; exit 1; }
[ "$before" = "$after" ] || { echo "FAILED: questions were still asked after it was killed"; exit 1; }
grep -q "$kept of 2000 answers were saved earlier" second && grep -q "Score: 1.000" second || { echo "FAILED:"; cat second; exit 1; }
echo "ok: the second run asked only the rest"
cd / && rm -r "$work"
