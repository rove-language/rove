# godot

Write your game's code in [Rove](https://github.com/rove-language/rove), and keep the rest of how you work: the Godot editor, your scenes, your pictures and sounds, and any GDScript you have.

![A red ball rolling through a ring of gold coins on a green floor, with the score in the corner](example/coins.png)

[example/](example) is that game: an ordinary Godot project, whose two kinds of node are about 50 lines of Rove.

## Add it to a project

```console
$ cd my-godot-game
$ rove add godot
```

Write `game.rv` in the same folder, then:

```console
$ rove build game.rv --godot
Built rove/game.linux.x86_64.so
```

That also writes `game.gdextension`, which tells Godot about it. Your node kinds are now in the editor's list of nodes. Build again after a change: an open editor loads the new one by itself, and keeps what you typed in the inspector.

Put `rove/` in `.gitignore` if everyone on the project has Rove. Leave it in when they don't.

## Using it

[AI-GUIDE.md](AI-GUIDE.md) is the whole guide, on one page.

## What's been tried

With Godot 4.8 on Linux: the example, hot reload in the editor, thousands of nodes, changing scenes, and calls from and to GDScript. The builds for Windows and Mac are made on Linux with `zig`, and haven't been tried with Godot there. Exported games haven't been tried either. Android, iOS and the web aren't there yet.

Against GDScript with types, on the same computer: a loop of 36 million sums took 0.25 s in Rove and 2.5 s in GDScript. 20,000 nodes that each make three small calls to Godot every frame took 26 ms a frame in Rove and 7 ms in GDScript, as every call from Rove looks the name up again. A game that's mostly calls to Godot isn't faster for being in Rove; one with a lot to work out is.
