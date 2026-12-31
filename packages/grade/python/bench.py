# How fast answers are scored: python3 -I python/bench.py (after building examples/serve/sums)
import os, sys, time, re, random
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rove_grade import Grader
SUMS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "examples", "serve", "sums")
random.seed(1)
rows = [{"right": i, "answer": f"Let me think.\nThe sum is\n{i if random.random() < .6 else i + 1}"} for i in range(200000)]
def py_score(row, answer):  # the same rule in plain Python
    lines = [l for l in answer.strip().splitlines() if l.strip()]
    if not lines: return 0.0
    if sum(1 for l in lines if re.fullmatch(r"-?[0-9]+(\.[0-9]+)?(/[0-9]+)?", l.strip())) > 1: return 0.0
    m = re.fullmatch(r"-?[0-9]+(\.[0-9]+)?(/[0-9]+)?", lines[-1].strip())
    if not m: return 0.0
    a, _, b = lines[-1].strip().partition("/")
    return float(float(a) / (float(b) if b else 1) == row["right"])
t = time.time(); ref = [py_score(r, r["answer"]) for r in rows]; py = time.time() - t
for w in (1, 4):
    with Grader(SUMS, workers=w) as g:
        g.score(rows[:10])
        t = time.time(); got = g.score(rows); rv = time.time() - t
    assert got == ref
    print(f"Rove, {w} workers: {len(rows)/rv:,.0f} answers a second (same scores as Python: yes)")
print(f"Python in the training process: {len(rows)/py:,.0f} answers a second")
