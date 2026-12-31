# page

Web apps that run in the browser, built from plain values: a `view` function says what the page shows, and the page follows your variables.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add page
```

That puts a copy in `rove_packages/page/`, where you can read it and even change it. Then `use page` in your program.

Programs that use it are built for the browser:

```console
$ rove web app.rv            # try it, reloading when you save
$ rove build app.rv --web    # a folder for any web host
```

## Examples

- [examples/counter.rv](examples/counter.rv): the smallest app: a number and two buttons
- [examples/todos.rv](examples/todos.rv): a to-do list: typing, ticking, filtering, remembering between visits, and style tags
- [examples/signup.rv](examples/signup.rv): a form that says what's wrong, and boxes tied to a dictionary
- [examples/gallery.rv](examples/gallery.rv): every piece page has, on one page
- [examples/bounce.rv](examples/bounce.rv): a small game: a canvas, frames and keys

And in harbor's repository, `examples/shopping`: a web app on a server, its pages made of these pieces.

## Style tags: how things look, without CSS

Every piece takes the same style settings, with words for sizes instead of CSS units. A typo, like `<gap: lage>`, is caught before the app runs.

```text
page.column([
    page.heading("Planets") <size: huge, color: "navy">,
    page.card(facts) <pad: large, round: large, shadow: soft, width: narrow>,
]) <gap: large, align: center>
```

| Setting | Choices |
| --- | --- |
| `size` | small, normal, large, huge |
| `weight` | normal, bold |
| `color`, `background` | a colour like `"tomato"` or `"#1e90ff"`, or the theme's own: `"accent"`, `"soft"`, `"danger"`, `"panel"`, `"line"`, `"ink"` |
| `pad` (space inside) | none, small, normal, large |
| `gap` (space between what's inside) | none, small, normal, large |
| `align` | start, center, end |
| `width` | narrow, half, full |
| `round` (corners) | none, small, large |
| `shadow` | none, soft, strong |
| `glow` | a colour: a soft light around the piece |
| `glass` | none, soft, strong: see-through, blurring what's behind |
| `pin` | top, bottom, full: stays put while the page scrolls (full fills the window, behind everything) |
| `stick` | top: scrolls with the page until it reaches the top, then stays |
| `place` | top_left, top, top_right, left, center, right, bottom_left, bottom, bottom_right: where a piece sits inside page.layers |
| `caps` | yes, no: capital letters |
| `spacing` | tight, normal, wide: space between letters |
| `line` | tight, normal, loose: space between lines of text |
| `loop` | spin, pulse, float, twinkle, breathe: moves over and over; `seconds:` sets how long one goes |
| `hover` | lift, grow, glow, brighten: what happens under the mouse |
| `smooth` | seconds: changes to the piece ease in over that time, like `<smooth: 0.4>` |

Each one's default, `auto`, leaves the piece as it is. `page.styled(node) <...>` puts the same settings on a piece made elsewhere, like a `kit` dialog. One look for the whole app:

```text
page.theme() <mode: dark, accent: "teal", font: "serif", corners: large>
page.theme() <font: "Inter", titles: "Inter Tight">     # any Google font, loaded for you
```

`background` also takes colours that fade into each other, from `page.fade`:

```text
page.card(facts) <background: page.fade(["#1e3a8a", "black"])>
page.group([]) <background: page.fade(["white", "gold", "orange"]) <way: ball>>
```

`<way:>` is down (the default), across, corner, round, or ball (a sphere lit from its top left).

Layout, in pieces of its own:

```text
page.grid(cards) <columns: 3, narrow: 1, gap: large>   # 3 across, 1 on a phone
page.layers([sky, picture, words])                      # on top of each other, first at the back
page.layers([map, page.muted("Drag to turn") <place: bottom, caps: yes, spacing: wide>])
```

`page.with_style` and `page.style` still take CSS, for anything the tags don't cover.

## Pages a server sends

The same pieces work in a program on a server. `page.document` writes them out as a whole HTML page, so the visitor sees it at once and the browser has nothing to run. With [harbor](https://github.com/rove-language/rove/tree/main/packages/harbor):

```text
use harbor
use page

