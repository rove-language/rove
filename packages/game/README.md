# game

3D games in [Rove](https://github.com/rove-language/rove), for the browser and as an app, from one file.

![Smash: a car bursting through crates and an exploding barrel](smash.jpg)

[examples/smash.rv](examples/smash.rv) is the whole game in that picture, in about 50 lines.

![Midnight: a red sports car on a rainy city street, with neon shop signs mirrored in the wet road](midnight.jpg)

[examples/night.rv](examples/night.rv): a rainy city to smash up before the clock runs out, with traffic, chains of blasts, a boost and the police after you, in about 300 lines. [Play it](https://rove.conorg.live/midnight).

![Deepwood: a beach by a lake with a deer, a pig and a sheep, and a pickaxe in your hand](deepwood.jpg)

[examples/blocks.rv](examples/blocks.rv) is a world of blocks that never ends: make tools, dig for eight crystals, light the beacon, and mind what comes out at night. Under 100 lines. [Play it](https://rove.conorg.live/deepwood).

This is a whole game world, with roads, houses, trees, a sea and someone to walk around as:

```rove check
use game
use math

game.sky(17) <cloud: 0.4>
game.sea(0)
let way = game.road([[-60, -40], [-20, -10], [10, 10], [40, -20], [90, -10]])
game.land(300, fn(x, z) = 3 + 5 * math.sin(x / 40) * math.cos(z / 35))
game.put(game.house(), 12, 24) <turn: 3.14>
let _ = game.scatter([game.tree("round"), game.tree("pine")], 220, fn(x, z) = game.ground(x, z) > 2) <apart: 5>
var hero = game.add(game.person() <hat: "red">, 4, 0)

fn frame(dt):
    game.walk(hero, dt)
    game.follow(hero)

game.play(frame) <title: "A walk">
```

```console
$ rove add game
$ rove run walk.rv           # an app
$ rove web walk.rv           # in the browser
$ rove build walk.rv --web   # a folder for any web host
```

## What you get

- **Good pictures without trying.** Trees with thousands of leaves, sun and shadows that move with the hour, clouds, stars, water that mirrors the shore, grass, mist, lit windows with rooms behind them, glow. Light bounces, wet streets mirror what's above them, lamps glow in the fog, and clouds have depth. Everything is drawn from numbers: no image files.
- **Things behave.** Give a thing a weight and it falls, tumbles, stacks, floats and gets knocked about. Hit it hard enough and it breaks to pieces. Cars ride on springs and jump ramps. Ropes, hinges, motors, springs, pushes and explosions are one call each, and people go limp when a car hits them. The same numbers come out on a computer and in a browser.
- **Your own models and sounds.** `game.model("fox.glb") <tall: 0.9>` brings in what Blender and the free libraries save, with its pictures and bones. It stands, walks and runs by itself as it moves. `game.scene("level.glb")` brings in a whole level laid out in Blender, with everything findable by its name there.
- **Worlds of blocks.** Hills, woods, lakes and caves from one number, as far as anyone walks. Digging, building, tools to make, torchlight, running water, animals, and monsters in the dark are there already.
- **Little to write.** Walking, driving, cameras, collisions, touch controls, gamepads, sound and a map are one line each.
- **Tests that play.** `game.try_out` holds the keys and plays your game much faster than real time, with no screen.
- **Small.** The page above is about 1 MB, 250 KB compressed, with nothing else to download.

[AI-GUIDE.md](AI-GUIDE.md) is the whole guide on one page. [Tidepost](https://rove.conorg.live/tidepost) is a full game made with it:

![Tidepost: a post van by the sea in the evening](tidepost.jpg)

## What it needs

- In a browser: WebGL 2, which every current browser has.
- As an app on Linux or a Mac: SDL2 (`apt install libsdl2-2.0-0`, or `brew install sdl2`) and OpenGL 3.3. Tried on Linux; not yet on a Mac.
- Rove 0.8 or newer.

## Not there yet

Playing together over the network, Windows, and app stores.

The letters in `letters.h` are made from Roboto Bold, Apache 2.0.

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
