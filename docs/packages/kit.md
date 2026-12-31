# `kit`: pieces for page apps

```text
use page
use kit

var tab = "Profile"
var asking = false

fn view():
    return page.column([
        kit.nav([["Home", "/"], ["Settings", "/settings"]]),
        kit.tabs(["Profile", "Billing"], tab, fn(t) = choose(t)),
        page.button("Delete account", fn() = ask()) <look: danger>,
        kit.dialog(asking, "Delete your account?", [
            page.paragraph("This can't be undone."),
            page.button("Delete", delete) <look: danger>,
        ], fn() = close()),
        kit.toasts(),
    ])
```

Each piece is a page node, like page.button's, so they mix with the rest of page and go through pipelines (|> page.with_class(...)) the same way. Like the rest of page, they show what your variables say: kit.tabs shows the tab you pass as chosen, and calls on_choose when another is clicked, so keeping it in a variable is up to you. That way nothing on the page can disagree with your data.

The look follows page's own, light or dark with the visitor's computer. Every piece has a kit-... CSS class for changing it.

## Functions

### `kit.tabs(names, chosen, on_choose)`

A row of tabs. chosen is the one showing; on_choose(name) is called with the one clicked. Show what goes with each tab under it yourself:

```text
kit.tabs(["Day", "Week"], showing, fn(t) = pick(t))
```

### `kit.nav(links) <brand: text = "">`

Links along the top: a list of [words, route] pairs. The one for the page that's showing is marked, so people can see where they are.

### `kit.pager(count, current, on_choose)`

Page numbers: « 1 2 3 … 9 ». current counts from 1; on_choose(n) gets the number clicked.

### `kit.dialog(open, title, kids, on_close) <width: number = 480>`

A dialog over the page, while open is true. on_close() is called by its × button, by Escape, and by a click outside it.

### `kit.toast(words) <look: plain | good | bad = plain, seconds: number = 4>`

Show a short message in the corner for a few seconds: kit.toast("Saved") <look: good>. Put kit.toasts() in your view, once, for them to show up.

### `kit.toasts()`

Where toasts show: put it in your view once.

### `kit.fold(title, kids) <open: yes | no = no>`

A title that opens to show more when clicked. <open: yes> starts open.

### `kit.badge(words) <look: plain | good | warn | bad = plain>`

A small label, like a count or a status.

### `kit.progress(fraction) <label: text = "">`

A bar that fills up: fraction from 0 to 1.

### `kit.spinner(label = "Loading")`

A spinning circle, for while something loads.

### `kit.stat(label, value, note = "")`

A number to notice, with what it is: kit.stat("Visitors", 1204, "+12% this week").

### `kit.grid(kids) <min: number = 220>`

Pieces in a grid of columns at least <min:> pixels wide, as many as fit.

### `kit.empty(words, action = nothing)`

What to show when a list is empty.

### `kit.problems(list) <title: text = "">`

A list of what's wrong, like the problems from shape.check, or nothing when there are none.


---

*This page is made from the comments in `kit.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/kit). Add it with `rove add kit`. Read the file itself for every detail.*
