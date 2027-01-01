# `godot`: code for games made in Godot

Write a game's code in Rove, in a project made with the Godot editor (4.4 or
newer). Scenes, pictures, sounds, shaders and GDScript stay as they are. Rove
makes **kinds of node**: each is in Godot's "Create New Node" list and can be
named in a `.tscn` file.

```rove ignore
use godot

fn ready(me):
    me.data.turns = 0                                     # your own values: me.data
    godot.on(me, "body_entered", fn(body) = taken(me, body))

fn frame(me, dt):
    me.data.turns += dt
    godot.call(me, "rotate_y", [dt * 2])

fn taken(me, body):
    godot.send(me, "taken", [godot.get(me, "worth")])
    godot.remove(me)

godot.node("Coin", "Area3D", ready: ready, frame: frame,
    inspector: {"worth": 5}, signals: ["taken"])
```

```text
rove add godot                       # once, in the project's folder
rove build game.rv --godot           # after every change; the editor loads it by itself
godot --headless --path . --quit-after 120     # two seconds of the game with no screen: shows prints and mistakes
```

In a scene file the new kind is a type, and its settings are properties:

```text
[node name="Coin" type="Coin" parent="."]
worth = 10.0
```

## The one rule

**Everything Godot has keeps its name from Godot's documentation.**
- `godot.get(thing, "position")`, `godot.set(thing, "position", [0, 2, 0])`
- `godot.call(thing, "apply_central_impulse", [[0, 5, 0]])`: what it takes goes in a list, and a place in that list is a list too

A wrong name stops with the closest right one. What goes in and comes back:

| Godot | Rove |
| --- | --- |
| `int`, `float` | number |
| `String`, `StringName`, `NodePath` | text |
| `Vector2`, `Vector3`, `Color`, `Quaternion`, `Rect2`... | a list of numbers: `[x, y, z]`, `[r, g, b, a]` |
| `Array` and the packed arrays, `Dictionary` | list, dict |
| `null` | `nothing` |
| a node, a resource, `Transform3D`, `Basis`, `Callable` | a `Thing`: give it to `get`, `set` and `call` |

Colours are numbers from 0 to 1. To make a value of a certain kind: `godot.value("Transform3D")`,
`godot.value("Quaternion", [[0, 1, 0], 0.5])`.

## node(name, base, ...)

All by name, all but the first two can be left out:
- `ready: fn(me)`, `frame: fn(me, dt)` every picture, `physics: fn(me, dt)` 60 times a second (move bodies here)
- `input: fn(me, event)`, `unhandled_input`, `gui_input`, `draw: fn(me)`, `enter: fn(me)`, `leave: fn(me)`, `forces: fn(me, state)` (`_integrate_forces`)
- `inspector: {"speed": 5, "title": "Hi", "fast": true, "tint": [1, 0, 0, 1], "power": godot.slider(5, 0, 20), "mode": godot.choice(["easy", "hard"])}`.
  Read and change them with `get` and `set`. Numbers there can have a point
- `signals: ["taken"]`
- `methods: {"hit": hit}` with `fn hit(me, power)`: GDScript calls `node.hit(3)`, and Rove `godot.call(node, "hit", [3])`

Call `node` at the top level of the file, after the functions or before them. The program's top level runs once, when Godot loads it: there's no scene yet, so do the rest in `ready`.

## The scene

- `godot.find(me, "../Player")`: a node, by its path from `me`. Keep it in `me.data` when you need it every frame
- `godot.make("OmniLight3D", {"light_energy": 3})` or `godot.make("res://enemy.tscn", {"position": [0, 1, 0]})`, then `godot.add(parent, child)`
- `godot.remove(node)`, `godot.there(node)` says whether one still is, `godot.same(a, b)`
- `godot.load("res://coin.wav")`: pictures, sounds, materials, scenes
- `godot.on(node, "pressed", fn() = ...)`: the function takes as many values as the signal carries
- `godot.send(me, "taken", [5])`
- `godot.after(me, 1.5, fn() = ...)`: in so many seconds

A node of a kind made in Rove has the same `data` wherever you find it, so
`var player = godot.find(me, "../Player")` and then `player.data.score += 1` works. It must be `var`, not `let`.

## The player

- `godot.stick("ui_left", "ui_right", "ui_up", "ui_down")` gives `[x, y]`; `godot.axis("ui_left", "ui_right")` from -1 to 1
- `godot.held("jump")`, `godot.pressed("jump")` (just now): actions of the project's input map. `ui_...` are always there
- `godot.key("W")`, `"Space"`, `"Shift"`: held down, with no input map

## The rest of Godot

- `godot.the("Input")`, `"Engine"`, `"OS"`, `"Time"`: what there's one of
- `godot.class_call("FileAccess", "open", ["user://save.txt", 1])`: a method of a kind
- `godot.constant("Mesh", "PRIMITIVE_LINES")`: a number with a name
- `print` shows in Godot's Output. A mistake stops only the function it's in, and shows with its file and line: twice, then it's quiet

## Good to know

- Walking: in `physics`, `set` a `CharacterBody3D`'s `"velocity"`, then `call` `"move_and_slide"`
- Each `get`, `set` and `call` goes through Godot and takes about a third of a millionth of a second. Sums are about ten times as fast as in GDScript, so do thousands of sums in Rove and give Godot the result
- Don't change a node from a spawned task: `await` it, or look at it in `frame`
- For players on other computers: `rove build game.rv --godot --target x86_64-windows-gnu`, `aarch64-macos`, `x86_64-macos`, `x86_64-linux-gnu`. Needs `zig`. Then export in Godot as always. Phones and the web aren't there yet
