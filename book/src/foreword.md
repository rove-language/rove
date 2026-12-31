# Foreword

Most programming languages ask you to pick a side before you write a single
line.

On one side are the friendly languages. You can write a useful script in
an afternoon, the code reads almost like English, and nothing yells at you
about memory or integer sizes. But when the program grows, or when it needs
to be fast, you hit a wall, and the usual advice is "rewrite the slow part
in something else."

On the other side are the deep languages. They are fast, precise and
powerful, and they let you control every detail. They also make you spell
out every detail, even for a five-line script, and the first week of
learning one can feel like filling in forms.

Rove was started by Akshaj Singhal with a simple question: why should you
have to choose? What if a language used good defaults everywhere, so that
the five-line script stays five lines, but let you reach in and change
exactly one thing, on exactly one line, when you need more control?

The answer Rove gives is the *settings tag*:

```rove
var scores = [88, 42, 97, 65]
sort(scores) <order: high_first>
print(scores)
```

```output
[97, 88, 65, 42]
```

`sort(scores)` on its own just works. The `<order: high_first>` after it
changes one setting, on that one call, and nothing else in the program.
That small idea runs through the whole language. You will see it on
built-in functions, on your own functions, inside text, on whole blocks of
code, and on named parts of your program.

This book teaches Rove from the very first `print` to calling C libraries
and building web apps. It is written for people who are new to programming
as well as for people who already know Python, JavaScript, C or Rust. If
you are new, read it in order. If you are experienced, skim Chapters 1 to 4
and slow down at Chapter 5, where Rove starts to look different from what
you know.

Rove is young. Some parts of the design are not built yet, and this book
says so plainly whenever it touches one of them. Everything else in these
pages is real: every example program in the book was compiled and run with
the current Rove compiler, and the output you see printed below each one is
exactly what it printed.

Welcome. Let's rove.
