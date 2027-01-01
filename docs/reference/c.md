# Calling C

## `use c`

> `use c "`*header.h*`"` [`<link: `*library*`>`]

includes a C header in the program Rove writes, and links a C library
(`<link: m>` is `-lm`). The header is looked for next to the Rove file
first, then where the C compiler looks.

## `c fn`

> `c fn` *name* `(` [*param*`:` *ctype*, ...] `)` [`->` *ctype* [`<free: `*c_function*`>`]] [`as` *rove_name*]

describes one C function so Rove can call it. Without a `use c` line for
its header, Rove declares it from this line. `as` gives it a different
name in Rove, for a C name Rove already uses (like `round`). A `c fn`
named like a C keyword is an error.

| C type | Rove value going in | Rove value coming out |
| --- | --- | --- |
| `int` | whole number from -2147483648 to 2147483647 | number |
| `uint` | whole number from 0 to 4294967295 | number |
| `long`, `int64` | any whole number | number |
| `uint8` | whole number from 0 to 255 | number |
| `double`, `float` | any number | number |
| `bool` | `true` or `false` | `true` or `false` |
| `text` | text | text, or `nothing` for NULL |
| `pointer` | a pointer, or `nothing` for NULL | a pointer, or `nothing` for NULL |

A value that doesn't fit its C type stops the program before the call. So
does text with the character `\u{0}` in it, where C would take the text to
end, unless the value after it is the text's size: one whose name is or ends
in `size`, `length`, `len` or `bytes` (like `text_size`). A
`c fn` with no `->` gives back `nothing`.

C functions can only be called; to pass one as a value, wrap it:
`fn cube_root(x) = cbrt(x)`.

```rove
use c "math.h" <link: m>
c fn cbrt(x: double) -> double
c fn round(x: double) -> double as c_round

print(cbrt(27), c_round(2.4))
```

```output
3 2
```

## `<free: ...>`

After `-> pointer`, names the `c fn` that frees what this one gives back.
Rove calls it once nothing in the program holds the pointer. It must be in
the same file and take one `pointer`. Calling it yourself works too: Rove
then won't free the pointer again, and using it afterwards stops the
program. Pointers still held when the program ends are not freed.

C code can call `rove_memory(bytes)` when it takes memory that such a
pointer keeps, and `rove_memory(-bytes)` when it gives it back, so that Rove
frees in time. Only call it from functions Rove calls, on the same thread.

## Safety

Rove checks values on the way in, but it can't check what C does. If a
program that uses `c fn` crashes, Rove reports that the crash is most
likely in C. Pointers that C gives you must be freed by C, or by Rove with
`<free: ...>`.
