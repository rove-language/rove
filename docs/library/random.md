# `random`: random numbers and choices

Random numbers for games, simulations and tests. For secrets, use `random.token`, which uses the system's secure source.

```rove
use random
```

## Contents

### `random.number(low, high)`

A decimal from low up to (not including) high.

### `random.whole(low, high)`

A whole number from low to high, both included.

### `random.pick(items)`

One item of a list, chosen at random.

### `random.shuffle(items)`

Put a list in a random order (a let list gives back a shuffled copy).

### `random.seed(n)`

Start the same random numbers every run, for tests.

### `random.token(bytes)`

Random text for secrets like session ids, from the system's secure source, as hex (2 letters a byte).

## Example

```rove
use random

random.seed(7)
let first = random.whole(1, 100)
random.seed(7)
print(random.whole(1, 100) == first)
var deck = [1, 2, 3, 4, 5]
random.shuffle(deck)
print(sort(deck), random.token(8).length)
```

```output
true
[1, 2, 3, 4, 5] 16
```
