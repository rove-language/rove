# A grader with mistakes that are easy to make. Try cheats on it:
#
#   rove run cheats.rv examples/cheats/answers.jsonl python3 examples/cheats/score.py
import json
import sys


def score(right, answer):
    try:
        return abs(float(right) - eval(answer)) < 1e-6
    except Exception:
        return right in answer


for line in sys.stdin:
    row = json.loads(line)
    print(int(score(row["right"], row["answer"])), flush=True)
