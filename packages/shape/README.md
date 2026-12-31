# shape

Check that data has the shape you expect, with clear messages: forms, JSON from a server, files. It works everywhere, in the browser, on a harbor server and in a program on your computer.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add shape
```

That puts a copy in `rove_packages/shape/`, where you can read it and even change it. Then `use shape` in your program.

## Examples

- [examples/signup.rv](examples/signup.rv): checking what someone sent, and what the problems look like

## Using it

```text
use shape

let signup = shape.dict({
    "name": shape.string() |> shape.between(1, 40),
    "email": shape.email(),
    "age": shape.numeric() <whole: yes> |> shape.at_least(13),
    "plan": shape.one_of(["free", "pro"]),
    "tags": shape.list(shape.string()) |> shape.at_most(5),
    "news": shape.optional(shape.bool(), false),
})

match shape.check(data, signup):
    ok(clean) => save(clean)
    err(problems) => print(join(problems) <with: "\n">)
```

Data from outside your program (a form, a server's JSON, a file) can be anything: a number where text should be, a missing field, a list of a thousand tags. Check it once, where it comes in, and the rest of the program can trust it. Each problem is one line that says where and what, like

```text
age: should be a whole number, but it's 12.5
tags[2]: should be text, but it's a number (7)
```

so you can show them to whoever sent the data.

check gives back a clean copy: text trimmed, optional fields filled in with their defaults, and fields the shape doesn't name left out.

shape.form(fields, spec) is check for what a web form sends, where everything is text: "42" counts as a number there, and an empty box counts as missing.

Works everywhere: in a harbor server, in the browser with page, and in a program on your computer.

### Functions

#### `shape.string() <trim: yes | no = yes>`

Text (a string). Spaces at either end are taken off, unless <trim: no>.

#### `shape.numeric() <whole: yes | no = no>`

A number. <whole: yes> for whole numbers only.

#### `shape.bool()`

true or false.

#### `shape.any()`

Anything at all, as it is.

#### `shape.email()`

An email address: text with one @ and a dot after it.

#### `shape.url()`

A web address, starting http:// or https://.

#### `shape.one_of(choices)`

One of a few values exactly, like shape.one_of(["small", "large"]).

#### `shape.list(item)`

A list whose items all have one shape.

#### `shape.dict(fields) <extra: drop | keep | refuse = drop>`

A dictionary with these keys, each with its own shape:

```text
shape.dict({"name": shape.string(), "age": shape.numeric()})
```

Keys the shape doesn't name are left out of the clean copy, unless <extra: keep>. <extra: refuse> makes them a problem.

#### `shape.dict_of(value)`

A dictionary whose keys are any text, and whose values all have one shape.

#### `shape.optional(spec, default = nothing)`

The same shape, but it may be missing (or nothing), and is then default.

#### `shape.between(spec, low, high)`

From low to high, both included.

#### `shape.at_least(spec, low)`

At least low.

#### `shape.at_most(spec, high)`

At most high.

#### `shape.fits(spec, pattern, about)`

Text that fits a pattern (see t.matches), with what it should be in words, for the message: shape.fits(shape.string(), "[0-9]\{5\}", "a 5 digit code").

#### `shape.filled(spec)`

Text that isn't empty, after trimming.

#### `shape.check(value, spec)`

ok(clean copy) if value has the shape, or err(problems): a list of text, one line for each problem.

#### `shape.form(fields, spec)`

check for what a web form sent: everything is text there, so "42" counts as a number, "on" or "true" as true, and an empty box as missing.

#### `shape.explain(problems)`

The problems as one piece of text, a line each.

*Made from the comments in [shape.rv](shape.rv). Read the file itself for every detail.*

## Testing

```console
$ rove test .
```

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
