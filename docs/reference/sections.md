# Named sections

## Naming a section

> `<`*name*`>:` *block*

names the block. The block runs where it's written (unless it uses `it`;
see below), and runs again wherever `<`*name*`>` appears on its own line.
Sections can be used above where they're written, and can run each other.
Section names are unique in a file.

A section is a block: names made inside belong to it, and it can use and
change the names around it. `return` ends it early.

```rove
var visits = 0
<welcome>:
    visits += 1
    print("visit {visits}")
<welcome>
```

```output
visit 1
visit 2
```

## Sections as pipeline steps

A section that uses the name `it` is a *step*. It doesn't run where it's
written. *value* `|> <`*name*`>` runs it with *value* as `it`, and gives
back the value of its last line.

```rove
<double>:
    it * 2
print(3 |> <double> |> <double>)
```

```output
12
```

A step can't be run on its own line (there's no `it` to give it).

## Settings aimed at a section

`using` *function* *tag* `in <`*name*`>` applies the settings to calls
inside that section, wherever the `using` line is written. See
[Settings](settings.md).

## Sections and the tools

- A `Stopped:` report inside a section names it: `line 5, in <load>`.
- `rove time FILE.rv` reports the time spent in each section and how many
  times it ran.
- `rove test FILE.rv '<name>'` runs only the tests written inside that
  section.
