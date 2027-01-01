# Change, check, test

Whoever writes a program, a person or a coding agent, goes round one loop all
day: change a line, check it, run the tests, read what they say. This measures
that loop on the same small program, with the same five tests, in five
languages.

```console
$ (cd ts && npm install) && npm install gpt-tokenizer && pip install mypy pytest
$ python3 loop.py
```

It needs `rove`, `cargo`, `go`, `node`, and `mypy` and `pytest` on the PATH.

- **Change to result**: from saving a changed line until the checker and the
  tests are done. The middle one of 7.
- **Program**: how long the program and its tests are, in tokens, the pieces of
  words that agents read, write and pay for (counted with `o200k_base`).
- **Passing** and **failing**: how much the tools say when all is well, and when
  one test fails.

Each language has its usual tools with their usual settings. One small program
says nothing about big ones: there, `tsc` can check faster than `rove check`.
If you'd write one of these differently, please open an issue.