var notes = ["Learn Rove"]

fn home(request):
    return harbor.html(page.document(page.column([
        page.heading("Notes"),
        page.bullets(notes),
        page.form([page.field("words"), page.button("Add")], "/notes"),
    ])) <title: "Notes">)
```

- Style tags work as they do in the browser. `page.theme() <...>` and `page.style(css)`, called once as the server starts, count for every page.
- There's no Rove running in the page, so a piece can't call a function when it's clicked or typed in: `page.document` stops, and says which piece. Send a form to an address, as here, or give a piece harbor's `live-` attributes: `|> page.with({"live-post": "/like"})`.
- `page.to_html(node)` is a part of a page, for the answer to a live request.
- `page.link("About", "/about")` leads to `/about` on the server.
- Whatever a visitor typed is made safe; only `page.html` is left as it is.

## Using it

```text
use page

var count = 0

fn add():
    count += 1

fn view() = [
    page.heading("Clicks: {count}"),
    page.button("Add one", add) <look: primary>,
]

page.show(view)
```

Add page to a project with `rove add page`. Build an app with `rove web counter.rv` (it opens at http://localhost:8000 and reloads when you save) or `rove build counter.rv --web` for a folder to put on any web host.

How it works: view() gives back what the page should look like right now, built from the pieces below. After anything your code does (a click, a timer, an answer from a server) the page asks view() again and changes only the parts of the page that are different. So your code changes plain variables, and never the page itself: there's nothing to keep in step.

A piece of the page (a "node") is a dictionary: its HTML tag, its attributes, the functions to call for its events, and what's inside it. Text, numbers and lists of nodes can go anywhere a node can; nothing is left out, so page.when(done, ...) works in a list.

A server can send the same pieces as a finished page, with nothing to run in the browser: see page.document.

Built on the js library, which this file uses to talk to the page. The other side is rove-web.js, which comes with Rove (library/web/ in its repository).

### Functions
#### `page.show(view) <title: text = "", look: simple | none = simple, at: text = "#app">`

Show view() on the page now, and again after every change. <look: none> leaves out the plain built-in look, for pages with their own CSS. <at:> says where: a CSS selector for an element already on the page. <title:> is for the browser's tab.

view() can give back one piece, or a list of them: a list goes one under another, as in page.column.

#### `page.redraw()`

Draw again now. Only needed when something outside your code changed what view() would give back.

#### `page.title(words)`

The browser tab's title.

#### `page.style(css)`

Add CSS to the page, like page.style("h1 \{ color: tomato \}"). In a server, call it once as the program starts: every page.document has it.

#### `page.heading(words) <level: number = 1>`

A title on the page. <level: 2> and up for smaller ones, to 6.

#### `page.paragraph(words)`

A paragraph of text.

#### `page.muted(words)`

Quieter text, for hints and details.

#### `page.bold(words)`

Bold text, to put inside a paragraph or anywhere.

#### `page.slanted(words)`

Slanted (italic) text.

#### `page.button(label, on_click = nothing) <look: plain | primary | danger | subtle = plain>`

A button. on_click is a function, with no values or with one: the click (a dictionary with "x", "y", "shift" and so on). In a page.form, leave on_click out for the button that sends the form: page.button("Save").

#### `page.text_box(value, on_change) <kind: text = "text", hint: text = "", name: text = "">`

A box to type in. value is what it shows; on_change(text) is called as the text changes, to keep it in a variable:

```text
page.text_box(name, fn(t) = set_name(t)) <hint: "Your name">
```

<kind:> is the HTML input type, like "email", "password" or "number" (a number box still gives text: number(t) turns it into a number). <name:> names it in a page.form. Every box with an on_change takes nothing for it too: then only the form reads the box.

#### `page.text_area(value, on_change) <rows: number = 4, hint: text = "", name: text = "">`

A bigger box to type in, over several lines.

#### `page.edit(store, key, label = "") <kind: text = "text", hint: text = "", rows: number = 1>`

A box that keeps what's in it in a dictionary of yours, by its key, so there's no function to write:

```text
var find = {"words": "", "stocked": false}

