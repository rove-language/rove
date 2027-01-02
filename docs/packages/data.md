# `data`: numbers and tables

Statistics, maths on whole lists, tables from CSV files, lines of best fit and grids: for science, school projects and machine learning.

```text
use data

let heights = [151, 162, 158, 170, 149, 166]
print(data.mean(heights), data.median(heights), data.spread(heights) <digits: 1>)

let temps = data.read_csv("weather.csv")
let hot = data.where(temps, fn(row) = row["high"] > 30)
data.show(data.group(hot, "city", "high") <how: mean>)
```

Lists of numbers are plain Rove lists, so everything here works with sum, sort, map and the chart package as they are. Tables keep each column as one such list.

Simple by default, deep when you ask: every function does the usual thing on its own, and a settings tag changes how, on that one call. Missing values (nothing) are skipped by statistics unless you say <missing: stop>.

## Example

```text
use data

let pets = data.parse_csv("name,kind,age\nBiscuit,dog,4\nMochi,cat,2\nPip,cat,7\nRex,dog,")
let older = pets
    |> data.where(fn(row) = row["age"] != nothing and row["age"] > 3)
    |> data.sort_by("age") <order: high_first>
data.show(older)
data.show(data.group(pets, "kind", "age") <how: mean>)

let line = data.fit_line([1, 2, 3, 4], [3, 5, 7, 9])
print(line, data.predict(line, 10))
```

prints

```text
name     kind  age
-------  ----  ---
Pip      cat     7
Biscuit  dog     4
kind   age
----  ----
dog   4.00
cat   4.50
Line(slope: 2, start: 1, fit: 1) 21
```

With [chart](chart.md), columns go straight in, as they're plain lists:
`chart.bar(data.column(t, "rain"), data.column(t, "city"))`, or for a
histogram, `let h = data.histogram(xs)` then `chart.bar(h.counts, h.labels)`.

## Types

### `data.Bins`

What histogram gives back: one label and one count for each bin, and the n + 1 edges between them.

```text
labels: list
counts: list
edges: list
```

### `data.Line`

A straight line, y = slope * x + start. `fit` (often called r²) says how well it fits the points it came from: 1 is perfectly, 0 is no better than guessing the mean every time.

```text
slope: number
start: number
fit: number
```

### `data.Table`

A table: the column names in order, and each column's values as a list.

```text
names: list = []
columns: dict = {}
```

### `data.Fit`

A fitted model: y = start + weights[a] * a + weights[b] * b + ... `fit` is r², as for Line.

```text
output: text
weights: dict
start: number
fit: number
```


## Functions

### `data.numbers(from, to) <step: number = 1>`

The numbers from `from` to `to`, both included, going up by <step:>.

```text
data.numbers(1, 5)                 [1, 2, 3, 4, 5]
data.numbers(0, 1) <step: 0.25>    [0, 0.25, 0.5, 0.75, 1]
data.numbers(10, 0) <step: -5>     [10, 5, 0]
```

### `data.spaced(low, high, count)`

`count` numbers spread evenly from `low` to `high`, both included: data.spaced(0, 1, 5) is [0, 0.25, 0.5, 0.75, 1]. Good for the x values of a smooth line on a chart.

### `data.filled(count, value)`

A list of `count` copies of `value`: data.filled(3, 0) is [0, 0, 0].

### `data.random_numbers(count) <low: number = 0, high: number = 1, whole: no | yes = no>`

`count` random numbers from <low:> up to (not including) <high:>, or whole numbers from low to high with <whole: yes>. random.seed(n) first makes them the same every run.

### `data.plus(a, b)`

a + b, item by item: data.plus([1, 2], [10, 20]) is [11, 22].

### `data.minus(a, b)`

a - b, item by item: data.minus([5, 7], 1) is [4, 6].

### `data.times(a, b)`

a * b, item by item: data.times([1, 2, 3], 10) is [10, 20, 30].

### `data.divide(a, b)`

a / b, item by item: data.divide([1, 3], 2) is [0.5, 1.5]. Dividing by 0 stops, saying which item.

### `data.power(a, b)`

a to the power b, item by item: data.power([2, 3], 2) is [4, 9], and data.power([4, 9], 0.5) is [2, 3] (square roots).

### `data.clip(xs, low, high)`

Each item kept between low and high: data.clip([-5, 3, 12], 0, 10) is [0, 3, 10].

### `data.rounded(xs) <digits: number = 0>`

Each item rounded, to <digits:> after the point (0 for whole numbers).

