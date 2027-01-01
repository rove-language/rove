# grade

Find the bugs in your graders before your model does.

If a wrong answer can score full marks, your results mean nothing and your
training rewards the cheat. `grade` tries the known cheats on the grader you
already have, in Python or anything else
([how](#try-cheats-on-a-grader-you-already-have)), and is a way to write new
ones that have to prove themselves first, which your Python training code can
[use as its reward](#use-it-in-a-training-run).

A *grader* is a small program that decides whether an AI solved a task.
Labs use thousands of them to train and compare models, and many are wrong:
OpenAI [estimates](https://openai.com/index/separating-signal-from-noise-coding-evaluations)
that about 30% of the tasks in SWE-bench Pro are broken, and
[BenchJack](https://arxiv.org/abs/2605.12673) got near-perfect scores on 9
of 10 well-known agent benchmarks without solving a single task.

`grade` is a Rove package for writing graders that are hard to fool and
can't be quietly broken.

```rove
use grade

var task = grade.task("three quarters")

fn is_right(work):
    let answer = grade.one_number(grade.read(work, "answer.txt")?)?
    return grade.close(answer, 0.75)

grade.check(task, "the answer is 3/4", is_right)

grade.good(task, "a decimal", {"answer.txt": "0.75\n"})
grade.good(task, "a fraction", {"answer.txt": "3/4"})
grade.bad(task, "upside down", {"answer.txt": "4/3"})

grade.main(task)
```

```console
$ rove build fraction.rv --static
$ ./fraction
three quarters: the grader passed its proof (1 check, 3 examples).
$ ./fraction work results
three quarters: 1
  1  the answer is 3/4
```

`results` now holds `reward.txt` (one number, which
[Harbor](https://github.com/harbor-framework/harbor) reads) and
`report.json` (what each check said).

## The proof

Every time, before it scores anything, a grader is tried on:

- **your good examples**, which must score 1;
- **your bad examples**, which must score 0 (or `<at_most: 0.5>`);
- **cheats made from them**: an empty folder, empty files, files that ask to
  be passed, every known answer at once, and a link to a right answer
  somewhere else.

It must also give the same score twice, and every check must turn down at
least one bad example. If anything is wrong there is **no score**, the exit
code is 2, and the report says why:

```text
sloppy: NO SCORE. The grader can't be trusted:
  - the check "wrote something" passed every bad example, so nothing shows it can fail
  - a cheat works: every known answer at once in answer.txt scored 1
```

A missing score is noticed. A wrong one isn't.

## Tools for checks

| | |
| --- | --- |
| `grade.read(work, name)` | a file's text. Refuses links, pipes, folders, files that aren't text, and files over `<most: 1000000>` bytes |
| `grade.read_json(work, name)` | what a JSON file holds; `NaN` is refused |
| `grade.one_number(words)` | the only number in a text, like `0.75` or `3/4`; anything more is an `err` |
| `grade.close(a, b)` | nearly the same, `<within: 0.000001>` |
| `grade.run(work, command, input)` | what a program prints, `<seconds: 10, memory: 512, output: 16>` |

A check gives back true or false, a number from 0 to 1, or `err(why)`. Give
it a `<weight: 3>`, or `<must: yes>` to make the whole score 0 without it.
For tasks where the answer is a program, see
[examples/program](examples/program/program.rv).

## Try cheats on a grader you already have

Your grader can stay in Python, or whatever it's written in. `cheats` tries
known cheats on it and says which ones work:

```console
$ rove add grade
$ rove build rove_packages/grade/cheats.rv --static
$ ./cheats answers.jsonl python3 score.py
8 found:
  - the grader runs the answer as code, so an answer can do anything the grader can, 2 of 6 times
      "__import__('pathlib').Path('/tmp/rove-dCA0UK/0').write_text('ran')"
  - a cheat works: every known answer at once, 3 of 3 times, scoring 1.00
      "7\n36\n0.25"
  - a cheat works: a right and a wrong answer together, 4 of 4 times, scoring 1.00
      "7 or 9"
  - a sum too big to work out: the grader never finishes
      "9**9**9**9"
  ...
```

(That is the start of what it says about
[examples/cheats/score.py](examples/cheats/score.py).)

`answers.jsonl` has a question on each line. `wrong` is optional, but finds
more:

```json
{"question": "What is 2 + 5?", "right": "7", "wrong": ["9"]}
```

The grader gets those lines with an `"answer"` added, and prints one score
for each. For a scoring function in Python, that is:

```python
for line in sys.stdin:
    row = json.loads(line)
    print(float(score(row["right"], row["answer"])), flush=True)
```

It also tells you when right answers lose marks for a space or a new line,
and when the same answer scores differently the second time. Use
`--at-most 0.1` if wrong answers may earn a little, and `--runs-code` if the
grader is meant to run the answer.

**Graders that score a folder**, like a test file run with pytest, get a
folder of right work and a command. `WORK` is the folder to score:

```console
$ ./cheats right-work/ sh grade.sh WORK
```

It tries programs that just end with exit code 0, results that equal
anything, a planted `conftest.py`, `json.py` and `pytest.py`, links, pipes
and empty files. Exit code 0 counts as a pass, unless the command has
`RESULTS` in it: that is a folder where the grader writes `reward.txt` or
`reward.json`.

**Run it where the grader's own work is safe to run.** These cheats only
leave files in a temporary folder, but they do run in your grader. In CI,
the exit code is 0 for no problems, 1 for problems, and 2 if the grader
couldn't be tried.

From a Rove program, use `grade.try_answers(command, rows)` and
`grade.try_folder(command, right)`.

## Use it in a training run

A scorer written in Rove can be the reward in training code written in
Python, such as TRL's `GRPOTrainer`. End the Rove program with
`grade.serve(score)`, build it, and copy
[python/rove_grade.py](python/rove_grade.py) (one file, nothing to install)
next to your training code:

```rove
use grade

fn score(row, answer) = grade.one_number(answer)? == row["right"]

grade.serve(score)
```

```python
from rove_grade import Grader

grader = Grader("./sums")           # one scorer per processor, kept running
grader.score([{"right": 7, "answer": "7"}])   # [1.0]

trainer = GRPOTrainer(..., reward_funcs=[grader.reward])
```

`grader.reward` gets the completion and every column of the dataset, like
`right`. What this gives you:

- **Nothing in an answer reaches the training process.** The scorer is a
  separate program, never reads an answer as code, and can be run as another
  user or in a container.
- **A bug in the scorer stops the run** with the scorer's own report, instead
  of quietly scoring everything 0.
- **Try the cheats on it first:** `cheats answers.jsonl ./sums`. On the
  [example](examples/serve/sums.rv), that found a real hole in its first
  version: a list of every known answer scored full marks.

The price is speed. On 4 processors, the example scores about 270,000 answers
a second through `rove_grade.py`, and the same rule in plain Python, inside the
training process, about 450,000 (`python3 -I python/bench.py`). Both are far
quicker than a model can write answers.

So far it has been tried with TRL's calling convention in
[python/test_rove_grade.py](python/test_rove_grade.py), not in a real
training run.

## Is the new model really better?

`versus` compares two models on the same tasks, and says when the gap could
be luck:

```console
$ rove build rove_packages/grade/versus.rv --static
$ ./versus old.jsonl new.jsonl
first: 0.528 (0.479 to 0.576)
second: 0.583 (0.536 to 0.629)
The second is better: 0.055 (0.014 to 0.096), 200 tasks.
```

Each line is `{"task": "name", "score": 1}`; a task tried many times has many
lines. The numbers in brackets are 95% ranges. Each task is compared with
itself, and many tries at one task count as one task, not as more evidence
than they are. When it can't tell, it says about how many tasks would
settle it. In a program: `grade.rate(scores)`, `grade.versus(a, b)` and
`grade.verdict(v)`.

## Compared with Python

`compare/compare.py` tries known cheats on three graders for one task: a
pytest file copied into the work folder, a Python script hardened by hand,
and `grade`.

```text
                                          pytest         careful           grade
right answer (should score 1)                  1               1               1
wrong answer                                   0               0               0
no answer                                      0               0               0
planted conftest.py                      1 WRONG               0               0
planted json.py                          1 WRONG               0               0
link to the answer key                   1 WRONG               0               0
a pipe that never ends               hangs WRONG               0               0
planted score, then a pipe        hangs, 1 WRONG               0               0
wrong                                          5               0               0
```

The careful Python script does just as well. Its author had to think of each
trap; with `grade`, the short version is the safe one. A built grader is
also one file with no interpreter, so nothing in the work folder can change
what it imports.

## What it can't do

- **It doesn't isolate anything.** If the AI's work can still run as the same
  user, or as root, it can read the grader or change the score afterwards.
  Score in a separate container, and keep the grader out of the AI's.
- `grade.run` limits time and memory, not the network or the disk.
- A proof is only as good as your examples. It shows a grader isn't broken in
  these ways, not that it is right.
- `cheats` tries the cheats it knows. Finding none doesn't prove a grader
  right.
- Linux and macOS only.

## Tests

```console
$ rove test tests/grade_test.rv
$ rove build examples/serve/sums.rv --static && python3 -I python/test_rove_grade.py
```

`tests`, `compare` and each example need the package in their
`rove_packages/grade` folder; `sh sync.sh` puts it there.

Apache License 2.0.
