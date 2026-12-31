# markdown

Turn Markdown into HTML, safely: HTML in the text is shown as text, and links can't run scripts, so it's fine for what visitors write. It works everywhere, in the browser and on a server.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add markdown
```

That puts a copy in `rove_packages/markdown/`, where you can read it and even change it. Then `use markdown` in your program.

## Examples

- [examples/notes.rv](examples/notes.rv): a note with every kind of mark, and the HTML it becomes

## Using it

```text
use markdown

let post = "# Hello\n\nSome **bold** words, and a [link](https://example.com)."
print(markdown.html(post))
```

gives

```text
<h1>Hello</h1>
<p>Some <strong>bold</strong> words, and a <a href="https://example.com">link</a>.</p>
```

In a page app: page.html(markdown.html(notes)). On a harbor server, put it in a template with [raw body].

Safe for what visitors write: any HTML in the text is shown as text, not run, and links can only go to web addresses, email addresses and pages of your own site, so a comment can't sneak in a script.

What it understands:

```text
# Heading, ## Smaller heading (to ######)
Paragraphs, separated by an empty line
**bold**, *slanted* or _slanted_, `code`, ~~crossed out~~
[words](address) and <https://plain.links>
- bullets (or * or +), and 1. numbered lists, nested by indenting
- [ ] to do, - [x] done
> quotes
``` fenced code ```, with a language: ```rove
--- for a line across
| tables | with | pipes |
```

### Functions

#### `markdown.html(source) <links: same | new_tab = same>`

The HTML for some Markdown text.

#### `markdown.inline(source) <links: same | new_tab = same>`

Only the inline parts (bold, links, code...) of one line, for a title or a label, with no <p> around it.

#### `markdown.plain(source)`

The text of the Markdown with the marks taken out: for a preview or a page's description.

*Made from the comments in [markdown.rv](markdown.rv). Read the file itself for every detail.*

### Words that arrive bit by bit

An answer an AI model is writing comes in small pieces, and turning all of it into HTML again for each one gets slower and slower. `markdown.grow` works out only the end again:

```rove
var words = markdown.Growing()
markdown.grow(words, "Some **bo")
markdown.grow(words, "ld** words")
print(words.blocks)     # ["<p>Some <strong>bold</strong> words</p>"]
```

`words.blocks` has the HTML of each paragraph, list or table, and the first `words.settled` of them won't change again. `markdown.grow` takes `<links: new_tab>`, as `markdown.html` does.

## Testing

```console
$ rove test .
```

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
