# `llm`: small language models

A language model reads text and learns what tends to come next. Then it can write more, one piece at a time. This package makes the same kind of model as GPT-2, small enough to train on an ordinary computer:

```text
use llm
use files

let text = files.read("stories.txt")
let model = llm.new(text)
llm.train(model, text) <steps: 500>
print(llm.write(model, "Once upon a time"))
llm.save(model, "stories.safetensors")
```

Every choice has a usual value, and a settings tag changes it. The maths comes from the tensor package.

## Types

### `llm.Model`



```text
shape: dict           # layers, heads, width, memory and tokens
weights: dict         # every weight, by the name GPT-2 gives it
tokenizer: Tokenizer
```


## Functions

### `llm.tokenizer(source) <by: characters | pieces = characters, count: number = 512>`

Learn a list of tokens from some text. <by: characters> makes every character a token: simple, and good for small texts. <by: pieces> starts there and joins the pairs seen most, up to <count:> tokens, so common words become one token (byte pair encoding, as GPT-2 does, but starting from characters).

### `llm.tokenizer_file(path)`

A tokenizer from a tokenizer.json file, as Hugging Face models have.

### `llm.encode(t, source)`

Text as a list of numbers.

### `llm.decode(t, ids)`

A list of numbers as text again.

### `llm.new(source) <size: tiny | small | medium = small, layers: number = 0, heads: number = 0, width: number = 0, memory: number = 0, tokens: characters | pieces = characters, count: number = 512>`

A new model for text like this, which hasn't learned anything yet. Pick a <size:>, or set its parts yourself: how many <layers:>, how many <heads:> look back over the text in each, how many numbers <width:> it thinks in, and how many tokens back its <memory:> goes. <tokens: pieces> gives it word pieces rather than characters, <count:> of them.

### `llm.open(folder) <memory: number = 0>`

Open a model folder from Hugging Face (config.json, model.safetensors or its pieces, and tokenizer.json), for the Llama family: Llama, Qwen2, Mistral and SmolLM, and others built the same way. It can write, go on learning, and be saved with llm.save. <memory:> limits how many tokens back it looks, to save time and memory (0 for all the model can).

### `llm.train(model, source) <steps: number = 1000, batch: number = 16, rate: number = 0.002, dropout: number = 0, keep_back: number = 0.1, report: number = 100, length: number = 0>`

Teach the model some text, for <steps:> steps. Each step reads <batch:> random pieces of it and changes every weight a little: by about <rate:>, building up at first and easing off towards the end. The last tenth of the text is kept back, to check on text the model hasn't seen; change that with <keep_back:>. <dropout:> (try 0.1 or 0.2) helps when the text is small. Prints how it's going every <report:> steps (0 for never). Gives back the loss on the text kept back: lower is better.

### `llm.write(model, start) <length: number = 200, heat: number = 0.8, best_of: number = 40, live: no | yes = no>`

Go on from `start`, for <length:> more tokens, and give back all of it. <heat:> is how daring to be: 0 always takes the likeliest token, 1 follows the model's own chances, and more is wilder. <best_of:> picks only among that many of the likeliest (0 for all). <live: yes> also prints the text as it's written. random.seed(n) first makes it the same every run. A model from Hugging Face stops sooner if it says the text is finished.

### `llm.surprise(model, source)`

How surprised the model is by a text, on average for each token: lower means the text is more like what it learned.

### `llm.save(model, path)`

Save the whole model, its tokens too, in one safetensors file. The weights have the names and shapes GPT-2's have, so other tools can use them.

### `llm.load(path)`

Load a model that llm.save made. It can write, or go on learning.

### `llm.scores(model, ids) <dropout: number = 0>`

The model itself. `ids` is a tensor of token numbers, [texts, places]. For every place it gives a score to every token: how likely it is to come next. The shape is [texts, places, tokens].

### `llm.weight_count(model)`

How many numbers the model learns.


---

*This page is made from the comments in `llm.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/llm). Add it with `rove add llm`. Read the file itself for every detail.*