### `data.cumulative(xs)`

The running total: data.cumulative([1, 2, 3, 4]) is [1, 3, 6, 10].

### `data.changes(xs)`

How much each item went up (or down, as a negative number) from the one before: data.changes([5, 8, 6]) is [3, -2]. One shorter than xs.

### `data.dot(a, b)`

Multiply two lists item by item and add it all up: the dot product. data.dot([1, 2, 3], [4, 5, 6]) is 32.

### `data.scaled(xs) <to: zero_to_one | standard = zero_to_one>`

The list stretched or squeezed onto a common scale.

<to: zero_to_one> (the usual) puts the smallest at 0 and the biggest at 1. <to: standard> gives each item's distance from the mean in spreads (standard deviations), often called z-scores: what most machine learning wants before it starts.

### `data.rolling(xs, size) <how: mean | sum | min | max | median = mean, start: shrink | empty = shrink>`

A rolling (moving) value: for each item, the mean of it and the `size - 1` items before it. It smooths out jumpy readings, like the 7-day average of a daily count.

<how:> picks mean, sum, min, max or median. At the start, where fewer than `size` items have come yet, <start: shrink> (the usual) uses as many as there are, so the list keeps its length for a chart; <start: empty> puts nothing (a missing value) there instead.

### `data.position_of_max(xs)`

The position of the biggest item (the first, if several tie): data.position_of_max([3, 9, 2]) is 1.

### `data.position_of_min(xs)`

The position of the smallest item (the first, if several tie).

### `data.mean(xs) <missing: skip | stop = skip>`

The mean: add them up, divide by how many. (The built-in average is the same thing; this one can skip missing values.)

### `data.median(xs) <missing: skip | stop = skip>`

The middle value once they're sorted (the mean of the middle two, for an even count). Unlike the mean, one wild value hardly moves it.

### `data.mode(xs) <missing: skip | stop = skip>`

The value that comes up most often (the first of them, if several tie). It works for text too: data.mode(["red", "blue", "red"]) is "red".

### `data.variance(xs) <kind: sample | population = sample, missing: skip | stop = skip>`

How far the values are from their mean, squared, on average.

<kind: sample> (the usual) divides by one less than the count, the right choice when your numbers are a sample of something bigger (some students, not all of them). <kind: population> divides by the count, for when you have every value there is.

### `data.spread(xs) <kind: sample | population = sample, missing: skip | stop = skip, digits: number = -1>`

The standard deviation: how spread out the values are, in their own units. About two thirds of normal data sits within one spread of the mean. <kind:> as for variance; <digits:> rounds the answer.

### `data.percentile(xs, p) <missing: skip | stop = skip>`

The value that p percent of the values are below: data.percentile(xs, 90) is the 90th percentile. 50 is the median. Between two values, it goes the right share of the way from one to the next.

### `data.quartiles(xs) <missing: skip | stop = skip>`

The three quartiles, [25th percentile, median, 75th percentile]: the values that cut the sorted list into four equal parts.

### `data.correlation(xs, ys)`

How closely two lists move together, from -1 to 1: 1 when one goes up exactly as the other does, -1 when one goes down as the other goes up, and near 0 when they're unrelated. (Pearson's correlation.) Pairs with a missing value on either side are left out.

### `data.counts(items) <order: most_first | first_seen | low_first = most_first>`

How many times each value comes up, as a dictionary from value to count: data.counts(["a", "b", "a"]) is {"a": 2, "b": 1}.

<order: most_first> (the usual) puts the commonest first; <order: first_seen> keeps them in the order they first came; <order: low_first> sorts the values themselves (A to Z, or smallest first). Missing values are counted too, as nothing.

For a chart: let c = data.counts(xs), then chart.bar(c.values(), c.keys()).

### `data.unique(items)`

Each different value once, in the order they first come: data.unique([3, 1, 3, 2, 1]) is [3, 1, 2].

### `data.histogram(xs, low = nothing, high = nothing) <bins: number = 10, digits: number = 2>`

Count how many values fall in each of <bins:> equal-width ranges, from the smallest value to the biggest. Gives back a Bins record:

```text
let h = data.histogram(ages) <bins: 5>
chart.bar(h.counts, h.labels)
```

Give low and high to set the ends yourself, like data.histogram(marks, 0, 100). Values outside them aren't counted.

### `data.summary(xs) <digits: number = -1>`

