# The Rove Language Reference

This reference describes the exact rules of the Rove language. It's
written to be precise rather than gentle; for a gentle introduction, read
[The Rove Book](../using/book.md). The built-in functions and libraries
are described in the [Library Reference](../library/index.md).

1. [Lexical structure](lexical.md): files, lines, indentation, comments, names, literals
2. [Values and kinds](values.md): numbers, text, lists, dictionaries, records, functions, results; `let`, `var`, sharing and copying
3. [Expressions](expressions.md): operators, precedence, calls, ranges, slots, pipelines, `?`
4. [Statements](statements.md): `let`, `var`, assignment, `if`, `for`, `while`, `match`, `return`, `test`
5. [Functions](functions.md): parameters, defaults, functions without names, closures, scope
6. [Settings](settings.md): tags, `using`, function settings, how a setting is chosen
7. [Types](types.md): `type`, fields, records
8. [Named sections](sections.md): `<name>:`, pipeline steps, `using ... in`
9. [Errors](errors.md): checks before running, stops, results
10. [Tasks](tasks.md): `spawn`, `await`, doing several things at once
11. [Libraries and packages](modules.md): `use`, how names are found
12. [Calling C](c.md): `use c`, `c fn`, C types

## Notation

Grammar is shown informally, with *italic words* for parts you fill in,
`[ ]` around optional parts, and `...` for "more of the same". For
example:

> `fn` *name* `(` [*parameter* [`:` *kind*] [`=` *default*], ...] `)` [*settings*] `:`