page.edit(find, "words") <hint: "Search">
page.edit(find, "stocked", "Only in stock")
```

What's in the dictionary says what kind of box it is: true or false makes a box to tick, a number a box for numbers (find["age"] stays a number), and text a box to type in. label goes next to it. <kind:> is the HTML input type for a box of text, like "email", "password" or "date", and <rows: 3> makes a bigger box, over several lines. page.pick is the same for a list to choose from.

#### `page.pick(store, key, choices, label = "")`

A list to choose one from that keeps the choice in a dictionary of yours, by its key, as page.edit does. A choice can be [value, words], to show other words than the value that is kept:

```text
page.pick(order, "size", ["small", "large"], "Size")
page.pick(order, "to", [[1, "Mia"], [2, "Leo"]], "For")
```

#### `page.file_box(label, on_files) <kinds: text = "", many: no | yes = no>`

A button that lets somebody choose a file from their computer. Then on_files gets a list with one dictionary for each: its "name", "kind" (like "image/png"), "size" in bytes, and "file", which is what wire.form sends.

```text
page.file_box("Add a photo", picked) <kinds: "image/*", many: yes>
```

page.on(piece, "paste", ...) and "drop" have files too: event["files"].

#### `page.checkbox(ticked, on_change, label = "") <name: text = "">`

A box to tick, with a label. on_change(ticked) gets true or false.

#### `page.choose(choices, chosen, on_change, label = "") <name: text = "">`

A list to choose one from. on_change(choice) gets the chosen text. A choice can be [value, words]: the words are shown, and chosen and on_change go by the value.

#### `page.slider(value, low, high, on_change) <step: number = 1>`

A slider for a number from low to high. on_change(n) gets a number.

#### `page.link(words, to)`

A link. To another page of this app: page.link("About", "/about"), which page.route() then gives back. Or anywhere: page.link("Rove", "https://..."). An address that is code, like "javascript:...", is made harmless, so an address a visitor typed is safe to show.

#### `page.image(source, about = "")`

A picture, by its address. about says what it shows, for people who can't see it.

#### `page.row(kids)`

Pieces side by side, wrapping onto more lines when there's no room.

#### `page.column(kids)`

Pieces one under another, with some space between.

#### `page.card(kids)`

Pieces in a box with a border.

#### `page.group(kids)`

Pieces together, with nothing added: for page.with_class and the like.

#### `page.grid(kids) <columns: number = 2, narrow: number = 1>`

Pieces in a grid of equal columns, <columns: 3>, filling row by row. On a narrow screen (a phone) it has <narrow:> columns instead, 1 unless you say: page.grid(cards) <columns: 3, narrow: 1, gap: large>.

#### `page.layers(kids)`

Pieces on top of each other, the first at the back: a sky, then the picture, then the words. Each fills the whole space.

#### `page.bullets(items)`

A list with bullets. Each item is a node, or text.

#### `page.numbered(items)`

A list with numbers.

#### `page.table(rows, header = [])`

A table: rows is a list of lists. header, if given, is the top row.

#### `page.form(kids, on_submit)`

A form. When it's sent (a button in it, or Enter in a box), on_submit gets a dictionary of what's in each named field, and the form empties:

```text
page.form([page.field("email") <kind: "email">, page.button("Join")], joined)
```

fn joined(fields) then reads fields["email"]. If something's wrong with what was typed, give back err("Use 8 characters or more"): the form shows the words, and keeps what was typed so it can be put right. An address in place of the function sends the form to a server, as a POST request, and shows the page it answers with: page.form([...], "/notes").

#### `page.field(name, label = "", value = nothing) <kind: text = "text", hint: text = "", rows: number = 1>`

A box for a page.form, by its name. Unlike page.text_box, what's typed isn't kept in a variable as it changes: the form hands it all over when it's sent. <kind: "checkbox"> makes a box to tick (true or false), and the HTML input types like "email", "password" and "date" work too.

value is what's in it to begin with. As in page.edit, true or false makes a box to tick and a number a box for numbers, so a form for changing something can be page.field("price", "Price", item["price"]). <rows: 3> makes a bigger box, over several lines.

#### `page.entry(hint, then) <button: text = "Add">`

A form of one box and a button, for adding to a list, sending a message and the like. then(words) gets what was typed, without spaces around it, and isn't called for an empty box. It can give back err(why), as in page.form.

```text
page.entry("What needs doing?", add)
```

#### `page.canvas(id, width, height)`

A canvas to draw on with page.draw, by its id.

#### `page.element(tag, kids = [], attrs = {})`

Any HTML element: page.element("section", [...], {"class": "intro"}).

#### `page.html(code)`

HTML written out, shown as it is. Only for HTML you wrote yourself: never put what a visitor typed in here (it could run their script).

#### `page.when(condition, node)`

A node only when something is true: page.when(saving, page.muted("Saving...")).

#### `page.with(node, attrs)`

A copy of a node with more HTML attributes: page.with(node, {"title": "Hi"}).

#### `page.with_class(node, name)`

A copy with a CSS class added.

#### `page.with_style(node, css)`

A copy with some CSS of its own: page.with_style(node, "color: tomato").

#### `page.with_id(node, id)`

A copy with an id, for CSS, page.focus and page.draw.

#### `page.with_key(node, key)`

A key tells items in a list apart when the list changes, so each keeps its place on the page (what's typed in it, where it's scrolled to). Give each item its own, like the id of what it shows.

#### `page.disabled(node, yes)`

Can't be clicked or changed while yes is true.

#### `page.on(node, event, handler)`

Call handler(event) when an event happens on the node, like page.on(node, "mouseover", hovered). The event is a dictionary of what happened: "value", "checked", "key", "x", "y", "shift"...

#### `page.instead()`

Inside a handler: do this instead of what the browser does by itself. Without it, Enter in a text area also starts a new line.

```text
fn typed(event):
    if event["key"] == "Enter" and not event["shift"]:
        page.instead()
        send()
