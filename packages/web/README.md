# web

Everything for the web in Rove, in one package. Its first part builds
websites from folders of Markdown, like Rove's own docs:

```rove
use web

var docs = web.site("Rove docs")
web.pages(docs, "src") <contents: "SUMMARY.md">
web.search(docs)
web.build(docs, "site")
```

It also makes pages from a list of pieces, like a product's home page
(`web.write_page`, `web.hero`, `web.section`, `web.cards`, `web.example`),
and reference pages from a library's comments (`web.reference`).

Add it to a project with `rove add web`. See `web.rv` for every function,
and `examples/handbook` for a small site to start from. The look is in
`look/`: `layout.html` (a harbor template), `site.css` and `search.js`.

web uses `harbor` (for its templates) and `markdown`. page, wire, kit and
harbor itself join this package next.