A quick look at a list of numbers, as a dictionary: how many, the mean, the spread, the smallest, the quartiles and the biggest, and how many were missing.

### `data.fit_line(xs, ys)`

The straight line that best fits the points (xs[i], ys[i]), by least squares: the line that keeps the squared up-and-down misses smallest. It's the simplest kind of machine learning: learn from examples, then predict new ones with data.predict.

```text
let line = data.fit_line([1, 2, 3, 4], [3, 5, 7, 9])
print(line.slope, line.start)         # 2 1
print(data.predict(line, 10))         # 21
```

### `data.predict(line, x)`

What a model says y is. For a Line (from fit_line), x is one number or a list of them. For a Fit (from fit_linear), x is a row (a dictionary with the input columns) or a table, which gives a list, one a row.

### `data.table(columns)`

A table from a dictionary of columns, each a list as long as the others:

```text
let t = data.table({"name": ["Ava", "Ben"], "age": [12, 14]})
```

### `data.from_rows(rows, names = [])`

A table from a list of rows. Each row is a dictionary from column name to value (a missing name is nothing), or a list of values in the order of `names`:

```text
data.from_rows([{"name": "Ava", "age": 12}, {"name": "Ben", "age": 14}])
data.from_rows([["Ava", 12], ["Ben", 14]], ["name", "age"])
```

### `data.row_count(t)`

How many rows a table has.

### `data.column(t, name)`

One column's values, as a list.

### `data.row(t, n)`

One row, as a dictionary from column name to value. -1 is the last row.

### `data.rows(t)`

Every row, as a list of dictionaries, for a for loop:

```text
for r in data.rows(t):
    print("{r["name"]} is {r["age"]}")
```

### `data.add_row(t, values)`

Add one row to the end of a table made with var. The row is a dictionary by column name (names it leaves out get nothing), or a list of values in column order.

### `data.where(t, test)`

The rows for which test(row) is true. The row is a dictionary:

```text
data.where(t, fn(row) = row["age"] >= 18)
```

### `data.pick(t, names)`

Only some columns, in the order given: data.pick(t, ["name", "age"]). One name on its own works too.

### `data.drop(t, names)`

All the columns except these: data.drop(t, ["notes"]).

### `data.rename(t, old, new)`

The same table with one column called something else.

### `data.with_column(t, name, values)`

The table with a new column (or a column replaced). `values` is a list, one value a row, or a function that works out each row's value from the row:

```text
data.with_column(t, "bmi", fn(r) = r["kg"] / (r["m"] * r["m"]))
```

### `data.sort_by(t, name) <order: low_first | high_first = low_first>`

The rows sorted by one column, smallest (or A) first. Rows missing that value go last. Rows that tie keep their order, so sorting by one column and then another sorts by both.

### `data.first(t) <rows: number = 5>`

The first few rows (5 unless <rows:> says).

### `data.last(t) <rows: number = 5>`

The last few rows (5 unless <rows:> says).

### `data.group(t, by, columns = []) <how: sum | mean | median | min | max | count = sum>`

One row for each different value of the `by` column, with a summary of another column (or a list of columns) over the rows that share it:

```text
data.group(sales, "shop", "amount")                 total amount per shop
data.group(sales, "shop", "amount") <how: mean>     the mean, per shop
data.group(sales, "shop")                           how many rows per shop
```

<how:> is sum (the usual), mean, median, min, max or count. Missing values are skipped. Groups come in the order they first appear; sort the result with sort_by.

### `data.combine(a, b, on) <keep: matching | all = matching>`

Put two tables side by side, matching rows that have the same value in the `on` column (like VLOOKUP in a spreadsheet, or JOIN in SQL):

```text
data.combine(orders, customers, "customer_id")
```

<keep: matching> (the usual) keeps only rows of `a` that have a match in `b`; <keep: all> keeps every row of `a`, with nothing in b's columns where there's no match. If both tables have another column with the same name, b's is called NAME_2 (or NAME_3, if that's taken too).

### `data.stack(a, b)`

The rows of b under the rows of a. Columns only one of them has are kept, with nothing in the other's rows.

### `data.drop_missing(t, columns = [])`

A table (or a list) without its missing values: the rows with nothing in any column (or only in `columns`, if given) are left out.

### `data.fill_missing(t, value = 0) <with: value | mean | previous = value>`

A table (or a list) with each missing value (nothing) swapped for `value`.

<with: value> (the usual) uses `value`. <with: mean> uses the mean of that column, and <with: previous> the value before it (good for readings over time).

