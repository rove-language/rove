# Lexical structure

## Files

A Rove source file is UTF-8 text whose name ends in `.rv` or `.rove`. The
two endings are equivalent. The `rove` tools refuse any other name. A byte
order mark at the start of a file is ignored.

## Lines and indentation

Rove is line-based. Each statement goes on its own line; there are no
semicolons.

A line that ends with `:` starts a *block*. The lines of the block follow,
indented more than the line that started it, and the block ends at the
first line indented less. All lines of one block must have the same
indentation. Four spaces per level is the standard. Tabs are not allowed
for indentation, and Rove reports a line indented with one.

The block of an `if`, loop, function, section, `using` or `test` must start
on the next line. (A one-line function is written with `=` instead; see
[Functions](functions.md).)

An expression continues onto the next lines while brackets `( [ {` are
open, and when the next line starts with `|>`:

```rove
let planets = [
    "Mercury",
    "Venus",
]
let shortest = planets
    |> sort() <by: fn(p) = p.length>
    |> take(1)
print(shortest)
```

```output
["Venus"]
```

Blank lines are ignored.

## Comments

`#` starts a comment, which runs to the end of the line. A `#` inside text
is part of the text.

## Names

A name starts with a letter or `_`, followed by letters, digits and `_`.
Names are case-sensitive. By convention:

- values and functions use `lower_snake_case`
- types start with a capital: `Player`, `BankAccount`
- section names use `lower_snake_case`: `<load_data>`

Keywords can't be used as names, and neither can the names of built-in
functions. See [Appendix A of the book](../using/book.md) for the full
list of keywords:

```text
let var fn return if else for in while break continue and or not
true false nothing match type using use test expect pretend
spawn await
```

## Literals

### Numbers

A number is written in decimal digits, with an optional fraction:
`42`, `0`, `3.14`, `100.0`. A power of ten can follow an `e`, and the number
is then always a decimal: `1e-4` is `0.0001`, `6.02e23`. A minus sign in front is the negation
operator. There are no hexadecimal or underscore forms.

### Text

Text is written between double quotes, on one line. Inside it:

| Write | Meaning |
| --- | --- |
| `{` *expression* [*settings*] `}` | a slot: the value of the expression, as text |
| `\n`, `\t`, `\r` | new line, tab, carriage return |
| `\"`, `\\` | a double quote, a backslash |
| `\{`, `\}` | literal braces |
| `\u{`*hex*`}` | the character with that Unicode code point |

```rove
let n = 3
print("n is {n}, twice is {n * 2}, a third is {n / 9 <digits: 2>}")
print("\{not a slot\} \u{2713} tab:\tend")
```

```output
n is 3, twice is 6, a third is 0.33
{not a slot} ✓ tab:	end
```

### True, false and nothing

`true`, `false` and `nothing` are keywords.

### Lists and dictionaries

A list is written `[`*a*`, `*b*`, ...]`. A dictionary is written
`{`*key*`: `*value*`, ...}`, and `{}` is an empty dictionary. A comma after
the last item is allowed.

## Tags

A tag is written in angle brackets.

- A **settings tag**, `<`*name*`: `*value*`, ...>`, has a colon inside. It
  follows a call, a value in a text slot, a `using`, or a function's
  parameters. See [Settings](settings.md).
- A **section name**, `<`*name*`>`, has none. Followed by `:` it names the
  block under it; on its own it runs or uses that section. See
  [Named sections](sections.md).

A `<` straight after a call with a `name:` inside is a tag; anywhere else,
`<` means "less than".
