# chart

Bar, line, pie and spark charts, drawn as SVG: show them in a page app, put them in a harbor page, or save them as files.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add chart
```

That puts a copy in `rove_packages/chart/`, where you can read it and even change it. Then `use chart` in your program.

## Examples

- [examples/report.rv](examples/report.rv): three charts saved as .svg files

## Using it

```text
use chart

let sales = [12, 19, 7, 23]
let months = ["Jan", "Feb", "Mar", "Apr"]

chart.bar(sales, months) <title: "Sales">
chart.line({"This year": sales, "Last year": [9, 14, 10, 18]}, months)
chart.pie([3, 5, 2], ["Cats", "Dogs", "Fish"]) <hole: 50>
chart.spark(sales)
```

Each gives back SVG: the picture as text. In a page app, show it with page.html(chart.bar(...)); on a harbor server, put it in a template with [raw chart]; or save it as a .svg file. It stretches to fit the width it's given, and pointing at a bar, point or slice shows its value.

Labels are escaped, so names that visitors typed are safe to chart.

Colors: <color: "#e4572e"> for one color, or <colors: "#e4572e #29335c"> for a list of them, separated by spaces. The others have a palette that reads well on light and dark pages.

### Functions

#### `chart.bar(values, labels = []) <width: number = 480, height: number = 260, title: text = "", color: text = "", colors: text = "">`

Bars, one for each value, with labels under them.

#### `chart.line(series, labels = []) <width: number = 480, height: number = 260, title: text = "", color: text = "", colors: text = "", dots: yes | no = yes, fill: yes | no = no>`

Lines through values. series is one list of numbers, or a dictionary of them by name for several lines (with a key to say which is which).

#### `chart.pie(values, labels = []) <size: number = 240, title: text = "", hole: number = 0, colors: text = "">`

A pie: each value's share of the whole, with a key. <hole: 50> makes a ring (a donut), with a hole half as wide as the pie.

#### `chart.spark(values) <width: number = 100, height: number = 24, color: text = "">`

A small line with no axes, to sit next to a number or in a table.

#### `chart.nice_ticks(low, high)`

Round numbers for an axis from low to high, like [0, 5, 10, 15, 20, 25].

*Made from the comments in [chart.rv](chart.rv). Read the file itself for every detail.*

## Testing

```console
$ rove test .
```

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
