# Building AI models in Rove: a guide for AI assistants

For an AI assistant (or a person) writing Rove code that makes neural
networks. It covers the `tensor` and `llm` packages, and what goes wrong
when you write them from habit in Python. For the language itself, read
Rove's `llms.txt`. Run `rove check FILE.rv` after every change: it finds
mistakes before the program runs and says how to fix them.

## Which package

- Train a GPT on some text and write with it: `llm`. Five calls:
  `llm.new`, `train`, `write`, `save`, `load`.
- Run or fine-tune a Hugging Face Llama, Qwen 2, Mistral or SmolLM folder:
  `llm.open(folder)`, then the same `write` and `train`.
- Any other network: `tensor`.
- Statistics or tables: `data`, not these.

## From PyTorch to Rove

| PyTorch | Rove |
| --- | --- |
| `torch.tensor(x)` | `tensor.from(x)` |
| `torch.randn(n, m) * 0.02`, as a `Parameter` | `tensor.weights([n, m]) <spread: 0.02>` |
| `a + b`, `a - b`, `a * b`, `a / b` | the same |
| `a @ b` | `tensor.multiply(a, b)` |
| `nn.Linear`, `F.linear(x, w, b)` | `tensor.linear(x, w, b)`; w is `[out, in]`, as PyTorch stores it |
| `x @ w + b` with w `[in, out]` | `tensor.layer(x, w, b)` |
| `x.transpose(1, 2)` | `tensor.transpose(x) <first: 1, second: 2>` |
| `x.view(a, -1)` | `tensor.reshape(x, [a, -1])` |
| `x[:, 2:5]` | `tensor.part(x, 2, 5) <along: 1>` |
| `torch.cat([a, b], 1)` | `tensor.stack(a, b) <along: 1>` |
| `torch.cat(list, 1)` | `tensor.stack_all(list) <along: 1>` |
| `torch.where(test, a, b)` | `tensor.choose(test, a, b)` |
| `a > b`, `a < b`, `a == b` (as 1 and 0) | `tensor.above(a, b)`, `tensor.below(a, b)`, `tensor.equal(a, b)` |
| `torch.maximum(a, b)`, `torch.minimum(a, b)` | `tensor.larger(a, b)`, `tensor.smaller(a, b)` |
| `x.clamp(lo, hi)`, `x.abs()` | `tensor.clamp(x, lo, hi)`, `tensor.abs(x)` |
| `x.amax(1, keepdim=True)`, `x.max()` | `tensor.largest_along(x, 1)`, `tensor.largest(x)` |
| `x.topk(k).indices` | `tensor.top(x, k)` |
| `x.sum()`, `x.mean()` | `tensor.total(x)`, `tensor.mean(x)` |
| `x.sum(1, keepdim=True)` | `tensor.total_along(x, 1)` |
| `x.argmax(-1)` | `tensor.biggest(x)` |
| `nn.Embedding` | `tensor.lookup(table, ids)` |
| `F.layer_norm` | `tensor.normalize(x, gain, shift)` |
| `F.gelu(x, approximate="tanh")` | `tensor.gelu(x)` |
| `F.silu(x)` | `tensor.silu(x)` |
| `nn.RMSNorm`, `LlamaRMSNorm` | `tensor.rms_normalize(x, gain) <tiny: 0.000001>` |
| rotary embeddings (RoPE, `rotate_half`) | `tensor.rotary(x) <heads: 8, base: 10000>` |
| grouped-query attention (`repeat_kv`) | `tensor.attend(q, k, v) <heads: 8, key_heads: 2>` |
| `F.scaled_dot_product_attention(q, k, v, is_causal=True)` | `tensor.attend(q, k, v)` |
| heads: `view`, `transpose`, attention, `transpose`, `view` | `tensor.attend(q, k, v) <heads: 4>` on `[batch, places, width]`: no reshaping |
| `F.cross_entropy(scores, answers)` | `tensor.loss(scores, answers)`; -1 skips an answer |
| `loss.backward()` | `tensor.backward(loss)` |
| `clip_grad_norm_`, `opt.step()`, `opt.zero_grad()` | `tensor.improve(weights) <rate: 0.001>` does all three |
| `with torch.no_grad():` | `tensor.fixed(f)` |
| `loss.item()` | `tensor.number_in(loss)` |
| `x.tolist()` | `tensor.to_list(x)` |
| `np.load(p)`, `np.save(p, x)` | `tensor.load_numpy(p)`, `tensor.save_numpy(p, x)` |
| `safetensors.torch.load_file(p)` | `tensor.load(p)` |
| `pd.read_csv(p).values` | `tensor.load_csv(p)["numbers"]` |
| `AutoModelForCausalLM.from_pretrained(dir)` | `llm.open(dir)` |
| `AutoTokenizer.from_pretrained(dir)` | `llm.tokenizer_file(dir + "/tokenizer.json")`, then `llm.encode`, `llm.decode` |

