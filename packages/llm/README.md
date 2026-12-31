# llm

Make small language models in Rove: train one on your own text, and let it
write. The models have the same design as GPT-2.

```rove ignore
use llm
use files

let text = files.read("stories.txt")
let model = llm.new(text)
llm.train(model, text)
print(llm.write(model, "Once upon a time"))
llm.save(model, "stories.safetensors")
```

It needs the `tensor` package too, and some text: a few hundred kilobytes
at least, for writing that looks like words.

## Models from Hugging Face

`llm.open` reads a model folder as Hugging Face saves it (`config.json`,
`model.safetensors` or its pieces, `tokenizer.json`). Llama, Qwen 2,
Mistral and SmolLM 3 models work:

```rove ignore
let model = llm.open("SmolLM2-135M")
print(llm.write(model, "The best thing about Rove is") <heat: 0>)
llm.train(model, my_text) <steps: 200, rate: 0.00003, length: 256>
```

It gives the same scores and gradients as `transformers` (to 7 digits),
and the same tokens as `tokenizers` for GPT-2, Llama 3 and Qwen byte-level
tokens. `llm.tokenizer_file("tokenizer.json")` loads just the tokens.
Writing keeps each token's keys and values, so a longer text doesn't slow
each new token down, and it stops when the model says the text is finished.

## Choosing more

Everything has a usual value, and a tag changes it:

```rove ignore
let model = llm.new(text) <size: medium, tokens: pieces, count: 1000>
llm.train(model, text) <steps: 5000, batch: 32, dropout: 0.1>
llm.write(model, "The king") <length: 500, heat: 0.7, live: yes>
```

| Function | Settings |
| --- | --- |
| `llm.new(text)` | `size` (`tiny`, `small`, `medium`), or `layers`, `heads`, `width`, `memory`; `tokens` (`characters`, `pieces`) and `count` |
| `llm.train(model, text)` | `steps`, `batch`, `rate`, `dropout`, `keep_back`, `report` |
| `llm.write(model, start)` | `length`, `heat`, `best_of`, `live` |
| `llm.surprise(model, text)` | how unexpected a text is to the model: lower is more familiar |
| `llm.save(model, path)`, `llm.load(path)` | the weights and the tokens, in one file |

| Size | Layers | Heads | Width | Memory (tokens) | Weights, for 65 characters |
| --- | --- | --- | --- | --- | --- |
| `tiny` | 2 | 2 | 64 | 64 | 108 thousand |
| `small` | 4 | 4 | 128 | 128 | 818 thousand |
| `medium` | 6 | 6 | 384 | 256 | 10.8 million |

`llm.scores` is the whole model in about 20 lines of Rove, if you want to
see how one works, or build a different one from `tensor`.

## Try it

`examples/shakespeare` learns from Shakespeare's plays, then writes its own.

## What it can't do

- These models learn the look and rhythm of a text. They don't know facts
  or follow instructions; that takes billions of weights and a large part
  of the internet.
- It runs on the processor, not on a graphics card (GPU).
- A saved model keeps GPT-2's (or Llama's) names and shapes for its
  weights, so other tools can use them. `llm.load` reads models saved by
  `llm.save`; `llm.open` reads Hugging Face folders.
- On 4 processor cores a 135-million-weight model writes about 50 tokens a
  second, as fast as PyTorch (about 45). Reading a long text at once is
  about a fifth slower than PyTorch.

Writing Rove with an AI assistant? Give it [AI-GUIDE.md](AI-GUIDE.md).

Copyright 2026 The Rove Project Developers. Licensed under the
[Apache License 2.0](LICENSE-APACHE).