```

#### `page.on_enter(node, then)`

Call then() when Enter is pressed in a box.

#### `page.after(seconds, then)`

Call then() once, after some seconds.

#### `page.every(seconds, then)`

Call then() every so many seconds, until it's stopped.

#### `page.every_frame(then)`

Call then(seconds) before each frame the screen draws (about 60 a second), with the seconds since the last one: for games and animation.

#### `page.cancel(timer)`

Stop a timer from page.after, page.every or page.every_frame.

#### `page.route()`

Which page of the app is showing, like "/" or "/about", from the end of the address (#/about). page.link and page.go change it; the page is drawn again when it does.

#### `page.route_parts()`

The parts of a route, like ["notes", "3"] for "/notes/3".

#### `page.go(path)`

Show another page of the app, like page.go("/notes/3").

#### `page.save(key, value)`

Keep a value under a name.

#### `page.load(key, default = nothing)`

The value kept under a name, or default if there isn't one.

#### `page.keep(key, value)`

Keep a value saved from now on: whenever what value() gives back has changed, it's saved again. With page.load, a variable is remembered between visits in two lines:

```text
var todos = page.load("todos", [])
page.keep("todos", fn() = todos)
```

#### `page.forget(key)`

Throw away the value kept under a name.

#### `page.focus(selector)`

Put the typing cursor in an element, by CSS selector, like "#name".

#### `page.on_key(handler)`

Call handler(key) for keys pressed anywhere but in a box: key is a dictionary with "key" (like "ArrowLeft" or "a"), "shift", "ctrl"...

#### `page.size()`

How big the browser window is: {"width": ..., "height": ...}.

#### `page.draw(canvas_id, steps)`

Draw on a canvas, by its id, with a list of steps:

```text
page.draw("board", [["clear"], ["fill", "tomato"], ["circle", x, y, 10]])
```

Steps: ["clear"], ["fill", color], ["stroke", color], ["width", n], ["font", "16px sans-serif"], ["rect", x, y, w, h], ["outline", x, y, w, h], ["circle", x, y, r], ["line", x1, y1, x2, y2], ["text", words, x, y].

#### `page.document(node) <title: text = "", look: simple | none = simple, language: text = "en">`

A whole web page as HTML text, showing a node (or a list of them) as page.show would, with everything page.theme and page.style set. <title:> is for the browser's tab, <look: none> leaves out the plain built-in look, and <language:> is the one the words are in, like "en" or "hi".

#### `page.head(kids)`

Things for the page's head, from anywhere in a page a server sends: page.document moves them up there. In a live answer they are left out.

```text
page.head([page.element("link", [], {"rel": "icon", "href": "/icon.png"})])
```

#### `page.about(words) <title: text = "", picture: text = "", address: text = "", find: yes | no = yes>`

What this page is about, in a sentence or two, for search engines and for the card that shows when somebody shares a link to it:

```text
page.about("Stoneware mugs, made by hand in Pune.") <picture: "https://.../mug.jpg">
```

title is for the card, and address the page's own full address, when it can be reached at several. <find: no> asks search engines to leave the page out, like a basket or somebody's order.

#### `page.facts(data)`

Facts about a page in the shape search engines read (schema.org), so a product can show its price and stars in the results:

```text
page.facts({"@type": "Product", "name": "Mug", "offers": {...}})
```

#### `page.to_html(node)`

A node, or a list of them, as HTML text: a part of a page, like the answer to a live- request. Everything in it is made safe, so what a visitor typed shows as they typed it (only page.html is left as it is).

#### `page.reply(piece, live = false)`

How a server sends a piece a route gave back. Hand it to harbor, and routes answer with pieces:

```text
fn home(request) = [page.heading("Notes"), page.bullets(notes)]

