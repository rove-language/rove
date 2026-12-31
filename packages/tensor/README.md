# tensor

Fast number arrays that can learn, for Rove. This is the ground floor for
making AI: grids of numbers multiplied on every processor core, automatic
gradients (which way to change each weight to get a better answer), and
the parts neural networks are built from.

For a ready-made language model on top of it, see the `llm` package.

```rove
use tensor

let x = tensor.from([[1, 2], [3, 4]])
tensor.show(tensor.multiply(x, x)) <digits: 0>
print(tensor.to_list(x * 2 + 10))
```

```output
shape [2, 2]
[[7, 10],
 [15, 22]]
[[12, 14], [16, 18]]
```

`+`, `-`, `*` and `/` work on every number at once, and either side can be
a plain number or list. `multiply` is for grids multiplied as grids.

## Learning

A **weight** is a tensor that learns. You work out how wrong the answer is,
as one number (the loss). `backward` finds which way to change every weight,
and `improve` changes them a little. Here a program works out two hidden
numbers from examples:

```rove
use tensor

let questions = tensor.from([[1, 2], [3, 4], [5, 1]])
let answers = tensor.from([[8], [18], [13]])     # 2 of the first and 3 of the second
let guess = tensor.weights([2, 1])

for i in 1...1000:
    let miss = tensor.multiply(questions, guess) - answers
    tensor.backward(tensor.mean(miss * miss))
    tensor.improve([guess]) <rate: 0.05>
tensor.show(guess) <digits: 2>
```

```output
shape [2, 1]
[[2.00],
 [3.00]]
```

A tensor frees its memory by itself, once nothing uses it. Call `backward`
once for each loss: it lets go of how the loss was made as it works. When
a model is used and isn't learning, `tensor.fixed(fn() = answer(x))` skips
the remembering, which is faster, and `dropout` changes nothing in it.

If the gradients stop being ordinary numbers (a loss that grew without end,
or a division by 0), `improve` stops before it spoils the weights.

## What there is

| For | Functions |
| --- | --- |
| making | `from`, `filled`, `random_numbers`, `weights`, `learn` |
| reading | `show`, `to_list`, `number_in`, and `t.shape` |
| maths | `+ - * /` (or `plus`, `minus`, `times`, `divide`), `power`, `exp`, `log`, `sqrt`, `abs` |
| comparing | `larger`, `smaller`, `clamp`, `above`, `below`, `equal`, `choose` |
| grids | `multiply`, `transpose`, `reshape`, `part`, `stack`, `stack_all` |
| adding up | `total`, `mean`, `total_along`, `mean_along`, `top`, `largest`, `smallest`, `largest_along`, `smallest_along`, `biggest` |
| networks | `linear`, `layer`, `relu`, `gelu`, `silu`, `tanh`, `sigmoid`, `softmax`, `normalize`, `rms_normalize`, `rotary`, `lookup`, `attend`, `dropout`, `loss` |
| learning | `backward`, `gradient`, `improve`, `examples` |
| running | `fixed`, `memory`, `use_cores` |
| files | `save`, `load` (safetensors, which Python tools read too), `load_numpy`, `save_numpy` (NumPy's `.npy`), `load_csv` |

The names match the `data` package, which does the same maths on plain
lists. `rove settings` and the comments in `tensor.rv` describe each one.

## Good to know

- Numbers are 32-bit decimals, as in most AI tools, so they carry about 7
  digits. Whole numbers are exact up to 16 million.
- The fast loops are C (`tensor.h` and `tensor_loops.h`), so this package
  works in programs, not in web pages. It uses every processor core: on 4
  cores, training a small GPT-2 takes about as long as PyTorch (67 to 88 ms
  a step against 75 to 90). There is no graphics card (GPU) support yet.
- `attend` does attention in one step, heads included (`<heads: 4>`), so
  there's no reshaping or swapping around it. `<key_heads: 2>` lets
  several query heads share keys and values, as Llama and Qwen do. With
  fewer queries than keys, the queries are the last places, so a model
  can keep its keys and values and write one token at a time.
- `linear(x, weight)` takes the weight as `[out, in]`, the way PyTorch's
  `nn.Linear` and Hugging Face files store it; `layer` takes `[in, out]`.
- `load` reads F64, F32, F16, BF16 and whole numbers (I64 to U8, BOOL), and
  `save` writes F32. `load_numpy` reads the same kinds from `.npy` files.
- `top(t, count)` gives the positions of the largest numbers, like
  `torch.topk`'s indices.
- `load_csv(path)` gives `{"names": [...], "numbers": tensor}`;
  `<names: no>` when the file has no heading line.
- Comparisons give 1 or 0, and `choose(test, yes, no)` picks from `yes`
  where the test is 1, like `torch.where`.
- `rove test tensor.rv` checks every gradient against a measured one.

Copyright 2026 The Rove Project Developers. Licensed under the
[Apache License 2.0](LICENSE-APACHE).
