# `tensor`: number arrays that can learn

A tensor is a list, a grid or a block of numbers, kept in one piece of memory so maths on all of them at once is fast. It also remembers how it was made, so it can work out which way to change each weight to make a result smaller. That is all a neural network needs to learn.

```text
use tensor

let x = tensor.from([[1, 2], [3, 4]])
tensor.show(x * 10 + 1)

let w = tensor.weights([2, 1])
for step in 1...200:
    let miss = tensor.multiply(x, w) - tensor.from([[5], [11]])
    tensor.backward(tensor.mean(miss * miss))
    tensor.improve([w]) <rate: 0.05>
```

+ - * and / work on every number at once, and either side can be a plain number or list. For grids multiplied as grids, there's multiply. A tensor frees its memory by itself, once nothing uses it.

The maths is in tensor.h, in C, and uses every processor core. So this package works in programs, but not in a web page.

## Types

### `tensor.Tensor`

A tensor: its shape, and where C keeps its numbers. [] is the shape of a single number, [3] of a list of 3, [2, 3] of 2 rows with 3 columns.

```text
shape: list
data
+ = plus
- = minus
* = times
/ = divide
```


## Functions

### `tensor.from(values)`

A tensor from a number, a list of numbers, or lists inside lists, which must all be the same length: tensor.from([[1, 2], [3, 4]]).

### `tensor.filled(shape, value)`

A tensor with this shape and the same number everywhere: tensor.filled([2, 3], 0).

### `tensor.random_numbers(shape) <kind: even | bell = even, low: number = 0, high: number = 1>`

Random numbers in this shape: evenly spread from <low:> to <high:>, or in a bell shape around 0, reaching about <high:>, with <kind: bell>. random.seed(n) first makes them the same every run.

### `tensor.weights(shape) <start: random | zeros | ones = random, spread: number = 0.02>`

Weights: numbers that learn. They start small and random, in a bell shape of size <spread:>, or all 0 or 1 with <start: zeros> or <start: ones>.

### `tensor.learn(t)`

Make a tensor a weight, so that it learns. Gives back the same tensor.

### `tensor.number_in(t)`

The number in a tensor that holds just one, like a loss.

### `tensor.to_list(t)`

The numbers as plain Rove lists, in the tensor's shape.

### `tensor.show(t) <digits: number = 4, items: number = 8>`

Print a tensor: its shape, and its numbers to <digits:> places. Only the first <items:> along each dimension are shown.

### `tensor.plus(a, b)`

a + b

### `tensor.minus(a, b)`

a - b

### `tensor.times(a, b)`

a * b, number by number. For grids multiplied as grids, see multiply.

### `tensor.divide(a, b)`

a / b

### `tensor.power(t, p)`

Every number to the power p: tensor.power(t, 2) squares them.

### `tensor.exp(t)`

e to the power of every number.

### `tensor.log(t)`

The natural logarithm of every number.

### `tensor.sqrt(t)`

The square root of every number.

### `tensor.abs(t)`

Each number without its sign.

### `tensor.relu(t)`

Every number bent, which is what lets a network learn more than straight lines. relu turns negative numbers into 0; gelu does so smoothly.

### `tensor.gelu(t)`



### `tensor.silu(t)`

x * sigmoid(x), the smooth step Llama and most new models use (SiLU, or swish).

### `tensor.tanh(t)`

Every number squeezed: tanh to between -1 and 1, sigmoid to between 0 and 1.

### `tensor.sigmoid(t)`



### `tensor.larger(a, b)`

The larger of each pair of numbers, and the smaller. Either side can be a plain number, like larger(t, 0).

### `tensor.smaller(a, b)`



### `tensor.clamp(t, low, high)`

Each number kept between low and high.

### `tensor.above(a, b)`

1 where the first number is above the second (or below, or equal), and 0 elsewhere. These don't carry gradients.

### `tensor.below(a, b)`



### `tensor.equal(a, b)`



### `tensor.choose(test, yes, no)`

Where test isn't 0, the number from yes, and elsewhere the one from no. Any of the three can be a plain number, and they're stretched to fit.

### `tensor.multiply(a, b)`

Two grids multiplied: rows of a times columns of b. With more dimensions, the last two are the grids, and the ones before them count grids.

### `tensor.linear(x, weight, shift = nothing)`

x times a weight kept as [out, in], the way PyTorch's nn.Linear and Hugging Face's model files keep it, plus a shift for each output if one is given. The same as layer(x, transpose(weight), shift), without the copy.

### `tensor.layer(a, b, shift)`

multiply(a, b), plus a shift for each column: one layer of a network.

### `tensor.transpose(t) <first: number = -2, second: number = -1>`

Two dimensions swapped: the last two, or the ones you name. -1 is the last.

### `tensor.reshape(t, shape)`

The same numbers in another shape. One size can be -1: whatever is left.

### `tensor.part(t, start, end) <along: number = 0>`

Items from `start` up to (not including) `end` along a dimension: the first one, or the one <along:> names.

### `tensor.stack(a, b) <along: number = 0>`

Two tensors joined, one after the other, along a dimension.

### `tensor.stack_all(tensors) <along: number = 0>`

Tensors joined one after another along a dimension: stack, for a list of any length.

### `tensor.total(t)`

All the numbers added up.

### `tensor.mean(t)`

The average of all the numbers.

