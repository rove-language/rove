# evals

Ask a model many questions, score every answer, and know how far to trust
the result.

```rove
use evals
use grade

let rows = grade.read_rows("sums.jsonl")

fn is_right(row, answer) = grade.one_number(answer)? == row["right"]

let run = evals.run("sums", rows, evals.claude("claude-opus-5-6"), is_right)
print(evals.report(run))
```

`sums.jsonl` has `{"prompt": "What is 2 + 5?", "right": 7}` on each line.

## Why

**A run with holes in it can't pass for a finished one.** If answers are
missing, because the server was busy, a request was refused or your scorer
stopped, there is no score. You get the range it must be in, and why:

```text
No score: 3 of 10 answers are missing. It would be between 0.700 and 1.000.

- 1 missing: refused by the server (400): {"error": "that isn't allowed"}
```

**You never pay twice for an answer.** Each one is saved the moment it
arrives. Start the program again and it asks only what's missing: after a
crash, with more questions, or with some of them changed. Change the scorer
and nothing is asked at all. `sh tests/killed.sh` kills a run of 2,000
questions halfway and shows it.

**Every score has its error margin**, and `evals.compare(old, new)` says when
two models are too close to call.

## Models

| | |
| --- | --- |
| `evals.claude("claude-opus-5-6")` | Claude. The key is in `ANTHROPIC_API_KEY` |
| `evals.chat("MODEL")` | OpenAI. The key is in `OPENAI_API_KEY` |
| `evals.chat("MODEL") <url: "https://api.x.ai/v1", key: "XAI_API_KEY">` | anything else with the chat completions API: xAI, vLLM, Ollama. `<key: "">` sends no key |
| `evals.program("my agent", ["python3", "agent.py"])` | any program that reads the prompt and prints the answer |

A second value goes in every request:
`evals.claude("claude-opus-5-6", {"output_config": {"effort": "high"}})`.
With `<price: "4 20">` (dollars for a million tokens in and out) the report
says what the run cost. `<price: "4 20 0.4 5">` also has the prices of tokens
read from a cache and written to it.

## Running

`evals.run(name, rows, model, score)` saves in `runs/NAME.jsonl`. A row needs a
`"prompt"`: text, or a list of messages. It can have an `"id"`, a `"group"` to
be scored apart, and anything your scorer needs. The scorer gives back true
or false, a number from 0 to 1, or `err(why)` for a wrong answer.

| | |
| --- | --- |
| `<at_once: 20>` | how many requests are open together |
| `<tries: 1>` | ask each question many times |
| `<seconds: 600>` | how long one answer may take |
| `<retries: 5>` | how many times to go back for answers that didn't arrive |
| `<folder: "runs">` | where answers are saved |

`evals.report(run)` also shows the first answers that lost marks. Read them:
that's where broken questions and scorers show up. To try known cheats on
your scorer first, see [grade](https://github.com/rove-language/rove/tree/main/packages/grade).

## What it can't do

- It has been tested against a stand-in server that speaks both APIs, not
  yet against the real ones.
- One question, one answer. For tools and many turns, give it your agent with
  `evals.program`.
- No batch APIs, images or streaming.
- It needs `curl`, version 7.75 or newer. Linux and macOS.

## Tests

```console
$ sh sync.sh ../grade
$ rove test tests/evals_test.rv
$ sh tests/killed.sh
```

Apache License 2.0.
