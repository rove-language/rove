# `motion`: animation for page apps

```text
use page
use motion

let grow = motion.tween(0, 100, 0.8) <curve: back>
var follow = motion.spring(0)

fn view():
    motion.toward(follow, mouse_x)
    return page.column([
        page.paragraph("{round(motion.now_value(grow))}%"),
        page.element("div", ["•"]) |> motion.move(motion.spring_value(follow), 0),
        page.heading("Hello") |> motion.reveal(shown) <from: up, delay: 0.1>,
    ])

page.show(view)
motion.keep_drawing()
```

Two ways to move things, and they mix:

Time in your code. motion.now() is a clock in seconds. A tween goes from one number to another over some seconds, a spring follows a target with some bounce, and motion.loop and motion.wave repeat forever. motion.keep_drawing() draws the page every frame, so view() sees them change.

Transitions in the browser. motion.reveal, motion.fade and the other pieces below set CSS on a node; when what you pass changes (shown becomes true), the browser slides it smoothly on its own. They cost nothing between changes, so a long page can reveal hundreds of things.

Curves (the <curve:> setting) say how a move speeds up and slows down:

```text
linear       the same speed all the way
ease_in      starts slow          ease_out   ends slow (the default)
ease_in_out  starts and ends slow
back         goes a little past the end, and comes back
elastic      wobbles at the end, like a spring
bounce       bounces at the end, like a dropped ball
expo         very fast, then a long gentle stop
```

## Functions

### `motion.now()`

Seconds since the program started, with fractions (time.now). It works the same outside a browser, so tests of tweens and springs can run with `rove test`.

### `motion.keep_drawing(then = nothing)`

Draw the page every frame, so tweens, springs, loops and waves move. Gives back a timer for page.cancel. then, if given, is called each frame with the seconds since the last one, like page.every_frame.

### `motion.ease(t) <curve: linear | ease_in | ease_out | ease_in_out | back | elastic | bounce | expo = ease_out>`

t from 0 to 1, shaped by a curve: 0 at the start, 1 at the end.

### `motion.mix(a, b, t)`

Between a and b: a when t is 0, b when t is 1.

### `motion.clamp(x, low, high)`

x, kept from low to high.

### `motion.progress(x, low, high)`

How far x is from low to high, from 0 to 1 (kept in that range).

### `motion.loop(seconds)`

From 0 to 1 and again, every so many seconds: for things that repeat.

### `motion.wave(seconds) <offset: number = 0>`

From -1 to 1 and back, smoothly, every so many seconds. <offset:> shifts it by a fraction of a turn, so many things can wave out of step.

### `motion.stagger(i, each = 0.06)`

The delay for item number i of many that start one after another.

### `motion.tween(from, to, seconds) <curve: linear | ease_in | ease_out | ease_in_out | back | elastic | bounce | expo = ease_out, delay: number = 0>`

A move from one number to another, starting now (or after <delay:> seconds). motion.now_value gives where it is.

### `motion.now_value(t)`

Where a tween is now.

### `motion.finished(t)`

Has a tween finished?

### `motion.retarget(t, to)`

The same tween, from where it is now to a new number.

### `motion.spring(value) <stiffness: number = 170, damping: number = 22>`

A spring resting at value. Keep it with var, since it changes as it moves. <stiffness:> makes it quicker, <damping:> calmer: 170 and 22 settle without much bounce, 300 and 10 wobble.

### `motion.toward(s, target)`

Set where a spring is heading.

### `motion.spring_value(s)`

Where a spring is now. Each call moves it on by the time since the last.

### `motion.resting(s)`

Has a spring stopped, near its target?

### `motion.move(node, x, y) <scale: number = 1, rotate: number = 0>`

A copy of a node moved by x and y pixels (and <scale:>, <rotate:> in degrees). Changes each frame are smooth; no transition is added.

### `motion.stage(node) <depth: number = 1200>`

A copy of a node that its 3D pieces are seen through, from <depth:> pixels away: smaller is closer, and more dramatic.

### `motion.turn(node, yaw, tilt) <x: number = 0, y: number = 0, scale: number = 1>`

A copy of a node turned in 3D: yaw degrees round, then tilt degrees back. What's inside keeps its own 3D, so it can be turned too. <x:> and <y:> then slide it across its own turned plane, in pixels.

### `motion.face(node, yaw, tilt)`

A copy of a node inside a turned one, turned back to face the viewer.

### `motion.fade(node, amount)`

A copy of a node seen through `amount`, from 0 (gone) to 1 (fully there).

### `motion.reveal(node, shown) <from: up | down | left | right | fade | scale | blur = up, delay: number = 0, seconds: number = 0.9, distance: number = 40>`

A copy of a node that slides into place when shown becomes true, and back out when it's false. The browser does the moving, over <seconds:>.

### `motion.smooth(node) <seconds: number = 0.5, curve: text = "cubic-bezier(.2,.7,.2,1)">`

A copy of a node whose CSS changes are smoothed by the browser over <seconds:>, for hovers, toggles and sizes: motion.smooth(box) |> ...

### `motion.split(words, style_of) <by: words | letters = words>`

Text split into words (or <by: letters>), each its own span, so each can move on its own: style_of(i, count) gives the CSS for piece i.


---

*This page is made from the comments in `motion.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/motion). Add it with `rove add motion`. Read the file itself for every detail.*