### `data.describe(t) <digits: number = -1>`

A summary of every number column: count, mean, spread, min, quartiles, max and missing, as a table with a row for each.

### `data.series(t, names)`

Columns by name, as a dictionary of lists: what chart.line wants for several lines.

```text
chart.line(data.series(t, ["sales", "costs"]), data.column(t, "month"))
```

### `data.show(t) <rows: number = 10, digits: number = 2>`

Print a table neatly, with its column names on top. Long tables show their first <rows:> rows (10 unless you say), then how many more there are; <rows: 0> shows them all. Decimals are shown with <digits:> after the point (2 unless you say).

### `data.format(t) <rows: number = 10, digits: number = 2>`

The same neat table as show prints, as text.

### `data.read_csv(path) <separator: text = ",", header: yes | no = yes, numbers: yes | no = yes>`

Read a CSV file as a table. Values that look like numbers become numbers, and empty values become nothing. A column with codes in it, like the zip code 01234 or a phone number with a +, stays text, all of it.

<separator:> is the character between values: ";" for many European spreadsheets, "\t" for tab-separated files. <header: no> when the first line is data, not names (the columns are then called "column 1", ...). <numbers: no> keeps every value as text.

### `data.parse_csv(source) <separator: text = ",", header: yes | no = yes, numbers: yes | no = yes>`

The same as read_csv, from text you already have, like a file a visitor uploaded in the browser, or an answer from http.get.

### `data.csv(t) <separator: text = ",", formulas: keep | harmless = keep>`

A table as CSV text, names first. Values with the separator, a quote or a new line in them are put in quotes; missing values are left empty.

<formulas: harmless> is for words other people typed, like customers' names, in a file somebody will open in a spreadsheet. There, a cell that starts with =, +, - or @ runs as a formula, so it gets a ' in front. Numbers don't need one.

### `data.write_csv(t, path) <separator: text = ",">`

Save a table as a CSV file.

### `data.grid(rows, cols) <fill: number = 0>`

A grid of `rows` by `cols`, every place holding <fill:> (0 unless you say).

### `data.identity(n)`

The n by n grid with 1s from top left to bottom right and 0s elsewhere. Multiplying by it changes nothing, like multiplying a number by 1.

### `data.shape(g)`

How big a grid is: [rows, columns].

### `data.transpose(g)`

The grid turned on its side: rows become columns. data.transpose([[1, 2, 3], [4, 5, 6]]) is [[1, 4], [2, 5], [3, 6]].

### `data.multiply(a, b)`

Grid multiplication: each place in the answer is a row of a dotted with a column of b, so a's column count must equal b's row count. b can also be one list (a column of numbers), and the answer is then a list.

(times multiplies place by place instead.)

### `data.solve(a, b)`

The numbers x that make multiply(a, x) equal b, for a square grid a: solving several equations at once.

```text
2x + y = 5
x - y = 1        data.solve([[2, 1], [1, -1]], [5, 1]) is [2, 1]
```

Stops if there's no single answer (some equations say the same thing).

### `data.flatten(g)`

Every number of a grid in one list, row after row.

### `data.reshape(xs, rows, cols)`

A list made into a grid of `rows` by `cols` (it needs rows * cols numbers). data.reshape([1, 2, 3, 4, 5, 6], 2, 3) is [[1, 2, 3], [4, 5, 6]].

### `data.fit_linear(t, inputs, output)`

Learn how one column of a table depends on several others, with a straight-line (linear) model, by least squares. This is linear regression, the first model in every machine-learning course.

```text
let homes = data.read_csv("homes.csv")
let model = data.fit_linear(homes, ["size", "rooms"], "price")
print(model.weights)                                  # what each adds
print(data.predict(model, {"size": 80, "rooms": 3}))  # a new home
```

Rows missing any of these values are left out.

### `data.exp(x)`

e (about 2.718) to the power x. Things that grow by the same share each step, like money with interest or bacteria, follow it; so does the sigmoid curve that machine learning uses (data.sigmoid).

### `data.log(x) <base: number = 0>`

The natural logarithm: the power e must be raised to, to give x. data.log(x) <base: 10> or <base: 2> for other bases.

### `data.sigmoid(x)`

The S-shaped curve 1 / (1 + e^-x), squeezing any number into 0 to 1. Works on one number or a list. It turns a score into a chance, in logistic regression and small neural networks.


---

*This page is made from the comments in `data.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/data). Add it with `rove add data`. Read the file itself for every detail.*
