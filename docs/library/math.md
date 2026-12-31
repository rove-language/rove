# `math`: square roots, rounding, angles

Number tools beyond the built-in `round`, `min`, `max`, `sum` and `average`. Angles are in radians.

```rove
use math
```

## Contents

### `math.sqrt(x)`

The square root.

### `math.abs(x)`

The distance from zero: abs(-3) is 3.

### `math.floor(x)`

The whole number at or below x.

### `math.ceil(x)`

The whole number at or above x.

### `math.sin(angle)`

Sine of an angle in radians.

### `math.cos(angle)`

Cosine of an angle in radians.

### `math.tan(angle)`

Tangent of an angle in radians.

### `math.atan2(y, x)`

The angle (in radians) from the x axis to the point (x, y).

### `math.hypot(x, y)`

The length of the line from (0, 0) to (x, y).

### `math.pow(x, n)`

X to the power n: math.pow(2, 10) is 1024. Whole numbers give an exact whole number, and stop the program if it gets too big; math.pow(2.0, 100) gives a decimal.

### `math.exp(x)`

E to the power x.

### `math.log(x) <base: number>`

The natural logarithm of x, or another with <base: 10>.

### `math.clamp(x, low, high)`

X, kept between low and high.

### `math.radians(degrees)`

Turn degrees into radians.

### `math.degrees(radians)`

Turn radians into degrees.

### `math.pi`

Half a turn in radians, 3.14159...

### `math.tau`

A whole turn in radians, 6.28318...

### `math.e`

2.71828...

## Example

```rove
use math

print("{math.sqrt(2) <digits: 4>}", math.abs(-3), math.floor(2.7), math.ceil(2.1))
print(math.hypot(3, 4), math.clamp(150, 0, 100))
print(math.pow(2, 10), math.exp(0), math.log(1000) <base: 10>)
print(math.degrees(math.atan2(1, 1)), math.sin(math.radians(90)))
```

```output
1.4142 3 2 3
5 100
1024 1 3
45 1
```
