# data

Numbers and tables for Rove: statistics, maths on whole lists, tables
you can read from CSV files, filter, sort, group and combine, lines of
best fit, grids (matrices), and the first steps of machine learning. For
science, school projects, spreadsheets you've outgrown, and charts.

Add it to a project with `rove add data`, then `use data`.

```rove
use data

let heights = [151, 162, 158, 170, 149, 166, nothing]
print(data.mean(heights), data.median(heights), data.spread(heights) <digits: 1>)
print(data.summary(heights) <digits: 1>)
```

```output
159.3333333333 160 8.3
{"count": 6, "mean": 159.3, "spread": 8.3, "min": 149, "25%": 152.8, "median": 160, "75%": 165, "max": 170, "missing": 1}
```

Simple by default, deep when you ask: each function does the usual thing
on its own, and a settings tag changes how, for that one call. A missing
value (`nothing`) is skipped, unless you say `<missing: stop>`.

## Lists of numbers

A list of numbers is a plain Rove list, so `sum`, `sort`, `map` and the
`chart` package work on it as they are.

```rove
use data

let xs = data.numbers(1, 5)                 # [1, 2, 3, 4, 5]
print(data.times(xs, 10))                   # item by item
print(data.plus(xs, [10, 20, 30, 40, 50]))
print(data.cumulative(xs), data.changes([5, 8, 6]))
print(data.rolling([2, 4, 6, 8], 2))        # a moving average
print(data.scaled([10, 20, 30]), data.scaled([2, 4, 6]) <to: standard>)
print(data.numbers(0, 1) <step: 0.25>, data.spaced(0, 10, 3))
```

```output
[10, 20, 30, 40, 50]
[11, 22, 33, 44, 55]
[1, 3, 6, 10, 15] [3, -2]
[2, 3, 5, 7]
[0, 0.5, 1] [-1.2247448714, 0, 1.2247448714]
[0, 0.25, 0.5, 0.75, 1] [0, 5, 10]
```

Statistics: `mean`, `median`, `mode`, `variance` and `spread` (the
standard deviation, `<kind: sample>` or `<kind: population>`),
`percentile`, `quartiles`, `correlation`, `counts`, `unique`,
`histogram` and `summary`.

## Tables

A table has named columns, each a list. Functions that change a table
give back a new one, so they line up in a pipeline.

```rove
use data

let pets = data.parse_csv("name,kind,age\nBiscuit,dog,4\nMochi,cat,2\nPip,cat,7\nRex,dog,")
let older = pets
    |> data.where(fn(row) = row["age"] != nothing and row["age"] > 3)
    |> data.sort_by("age") <order: high_first>
data.show(older)
print()
data.show(data.group(pets, "kind", "age") <how: mean>)
```

```output
name     kind  age
-------  ----  ---
Pip      cat     7
Biscuit  dog     4

kind   age
----  ----
dog   4.00
cat   4.50
```

`data.read_csv("file.csv")` reads a file (`<separator: ";">`,
`<header: no>`, `<numbers: no>`), and `data.write_csv(t, "out.csv")`
saves one. A column with codes in it, like the zip code `01234` or a phone
number with a `+`, stays text. Also: `table`, `from_rows`, `column`, `row`, `rows`,
`add_row`, `pick`, `drop`, `rename`, `with_column`, `first`, `last`,
`combine` (match rows on a column, like VLOOKUP), `stack`,
`drop_missing`, `fill_missing`, `describe`, `series` and `format`.

## Learning from data

```rove
use data

let line = data.fit_line([1, 2, 3, 4], [3, 5, 7, 9])
print(line, data.predict(line, 10))

let homes = data.table({"size": [50, 70, 90, 120], "rooms": [2, 3, 3, 5], "price": [160, 220, 260, 350]})
let model = data.fit_linear(homes, ["size", "rooms"], "price")
print("{data.predict(model, {"size": 100, "rooms": 4}) <digits: 0>}")
```

```output
Line(slope: 2, start: 1, fit: 1) 21
295
```

Grids (lists of rows): `grid`, `identity`, `shape`, `transpose`,
`multiply`, `solve`, `flatten`, `reshape`. And `exp`, `log` and
`sigmoid`, written in Rove, so they work everywhere.

## With chart

Columns are plain lists, so they go straight into
[chart](https://github.com/rove-language/rove/tree/main/packages/chart):

```rove ignore
use data
use chart

let towns = data.group(weather, "city", "rain")
chart.bar(data.column(towns, "rain"), data.column(towns, "city")) <title: "Rain">

chart.line(data.series(leeds, ["high", "low"]), data.column(leeds, "month"))

let h = data.histogram(marks) <bins: 6>
chart.bar(h.counts, h.labels)

let c = data.counts(answers)
chart.pie(c.values(), c.keys())
```

A missing value can't be drawn: give `data.fill_missing(t, 0)` to chart
when a column has gaps.

## Everywhere

data is written in Rove alone, so it runs the same as a program (C), as
JavaScript and as WebAssembly in a web page. Only `read_csv` and
`write_csv` need files; in a browser, use `parse_csv` on the text and
`csv` to make some.

`examples/` has four programs to start from: `weather` (a CSV file),
`marks` (a class's statistics), `homes` (predicting prices) and `shop`
(runs in a browser too). `rove test data.rv` runs the tests.

Licensed under the [Apache License 2.0](LICENSE-APACHE), like Rove.
