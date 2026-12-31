# The Rove Programming Language (the book)

The official guide to Rove, from a first program to calling C and building
web apps. Start at the [contents](src/SUMMARY.md).

- `src/`: the book, one markdown file per chapter. The layout follows mdBook,
  so `mdbook build` works too.
- `tools/build_html.py`: makes `rove-book.html`, the whole book as one page
  (needs pandoc).

`rove test book/src` runs every Rove example in the book, and checks that it
prints what the book shows.