### `tensor.total_along(t, dimension)`

Added up along one dimension, which stays, with size 1.

### `tensor.mean_along(t, dimension)`

The average along one dimension, which stays, with size 1.

### `tensor.top(t, count)`

The positions of the count largest numbers in each line of the last dimension, largest first, like torch.topk's indices. Their numbers are lookup(reshape(t, [-1, 1]), top(t, count)) for one line.

### `tensor.largest_along(t, dimension)`

The largest number along a dimension, which stays with size 1, like total_along. And the smallest.

### `tensor.smallest_along(t, dimension)`



### `tensor.largest(t)`

The largest number of all, and the smallest, as tensors holding one number.

### `tensor.smallest(t)`



### `tensor.biggest(t)`

The position of the biggest number in each line of the last dimension.

### `tensor.softmax(t) <scale: number = 1, ahead: yes | no = yes>`

Scores as chances: each line of the last dimension becomes positive and adds up to 1. The scores are multiplied by <scale:> first. In a grid of scores, <ahead: no> lets row i use only columns 0 to i, so a place in a text can't look at what comes after it.

### `tensor.lookup(table, ids)`

The rows of a table with these numbers: how a model turns words into numbers it can work with.

### `tensor.normalize(t, gain, shift)`

Each line of the last dimension brought to average 0 and spread 1, then times `gain`, plus `shift`, which are weights. It keeps a deep network's numbers from growing out of hand.

### `tensor.rms_normalize(t, gain) <tiny: number = 0.000001>`

RMS norm, as Llama uses: each line of the last dimension divided by the square root of its average square, then times `gain`, a weight. <tiny:> keeps it from dividing by 0.

### `tensor.rotary(t) <heads: number = 1, base: number = 10000, start: number = 0>`

Rotary positions (RoPE), as Llama uses, on queries or keys of shape [..., places, size]: in each of <heads:> parts, pairs of numbers are turned by an angle that grows with the place, so attention can tell how far apart two places are. <start:> is the place of the first one, and <base:> how slowly the angles grow.

### `tensor.loss(scores, answers)`

How wrong the scores are, as one number to make smaller. `answers` has the right position for each line of scores (-1 to skip a line). It is 0 when the model is sure and right.

### `tensor.dropout(t, chance)`

Turn a random share of the numbers into 0, while learning, so a model doesn't lean too hard on any one of them. Inside `fixed` it changes nothing.

### `tensor.attend(queries, keys, values) <ahead: no | yes = no, heads: number = 1, key_heads: number = 0>`

Attention: each place in a text looks at the places before it, and takes from the ones whose key fits its query. The shapes are [..., places, size]. With <ahead: yes> it can look at the places after it too. With <heads: n> the last size is cut into n parts that each attend on their own, and the answers are put side by side again. It's all done in one step, which is faster and uses less memory than doing it with multiply and softmax.

With fewer queries than keys, the queries are for the last places, so a model writing one token at a time can keep the keys and values it made.

Keys and values can have fewer heads than queries, each shared by a few query heads, which saves memory: say how many with <key_heads:>.

### `tensor.backward(t)`

Work out, for every weight a loss was made from, which way to change it. How the loss was made is forgotten then, so its memory can be freed: call this once for each loss.

### `tensor.gradient(t)`

A weight's gradient: how fast the loss grows as each number in it does.

### `tensor.improve(weights) <method: adam | simple = adam, rate: number = 0.001, decay: number = 0, limit: number = 1>`

Change each weight a little to make the loss smaller, and forget the gradients. <method: adam> picks a step for each number by itself, and <method: simple> just follows the gradient. <rate:> is how big a step, <decay:> pulls grids of weights towards 0, and <limit:> shrinks the whole step when the gradients together are bigger than it (0 for no limit). Gives back how big the gradients were. If they aren't numbers any more, it stops, before a single weight is spoiled.

### `tensor.fixed(f)`

Run a function without remembering how its tensors are made: faster, and with less memory, when a model is used and isn't learning.

### `tensor.memory()`

How much memory tensors use now: {"tensors": 12, "bytes": 48000}. Ones that nothing uses any more count until Rove next frees memory, which it does by itself.

### `tensor.use_cores(n)`

How many processor cores to use. All of them, unless you say.

### `tensor.examples(t, count, length)`

`count` pieces of `length` numbers from random places in a long flat tensor, and for each number the one that comes next, as [pieces, next].

### `tensor.save(path, tensors, notes = {})`

Save tensors, by name, in a safetensors file, which Python and other tools read too. `notes` is a dictionary of text to keep with them.

### `tensor.load(path)`

Load a safetensors file: {"tensors": {name: tensor}, "notes": {...}}.

### `tensor.load_numpy(path)`

Load one array from a NumPy .npy file (np.save writes them). It can hold decimals, whole numbers or true/false; they all become 32-bit decimals.

### `tensor.save_numpy(path, t)`

Save a tensor as a NumPy .npy file, of 32-bit decimals, for np.load.

### `tensor.load_csv(path) <names: yes | no = yes>`

Read a CSV file of numbers: {"names": the first line's names, "numbers": a tensor with a row for each line}. With <names: no> the first line is numbers too. An empty cell is an error, so missing data isn't silently 0.


---

*This page is made from the comments in `tensor.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/tensor). Add it with `rove add tensor`. Read the file itself for every detail.*
