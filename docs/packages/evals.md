# `evals`: asking a model many questions, and scores you can trust

```text
use evals
use grade

let rows = grade.read_rows("sums.jsonl")

fn is_right(row, answer) = grade.one_number(answer)? == row["right"]

let run = evals.run("sums", rows, evals.claude("claude-opus-5-6"), is_right)
print(evals.report(run))
```

Every answer is saved in runs/sums.jsonl the moment it arrives. Run the program again and it asks only what's missing, so a crash or a full disk never costs you the answers you paid for, and a changed scorer costs nothing.

If any answer is missing there is no score, only the range it must be in. A run that lost 5% of its answers doesn't look like a finished one.

## Types

### `evals.Run`

A finished run: every answer, and how many were already saved.

```text
name: text
model: Model
answers: list
saved: number
```

### `evals.Answer`

One answer. `ended` is why the model stopped, and `score` is nothing if there's no answer or the scorer failed; `why` says what went wrong.

```text
id: text
attempt: number
row: any
answer: any
ended: text
tokens_in: number
tokens_out: number
seconds: number
score: any
why: text
```

### `evals.Model`

A model to ask. Make one with claude, chat or program.

```text
name: text
kind: text
url: text
key: text
options: dict
command: any
price: any
```


## Functions

### `evals.run(name, rows, model, score) <tries: number = 1, at_once: number = 20, seconds: number = 600, retries: number = 5, folder: text = "runs">`

Ask the model every row's "prompt" (text, or a list of messages) and score the answers. `score` gets the row and the answer, and gives back true or false, a number from 0 to 1, or err(why) for a wrong answer. A row can have an "id" (its place in the list otherwise) and a "group" for the report.

<tries:> asks each question many times. <at_once:> is how many requests are open together, <seconds:> how long one may take, and <retries:> how many times to go back for answers that didn't arrive.

### `evals.claude(name, options = {}) <url: text = "https://api.anthropic.com", price: text = "">`

A Claude model, with the key in ANTHROPIC_API_KEY. `options` goes in every request, like {"output_config": {"effort": "high"}}. <price:> is dollars for a million tokens in and out, like "4 20", to show what a run cost. A third number is the price of tokens read from a cache, and a fourth of those written to it.

### `evals.chat(name, options = {}) <url: text = "https://api.openai.com/v1", key: text = "OPENAI_API_KEY", price: text = "">`

A model behind the chat completions API: OpenAI, or with <url:> and <key:> xAI, vLLM, Ollama and others. <key:> names the environment variable that holds the key; "" sends none.

### `evals.program(name, command)`

Any program that reads the prompt and prints the answer, such as an agent.

### `evals.result(run)`

The average score with its error margin (a grade.Rate), or err(why) if any answer has no score.

### `evals.report(run) <show: number = 5>`

The whole result as text (Markdown): the score, each group, what went wrong, and the first <show:> answers that didn't get full marks. Read those: it's where broken questions and scorers show up.

### `evals.compare(first, second)`

Is the second run better? One sentence, or err(why) if either run has answers missing.

### `evals.missing(run)`

The answers that have no score.

### `evals.scores(run)`

Scores by row id, a list for each. This is what grade.versus takes.

### `evals.cost(run)`

What a run cost in dollars, or nothing if the model has no price. Tokens read from a cache, or written to it, count at their own price if <price:> has one, and otherwise as much as any token in.


---

*This page is made from the comments in `evals.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/evals). Add it with `rove add evals`. Read the file itself for every detail.*