## Rules

1. **`*` works number by number.** Grids multiplied as grids are
   `tensor.multiply(a, b)`; there is no `@`.
2. **There are no methods.** Write `tensor.mean(x)`, not `x.mean()`. The
   only thing after a dot is `x.shape`.
3. **Memory is freed by itself.** There's nothing to call, and no `del`.
4. **Call `backward` once for each loss.** To learn from two losses, add
   them first: `tensor.backward(a + b)`.
5. **`fixed` takes a function:** `tensor.fixed(fn() = answer(x))`. `fn() = ...`
   holds one expression, so write anything longer as a named `fn`, which
   can be inside another function.
6. **`improve` limits the gradients to a size of 1.** `<limit: 0>` turns
   that off. `<decay:>` skips weights with one dimension.
7. **Shapes are lists**, `[]` for a single number. Sizes match from the
   right, as in NumPy.
8. **`random.seed(n)`** (after `use random`) makes a run repeatable.
9. **No GPU and no web pages.** Training works best up to a few million
   weights; models of a few hundred million run and fine-tune, slowly.

## A whole network

It learns when exactly one of two inputs is on. Copy its shape: weights in
a list, `answer` as a function, and a loop.

```rove
use tensor
use random

random.seed(1)
let inputs = tensor.from([[0, 0], [0, 1], [1, 0], [1, 1]])
let answers = [0, 1, 1, 0]

let hidden = tensor.weights([2, 8]) <spread: 1>
let hidden_shift = tensor.weights([8]) <start: zeros>
let out = tensor.weights([8, 2]) <spread: 1>
let out_shift = tensor.weights([2]) <start: zeros>
let weights = [hidden, hidden_shift, out, out_shift]

fn answer(x):
    let middle = tensor.tanh(tensor.layer(x, hidden, hidden_shift))
    return tensor.layer(middle, out, out_shift)

var last = 0
for i in 1...300:
    let loss = tensor.loss(answer(inputs), answers)
    tensor.backward(loss)
    tensor.improve(weights) <rate: 0.05>
    last = tensor.number_in(loss)
print("learned:", last < 0.05)
print(tensor.to_list(tensor.biggest(answer(inputs))))
```

```output
learned: true
[0, 1, 1, 0]
```

## When it doesn't learn

- The loss jumps up, or `improve` stops because "the gradients aren't ordinary
  numbers any more": lower `<rate:>` by 3 to 10 times. The weights are still
  as they were before that step.
- The loss doesn't move: check that every weight is in the list given to
  `improve`, and print `tensor.show(tensor.gradient(w))` after `backward`.
- `llm.train` shows the loss falling but `on unseen text` rising: the model
  is memorising. Use more text, `<dropout: 0.2>`, or a smaller `<size:>`.
- A new model's loss should start near the natural logarithm of the number
  of tokens (4.2 for 65). Much higher means the weights start too big.
