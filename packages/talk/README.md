# talk

Ask AI models from a Rove program, and show their answers as they're written.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add talk
```

That puts a copy in `rove_packages/talk/`, where you can read it and even change it. Then `use talk` in your program.

## Using it

```rove
use system
use talk

let model = talk.anthropic(system.env("ANTHROPIC_API_KEY"))

match talk.ask(model, "Name three rivers in Kerala."):
    ok(answer) => print(answer.words)
    err(why) => print("no answer: {why}")
```

`talk.anthropic` is for Anthropic's models. `talk.compatible` is for everything that speaks the way OpenAI's chat completions do, which many companies and programs do, also ones that run a model on your own computer. `talk.practice` answers without any account, for tests and for working on the rest of your program.

[terminal.rv](terminal.rv) is a whole program: it talks with a model in the terminal, which can read the files in the folder it's started in.

### In a web app

A long answer takes a minute, and a server can't stand still for that long. `talk.begin` goes on at once, and `harbor.follow` listens while everyone else is served:

```rove
fn ask(request):
    let question = request.form["question"]
    talk.begin(model, question, harbor.follow, fn(answer, piece) = harbor.send_all(room, {"piece": piece, "done": answer.ended}))?
    return "It's writing."
```

`talk.cancel(answer)` stops one early. What it said until then stays in `answer.words`.

### A conversation, and pictures

```rove
talk.ask(model, [
    {"role": "user", "content": "What's in this picture?", "pictures": ["cat.png"]},
    {"role": "assistant", "content": "A cat on a roof."},
    {"role": "user", "content": "What color is it?"},
], "Answer in one sentence.")
```

The last value is what the model should know, and how it should answer, whatever is asked.

### Tools

A tool is a function of yours that a model may ask for:

```rove
let weather = talk.tool("weather", "The weather in a city now", {"city": "Like Pune"}, fn(asked) = weather_in(asked["city"]))
let answer = talk.ask(model, "Do I need an umbrella in Pune?", "", [weather])?
```

What a model reads can talk it into asking for something else, so a tool should only do what the person asking is allowed to do.

### When it goes wrong

`talk.ask` gives err(why), and `talk.begin` puts it in `answer.problem`: the key wasn't accepted, the company is too busy, the answer broke off, or the model wouldn't answer. When an answer reached its limit, `answer.cut_short` is true.

### Good to know

- Keys are never in what a program prints, and never in the list of running programs that everybody on a computer can see.
- `<most: 4000>` is the most a model may write for one answer, in tokens, about three quarters of a word each. `<effort: low>` makes it think less first.
- `talk.cost(answer)` is in dollars, at the prices you gave the model.
- It uses `curl`, which macOS, Windows and most of Linux have.
- It has been tried with a stand-in for both kinds of server, not yet with the companies themselves.

### Types

#### `talk.Answer`

An answer, while it's written and after.

| Field | About |
| --- | --- |
| `words: text = ""` | What it has said so far. |
| `ended: bool = false` | True once there is no more to come. |
| `problem: text = ""` | Why it went wrong, or "". |
| `cut_short: bool = false` | True if it reached the model's most before it was done. |
| `read: number = 0` | Tokens read and written, over all of its rounds. read_again is how many of those read were remembered from the last question, which companies charge less for; cost counts them at a tenth. |
| `read_again: number = 0` |  |
| `written: number = 0` |  |
| `used: list = []` | Each time it asked for a tool: {"name", "asked", "told"}. |
| `model: any = nothing` |  |
| `messages: list = []` | From here on it's for talk itself. |
| `about: text = ""` |  |
| `tools: list = []` |  |
| `rounds: number = 0` |  |
| `going: any = nothing` |  |
| `rest: text = ""` | The end of what arrived: a line that isn't whole yet. |
| `blocks: list = []` | The blocks of this round, as they came, and why it stopped. |
| `reason: text = ""` |  |
| `refused: text = ""` |  |


### Functions

#### `talk.anthropic(key, name = "claude-opus-5-6") <most: number = 32000, effort: low | medium | high | usual = usual, price_in: number = 0, price_out: number = 0>`

One of Anthropic's models. The names and prices are on their site.

#### `talk.compatible(address, key, name) <most: number = 0, effort: low | medium | high | usual = usual, price_in: number = 0, price_out: number = 0>`

A model behind an address that works like OpenAI's chat completions. Many companies have one, and so do programs that run a model on your own computer, which need no key:

```text
talk.compatible("https://api.openai.com/v1", system.env("OPENAI_API_KEY"), "gpt-...")
talk.compatible("http://localhost:11434/v1", "", "llama...")
```

#### `talk.practice(says = nothing) <pause: number = 0>`

A model for trying things out. says gets the conversation so far and gives back the answer, which then comes word by word, like a real one. Without it, it repeats what it was told.

```text
talk.practice(fn(messages) = "You said {messages.length} things.")
```

<pause: 0.03> waits that many seconds before each word.

#### `talk.ask(model, messages, about = "", tools = [], hear = nothing)`

Ask, and wait for the whole answer: ok(answer) or err(why).

```text
about   what the model should know and how it should answer, whatever
        is asked ("system prompt")
tools   what it may ask your program for: see tool
hear    gets the answer and each new piece of it, to show them at once:
        fn(answer, piece) = print(piece) <end: nothing>
```

#### `talk.tool(name, about, needs, run)`

A tool. The model reads name, about and needs, and may ask for it as often as it likes. run then gets a dictionary with what it needs, all as text, and gives back what to tell the model: text, or err(why).

```text
let weather = talk.tool("weather", "The weather in a city now", {"city": "Like Pune"}, fn(asked) = weather_in(asked["city"]))
talk.ask(model, "Do I need an umbrella in Pune?", "", [weather])
```

The model chooses what it asks for, and what it has read can sway it. So a tool should only do what the person asking is allowed to do.

#### `talk.begin(model, messages, follow, hear, about = "", tools = [])`

Ask, and go on at once: ok(answer), or err(why) if it couldn't start. hear gets the answer with each new piece of its words, and one last time, with answer.ended true, when it's done. follow is what listens to the connection: harbor.follow in a web app. about and tools are as in ask.

```text
var answer = talk.begin(model, messages, harbor.follow, fn(answer, piece) = harbor.send_all(room, piece))?
```

talk.cancel(answer) ends it early.

#### `talk.cancel(answer)`

Stop an answer. What it has said stays in answer.words, and hear is told that it ended.

#### `talk.cost(answer)`

What an answer cost, in dollars, at the prices its model was made with. What a company had read before counts for a tenth, so it is close, not exact.


---

*This page is made from the comments in `talk.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/talk). Add it with `rove add talk`. Read the file itself for every detail.*

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
