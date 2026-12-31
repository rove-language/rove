# The Rove Library Reference

The [Language Reference](../reference/index.md) describes Rove's syntax.
This part describes everything that comes with it: the built-in functions
that are always there, the methods on text, lists and dictionaries, and
the libraries you bring in with `use`.

You can also ask the `rove` tool: `rove settings` lists the built-ins,
`rove settings sort` shows one built-in's settings, and
`rove settings files` lists what a library has.

## Always available

- [Built-in functions](builtins.md): `print`, `input`, `sort`, `filter`,
  `map`, `take`, `join`, `sum`, `average`, `min`, `max`, `round`, `text`,
  `number`, `character`, `kind`, `ok`, `err`, `attempt`, `stop`; `spawn` and `await`
- [Text, lists, dictionaries and results](types.md): their methods
- [Text formatting](text-format.md): `digits`, `width` and `align` in
  `{slots}`

## Built-in libraries

Written in C inside Rove's runtime. `use` them by name.

| Library | |
| --- | --- |
| [`math`](math.md) | square roots, rounding, angles, constants |
| [`files`](files.md) | reading and writing files and folders |
| [`time`](time.md) | clocks and waiting |
| [`random`](random.md) | random numbers, picks, shuffles and secure tokens |
| [`json`](json.md) | reading and writing JSON |
| [`system`](system.md) | arguments, environment variables, running programs, exiting |
| [`net`](net.md) | network connections (TCP) |
| [`js`](js.md) | JavaScript and the browser, for programs built for the web |

## The standard library

Written in Rove, and built into the `rove` tool. Their source is in
`library/std/` in the Rove repository, and is good reading.

| Library | |
| --- | --- |
| [`process`](process.md) | run programs, give them input, and check what they did |
| [`cli`](cli.md) | colors, styled text, tables, boxes, progress bars |
| [`compare`](compare.md) | expected against actual text, and why they differ |
| [`http`](http.md) | fetching from web servers, and the parts of a web server |

## Packages

Bigger libraries come as packages added with `rove add`: see
[Packages](../packages/index.md).
