# Text formatting

A value inside a `{slot}` in text can have a settings tag, which sets how
it's shown. `using text <...>` sets them for every slot after it. Its `digits`
and `commas` are for the numbers; text and lists are shown as they are.

| Setting | Values | Default |
| --- | --- | --- |
| `digits` | a number: how many digits after the decimal point | as many as needed |
| `width` | a number: pad with spaces to at least this many characters | 0 |
| `align` | `left`, `right`, `center`: which side to line up on when padding | `left` |
| `commas` | `yes`: 1,234,567. `lakhs`: 12,34,567, as in India | `no` |

```rove
let avg = 72.66666666666667
print("{avg} | {avg <digits: 1>} | {52 <digits: 2>}")
print("[{"ox" <width: 5>}] [{"ox" <width: 5, align: right>}] [{3.5 <digits: 2, width: 7, align: right>}]")
```

```output
72.6666666667 | 72.7 | 52.00
[ox   ] [   ox] [   3.50]
```

```rove
print("{1234567.5 <commas: yes, digits: 2>} | {1234567 <commas: lakhs>}")
```

```output
1,234,567.50 | 12,34,567
```

`round(x) <digits: n>` rounds the number itself, rather than how it's
shown.
