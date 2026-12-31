# `compare`: expected against actual, and why they differ

```text
use compare
let ok = compare.check("greets by name", "Hello, Mia!\n", got)
```

check prints a line with ✓ or ✗, and for a mismatch the lines that differ, marked - for what was expected and + for what came instead:

```text
✗ greets by name
    Hello, Mia!
  - Bye!
  + Bye
```

This file is written in Rove. The difference is found the classic way, with a table of the longest run of lines both sides share (the "longest common subsequence"), like the diff tool and Python's difflib.

## Example

```rove
use compare

compare.check("greeting", "Hello\n", "Hello\n")
compare.check("goodbye", "Hello, Mia!\nBye\n", "Hello, Mia!\nBye!\n")
print(compare.explain("a\n", "a"))
print(compare.differences("a\nb\nc", "a\nc\nd"))
```

```output
✓ greeting
✗ goodbye
      Hello, Mia!
    - Bye
    + Bye!
    the first difference is on line 2, at column 4.
["the output is missing the new line at the end."]
[[" ", "a"], ["-", "b"], [" ", "c"], ["+", "d"]]
```

## Functions

### `compare.check(name, expected, actual)`

Check one thing: print ✓ and the name if they're the same, or ✗, the name, the differences and why they differ if not. Gives back true or false.

### `compare.same(expected, actual)`

True if the two are equal.

### `compare.differences(expected, actual)`

The differences between two texts, line by line. Each line of the result is a list [mark, line]: mark is " " for a line both have, "-" for one only the expected text has, and "+" for one only the actual text has.

### `compare.diff(expected, actual)`

The differences as text to show, with - lines in red and + lines in green. Characters that can't be seen are shown with visible, so a tab or a space at the end of a line stands out. Every line is shown, however long.

### `compare.explain(expected, actual)`

Why two texts differ, in plain words: a list of reasons, empty if they're the same. Differences that are easy to miss come first, like a missing new line at the end, Windows line endings, spaces at the end of a line, tabs instead of spaces, or upper and lower case.

### `compare.first_difference(expected, actual)`

Where two texts first differ, or nothing if they're the same. Gives back a dictionary: "line" and "column" (counted from 1), the "expected" and "actual" lines there (nothing for a line one side doesn't have), and a "pointer": spaces and a ^ that sit under the column when it's printed below visible(line).

### `compare.visible(text)`

Text with the characters that can't be seen made visible: a tab is \t, a carriage return is \r, other control characters and invisible spaces are \u{...}, and spaces at the end of a line are ·. New lines stay new lines.


---

*This page is made from the comments in `library/std/compare.rv`. Read the file itself for every detail.*
