# motion

Animation for page apps: easing, tweens, springs, reveals, and scenes you can turn in 3D.

A package for [Rove](https://github.com/rove-language/rove). Add it with `rove add motion`, then `use motion` next to `use page`.

```text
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

## Turning in 3D

```text
page.group([
    motion.turn(page.group(planets), yaw, tilt) <x: -camera_x, y: -camera_y>,
]) |> motion.stage() <depth: 1500> |> page.on_drag(dragged)
```

- `motion.stage(node) <depth: 1200>`: what's inside is seen in 3D, from that many pixels away.
- `motion.turn(node, yaw, tilt) <x:, y:, scale:>`: turned yaw degrees round and tilt degrees back.
- `motion.face(node, yaw, tilt)`: inside a turned piece, turned back to face the viewer, for labels and round things.

Read [motion.rv](motion.rv) for every function: the comments explain each one.

## License

Licensed under the [Apache License 2.0](LICENSE-APACHE).
