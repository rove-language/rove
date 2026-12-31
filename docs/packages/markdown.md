# `markdown`: Markdown into HTML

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
term, then : what it means, on the next line
&nbsp; and other HTML entities
| tables | with | pipes |
```

## Types

### `markdown.Growing`

Words that arrive bit by bit, like an answer an AI model is writing. Make one with var words = markdown.Growing(), and give each new piece to markdown.grow. words.blocks then has the HTML of each paragraph, list, table and so on, and the first words.settled of them won't change again.

| Field | About |
| --- | --- |
| `blocks: list = []` |  |
| `settled: number = 0` |  |
| `open: text = ""` | What the blocks after those were made from. |


## Functions

### `markdown.html(source: text) <links: same | new_tab = same, ids: no | yes = no>`

The HTML for some Markdown text.

<ids: yes> gives each heading an id made from its words, like <h2 id="function-settings">, so a link can go straight to it with page.html#function-settings. Leave it off for what visitors write.

### `markdown.inline(source: text) <links: same | new_tab = same>`

Only the inline parts (bold, links, code...) of one line, for a title or a label, with no <p> around it.

### `markdown.plain(source: text)`

The text of the Markdown with the marks taken out: for a preview or a page's description.

### `markdown.grow(growing: Growing, words: text) <links: same | new_tab = same>`

More words. Only the end is worked out again, so a long answer stays quick.

```text
var words = markdown.Growing()
markdown.grow(words, "Some **bo")
markdown.grow(words, "ld** words")     # words.blocks is ["<p>Some <strong>bold</strong> words</p>"]
```


---

*This page is made from the comments in `markdown.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/markdown). Add it with `rove add markdown`. Read the file itself for every detail.*