harbor.serve({"/": home}, page.reply)
```

It's page.document, with the first heading as the title. A live request gets only the piece, to swap into the page.

#### `page.styled(node)`

The same style tags on a piece made somewhere else, like a kit dialog: page.styled(dialog) <shadow: strong>.

#### `page.fade(colours) <way: down | across | corner | round | ball = down>`

Colours that fade into each other, for <background:>:

```text
page.card(parts) <background: page.fade(["#1e3a8a", "black"])>
page.group([]) <background: page.fade(["white", "gold", "orange"]) <way: ball>>
```

<way: down> goes top to bottom, across goes left to right, corner from the top left, round from the middle out, and ball lights a sphere from its top left, for planets, buttons and bubbles.

#### `page.theme() <mode: auto | light | dark = auto, accent: text = "", font: text = "", titles: text = "", corners: auto | none | small | large = auto>`

The look of the whole app, set once, next to page.show:

```text
page.theme() <mode: dark, accent: "teal", font: "serif", corners: large>
```

mode is light or dark (auto follows the computer's own setting). accent is the colour of links, main buttons and color: "accent". font is serif, sans, mono or the name of any Google font, like "Inter", which is loaded for you; titles is the same for headings. corners is how round buttons, boxes and cards are.

*Made from the comments in [page.rv](page.rv). Read the file itself for every detail.*

## Testing

```console
$ rove test .
```

And in a real browser, with Playwright (`npm i playwright`): one view shown by `page.show` and by `page.document`, which must give the same page.

```console
$ node tests/on_a_server.js path/to/rove
```

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
