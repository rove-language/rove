# `talk`: asking AI models

```text
use talk

let model = talk.anthropic(system.env("ANTHROPIC_API_KEY"))
match talk.ask(model, "Name three rivers in Kerala."):
    ok(answer) => print(answer.words)
    err(why) => print("no answer: {why}")
```

A web app shows each piece as it comes, and goes on serving everyone else meanwhile:

```text
talk.begin(model, messages, harbor.follow, fn(answer, piece) = show(answer, piece))
```

It works with Anthropic's models, with every company and program that speaks the way OpenAI's chat completions do (talk.compatible), and with a practice model that needs no account and costs nothing.

Give a model tools, and it can ask your program for things it doesn't know: see talk.tool.

Keys stay out of your program: read them with system.env. They are given to curl through its input, so nobody else on the computer sees them.

## Types

### `talk.Answer`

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


## Functions

### `talk.anthropic(key, name: text = "claude-opus-5-6") <most: number = 32000, effort: low | medium | high | usual = usual, price_in: number = 0, price_out: number = 0>`

One of Anthropic's models. The names and prices are on their site.

### `talk.compatible(address: text, key, name: text) <most: number = 0, effort: low | medium | high | usual = usual, price_in: number = 0, price_out: number = 0>`

A model behind an address that works like OpenAI's chat completions. Many companies have one, and so do programs that run a model on your own computer, which need no key:

```text
talk.compatible("https://api.openai.com/v1", system.env("OPENAI_API_KEY"), "gpt-...")
talk.compatible("http://localhost:11434/v1", "", "llama...")
```

### `talk.practice(says = nothing) <pause: number = 0>`

A model for trying things out. says gets the conversation so far and gives back the answer, which then comes word by word, like a real one. Without it, it repeats what it was told.

```text
talk.practice(fn(messages) = "You said {messages.length} things.")
```

<pause: 0.03> waits that many seconds before each word.

### `talk.ask(model: Model, messages, about: text = "", tools: list = [], hear = nothing)`

Ask, and wait for the whole answer: ok(answer) or err(why).

```text
about   what the model should know and how it should answer, whatever
        is asked ("system prompt")
tools   what it may ask your program for: see tool
hear    gets the answer and each new piece of it, to show them at once:
        fn(answer, piece) = print(piece) <end: nothing>
```

### `talk.tool(name: text, about: text, needs: dict, run: function)`

A tool. The model reads name, about and needs, and may ask for it as often as it likes. run then gets a dictionary with what it needs, all as text, and gives back what to tell the model, or err(why).

```text
let weather = talk.tool("weather", "The weather in a city now", {"city": "Like Pune"}, fn(asked) = weather_in(asked["city"]))
talk.ask(model, "Do I need an umbrella in Pune?", "", [weather])
```

The model chooses what it asks for, and what it has read can sway it. So a tool should only do what the person asking is allowed to do.

### `talk.begin(model: Model, messages, follow: function, hear: function, about: text = "", tools: list = [])`

Ask, and go on at once: ok(answer), or err(why) if it couldn't start. hear gets the answer with each new piece of its words, and one last time, with answer.ended true, when it's done. follow is what listens to the connection: harbor.follow in a web app. about and tools are as in ask.

```text
var answer = talk.begin(model, messages, harbor.follow, fn(answer, piece) = harbor.send_all(room, piece))?
```

talk.cancel(answer) ends it early.

### `talk.cancel(answer: Answer)`

Stop an answer. What it has said stays in answer.words, and hear is told that it ended.

### `talk.cost(answer: Answer)`

What an answer cost, in dollars, at the prices its model was made with. What a company had read before counts for a tenth, so it is close, not exact.


---

*This page is made from the comments in `talk.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/talk). Add it with `rove add talk`. Read the file itself for every detail.*
