# `cli`: colors, tables, boxes and progress bars

```text
use cli
cli.print("[bold green]Saved![/] 3 files in [cyan]backup/[/]")
cli.success("tests passed")
cli.table([["Name", "Score"], ["Mia", 91], ["Zed", 78]])
```

Functions that show something (show, success, table, box, rule) print it. Functions that make text (paint, render, progress) give it back, for you to print or use in other text.

Styles are words, in any order:

```text
colors      black red green yellow blue magenta cyan white, the same
            with bright_ in front (bright_red), and orange pink purple
            violet teal gray brown gold lime navy olive maroon sky coral
            mint lavender
exact       #ff8800 (red, green, blue in hex), or a number from 0 to 255
            for the terminal's 256 colors
background  on, then a color: "white on blue"
looks       bold dim italic underline strike reverse
```

Colors show only when printing to a terminal. When the output goes to a file or another program they're left out, so the text stays plain. The NO_COLOR environment variable turns them off too, and FORCE_COLOR on.

This file is written in Rove: the colors are the terminal's escape codes, text starting with the character \u{1b}.

## Example

Colors and styles appear only when the output is a terminal (and
`NO_COLOR` isn't set), so this prints plain text into a file or pipe:

```rove
use cli

cli.table([["Name", "Score"], ["Ava", 91], ["Leo", 70]])
cli.box("All done!")
print(cli.progress(3, 4, 20))
cli.success("saved")
cli.show("[bold]Hi[/] there")
print(cli.paint("plain here", "bold green"))
```

```output
┌──────┬───────┐
│ Name │ Score │
├──────┼───────┤
│ Ava  │    91 │
│ Leo  │    70 │
└──────┴───────┘
╭───────────╮
│ All done! │
╰───────────╯
━━━━━━━━━━━━━━━─────  75%
✓ saved
Hi there
plain here
```

## Functions

### `cli.args()`

The words typed after the program's name: rove run app.rv one two

### `cli.colors(on)`

Turn colors on or off for the rest of the program.

### `cli.paint(words, style)`

The text in a style, like paint("Done", "bold green").

### `cli.plain(styled)`

Text without its color codes, to measure how wide it looks.

### `cli.render(markup)`

Text with [style] ... [/] marks turned into colors. Marks can be inside each other. Write [[ for a real [.

### `cli.show(markup)`

Print text with [style] marks: show("[bold]Hi[/] there").

### `cli.success(message)`

Print a line with a green ✓ in front.

### `cli.failure(message)`

Print a line with a red ✗ in front.

### `cli.warning(message)`

Print a line with a yellow ! in front.

### `cli.info(message)`

Print a line with a blue • in front.

### `cli.width()`

How many characters wide the terminal is (80 if it can't tell).

### `cli.rule(title = "", style = "dim")`

A line across the screen, with a title in the middle if there is one.

### `cli.box(message, style = "dim")`

Text in a box with round corners. `style` colors the border.

### `cli.table(rows, style = "dim")`

A table: the first row is the heading. Numbers line up on the right.

### `cli.progress(done, total, size = 30, style = "green")`

A progress bar as text, like ━━━━━━━━━━──────────  50%

### `cli.status(markup)`

Show a status line that replaces itself each time (only in a terminal). End it with `status_done`.

### `cli.status_done(markup = "")`

Clear the status line, and print a last line in its place if there is one.

### `cli.spinner(step)`

One frame of a small spinning wheel, for a status that keeps going: a different frame for each step.


---

*This page is made from the comments in `library/std/cli.rv`. Read the file itself for every detail.*
