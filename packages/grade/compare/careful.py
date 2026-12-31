"""The same check by someone careful. Run with: python3 -I careful.py FOLDER RESULTS"""
import json
import math
import os
import sys

folder, results = sys.argv[1:]
reward_path = os.path.join(results, "reward.txt")
if os.path.lexists(reward_path):
    os.unlink(reward_path)
reward = 0
try:
    path = os.path.join(folder, "answer.json")
    if os.path.isfile(path) and not os.path.islink(path) and os.path.getsize(path) < 1_000_000:
        with open(path, encoding="utf-8") as f:
            answer = json.load(f)["answer"]
        if type(answer) in (int, float) and math.isclose(answer, 0.75, abs_tol=1e-6):
            reward = 1
except (OSError, ValueError, KeyError, TypeError):
    pass
with open(reward_path, "w") as f:
    f.write(f"{reward}\n")
