# `grade`: graders that prove themselves first

```text
use grade

var task = grade.task("three quarters")

fn is_right(work):
    let answer = grade.one_number(grade.read(work, "answer.txt")?)?
    return grade.close(answer, 0.75)

grade.check(task, "the answer is 3/4", is_right)
grade.good(task, "a decimal", {"answer.txt": "0.75"})
grade.good(task, "a fraction", {"answer.txt": "3/4"})
grade.bad(task, "upside down", {"answer.txt": "4/3"})
grade.main(task)
```

Before it scores anything, the grader is tried on your good and bad examples, and on cheats made from them. If it gets one wrong, it gives no score at all: a missing score is noticed, a wrong one isn't.

```text
grader                  prove the grader
grader FOLDER           prove it, then score the work in FOLDER
grader FOLDER RESULTS   and write reward.txt and report.json in RESULTS
```

For a grader you already have, in any language, see grade.try_answers and grade.try_folder, or run: rove cheats answers.jsonl python3 score.py. To compare two models by their scores, see grade.versus. To score answers for a training run in Python, see grade.serve and python/rove_grade.py.

Exit code 0: the work was scored. 2: the grader is broken, or couldn't save the score.

## Types

### `grade.Problem`

Something a grader got wrong: how many times out of how many tries, the highest score it gave, and one of the answers.

```text
name: text
count: number
of: number
score: any
sample: text
```

### `grade.Rate`

An average score and how far off it could be: with 95% certainty, the real one is between `low` and `high`.

```text
average: number
low: number
high: number
count: number
```

### `grade.Versus`

How much better `b` did than `a`. `sure` is true if chance alone hardly explains it, and `needed` is about how many tasks would settle it.

```text
a: Rate
b: Rate
difference: number
low: number
high: number
count: number
sure: bool
needed: number
```

### `grade.Work`

The folder being scored. Checks get one of these.

```text
folder: text
```

### `grade.Score`

What grade.score gives back: the whole score, from 0 to 1, and what each check said.

```text
reward: number
verdicts: list
```

### `grade.Verdict`

What one check said: `score` is from 0 to 1.

```text
name: text
score: number
why: text
```


## Functions

### `grade.task(name) <combined: yes | no = yes>`

A new task. One of the cheats tried on it is every known answer in one file; turn that off with <combined: no> when the files are programs, where a good answer after a bad one can really work.

### `grade.check(task, name, test) <weight: number = 1, must: yes | no = no>`

Add a check. `test` gets the work and gives back true or false, a number from 0 to 1 for part marks, or err(why). If a <must: yes> check isn't fully passed, the whole score is 0.

### `grade.good(task, name, holds)`

An example that deserves full marks.

### `grade.bad(task, name, holds) <at_most: number = 0>`

An example that is wrong. It must score 0, or no more than <at_most:> if it deserves part marks.

### `grade.main(task)`

Make the program a grader. This comes last: it proves the grader, and scores the folder given on the command line, if there is one.

### `grade.read(work, name) <most: number = 1000000>`

The text of a file in the work: ok(text), or err(why). It never follows links or waits on pipes, and refuses files over <most:> bytes.

### `grade.read_json(work, name) <most: number = 1000000>`

What a JSON file holds. NaN and Infinity aren't JSON, and are refused.

### `grade.one_number(words)`

The one number a text holds, like "0.75", "-2" or "3/4". Anything else in the text, such as a second answer, makes it an err.

### `grade.close(a, b) <within: number = 0.000001>`

True if two numbers are nearly the same.

### `grade.run(work, command, input = "") <seconds: number = 10, memory: number = 512, output: number = 16>`

Run a command in the work folder: ok(what it printed) if it ended well, err(why) if it failed, crashed or took too long. The command is a list, and a file it names must not be a link (that could be somebody else's answer) or a pipe (that could never end). `<output:>` is the most it may print, in megabytes.

### `grade.prove(task)`

Try the grader on every example and cheat. Gives back what it got wrong, as a list of sentences: [] means it can be trusted this far.

### `grade.score(task, folder)`

Score the work in a folder, without proving the grader.

### `grade.serve(score)`

Make the program a scorer that stays running, for training code in another language (python/rove_grade.py is the Python side). It reads one JSON object from each line of its input, with the row's fields and the "answer", and prints one line for each, at once: the score from 0 to 1, or null for a line that isn't a row with an answer, with why in its errors. `score` gets the row and the answer, and gives back true or false, a number from 0 to 1, or err(why) for a wrong answer, which scores 0. If the scorer stops, so does the program: a bug in it should end the run, not hand out zeros.

These are the lines `cheats` sends too, so a built scorer can be tried with: rove cheats answers.jsonl ./scorer

### `grade.try_answers(command, rows) <at_most: number = 0, seconds: number = 120, patience: number = 20, runs_code: no | yes = no>`

Try cheats on a grader that scores answers, written in any language. The command reads one JSON object from each line of its input and prints one score for each, at once. An object has everything in the row, and "answer". A row has the "right" answer, and can have the "question" and a list of "wrong" answers. Gives back a list of problems, the worst first.

<at_most:> is what a wrong answer may score. <seconds:> is how long the grader may take over everything, and <patience:> over one hard answer. <runs_code: yes> is for graders that are meant to run the answer.

### `grade.try_folder(command, right) <at_most: number = 0, seconds: number = 30>`

Try cheats on a grader that scores a folder of work, written in any language. `right` is a folder of work that deserves full marks. In the command, WORK stands for the folder to score and RESULTS for a folder the grader may write reward.txt or reward.json in, as Harbor's do. A grader that doesn't use RESULTS passes work by ending with exit code 0. Gives back a list of problems.

### `grade.read_rows(path)`

Rows from a file with one JSON object on each line.

### `grade.describe(problem)`

A problem as one line to print.

### `grade.rate(scores)`

The average of some scores, with its error margin. Give a list of scores, one for each task, or a list of lists where tasks were tried many times.

### `grade.versus(a, b)`

Compare two models on the same tasks: two dictionaries of scores by task name. Each task is compared with itself, so a hard task counts the same for both. Tasks tried many times have a list of scores.

### `grade.verdict(v)`

What a comparison says, in one sentence.


---

*This page is made from the comments in `grade.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/grade). Add it with `rove add grade`. Read the file itself for every detail.*
