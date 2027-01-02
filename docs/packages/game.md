# `game`: 3D games

3D games from one file, for the browser (`rove build app.rv --web`) and as
an app (`rove run app.rv`, `rove build app.rv`). Light, shadows, sky, water,
grass and touch controls come by themselves: say what's in the world and
what the rules are. Lengths are metres. y is up. Turn 0 faces +z, and grows
to the left: ahead is `x + math.sin(turn), z + math.cos(turn)`. So for a camera
looking along +z the right of the screen is **-x**: on a map with north at +z, east is -x.

More about one function, with every setting: `rove settings game.NAME`. A word instead of a
name finds what's about it.
All of them: `rove settings game`. There's never a need to read game.rv, which is very long.

```rove ignore
use game

game.sky(17)                       # the hour, 0 to 24
game.sea(0)
let way = game.road([[-60, -40], [0, 0], [60, 20]]) <sides: 2>
game.land(300, fn(x, z) = 3 + 0.02 * x)   # after the roads: they shape it
game.put(game.house(), 14, 20) <turn: 3.14>
let _ = game.scatter([game.tree("round"), game.tree("pine")], 150, fn(x, z) = game.ground(x, z) > 2) <apart: 5>
game.light_road(way)
var hero = game.add(game.person() <hat: "red">, 9, 0) <name: "hero">
var coin = game.add(game.model([game.tube(0.5, 0.1) <look: metal, color: "gold", glow: 0.6>]), 9, 6) <name: "coin", solid: no>
var coins = 0

fn frame(dt):                      # called for every picture
    game.walk(hero, dt)
    game.follow(hero)
    if not coin.hidden and game.touching(hero, coin):
        coin.hidden = true
        coins += 1
        game.sound("coin")
        game.say("Found it!")
    game.words("{coins} coins", 20, 34)

game.play(frame) <title: "Coins">
```

Order: sky, sea, roads, `level`, `bare`, land, then things, then `play` last.

## The world
- `sky(hour) <cloud, mist, wind, warm: 0 to 1>`; call it in every frame for a passing day. `is_night()`. `<rain: 0 to 1>` wets the world: puddles, mirrors, drops; `<wet: 1>` alone is after the rain. `<west: 0.2>` says in which turn the sun goes down: `sky(17.3) <west: 0.2>` puts a low golden sun before a camera that looks along +z, with long shadows coming towards you, which looks best of all
- `sea(height) <waves: 0.3, color>`; call it again to let it rise. `sea_height()`, `depth(x, z)`
- `road(points, width = 7) <loop: yes, sides: 2, look: sand | stone | wood…, color, lines: no>` gives a road with `.spots`, `[[x, z], …]` 2 m apart
- `let town = city(3, 3) <names: "JAZZ, NOODLES", floors: 6, parks: 1>` is a whole city: streets with lights, shops, towers. Then `land(440, fn(x, z) = 0) <look: concrete, color: "grey">`. Blocks are 62 m apart round 0, 0. `.corners` `[[x, z], …]`, `.spots` on the pavements `[[x, z, turn along the street], …]`, `.streets` `.blocks` `.parks`. `random.seed` first keeps it the same
- `level(x, z, r, height)` flat ground. `bare(x, z, w, d)` no grass or scattered things
- `land(size, fn(x, z) = height) <look: land | lawn | sand | snow | rock, color, detail: 2>`
- `ground(x, z)`, `slope(x, z)`, `on_road(x, z)`, `floor_at(x, y, z)`
- `route(x, z, to_x, to_z)` the way along roads as `[[x, z], …]`, round what's flooded; `[]` if there's none
- `wall(x, z, w, d) <turn, y, h>` invisible wall

## Things
- Ready-made: `tree("round" | "pine" | "birch" | "bush" | "palm", which)`, `rock(which)`, `house(w, d, floors) <color, roof, shutters, wall: windows | brick | wood | stone, door, top: flat, shop: "RAMEN", sign>` (door on +z; `shop` puts lit windows, an awning and its name in neon on the ground floor), `tower(w, floors)`, `hanging_sign("JAZZ", color)`, `bench()`, `car() <body: small | van | truck | sport, color>`, `person() <shirt, trousers, hair, skin, hat>`, `lamp_post()`, `light_road(way, apart)`, `fence(long) <color>`, `hedge(long, h)`. To knock about: `crate(size) <color>`, `barrel() <color>`, `cone()`, `ramp(w, h, d)` (rises towards +z)
- Your own: `model([shapes])`. Shapes: `box(w, h, d, x, y, z)`, `ball(r, x, y, z) <tall>`, `tube(r, h, x, y, z) <top: r2>`, `roof(w, h, d, x, y, z)`, `blob(r, x, y, z) <rough>`, `outline([[z, y], …], w, x, y, z)`, `lathe([[r, y], …], x, y, z) <flat>` (smooth turned things: vases, limbs), `hull([[z, half width, bottom, top], …], x, y, z) <boxy, axle, trim>` (smooth bodies: cars, boats, planes). A shape's y is its underside. `neon("OPEN", x, y, z) <size: 1, color, up: yes>` words in glass tubes, facing +z. All take `<look, color, glow, turn, tilt, roll, solid: no>`
- Looks: plain metal glass brick wood stone concrete paint tiles cloth leaves rock snow sand road lawn windows marble rust chrome gravel bark leather ice lava. `glow: 3` is neon, and lights the fog and wet ground
- Colours: `"#c9a676"` or a name: red orange yellow gold green lime forest teal sky blue navy purple pink rose tan brown sand stone slate grey silver charcoal black white cream ivory terracotta…
- Moving parts: `m.parts.add(part(model, x, y, z) <moves: spin | sail | flap | leg | arm, speed, side>)`; `m` made with `var`. A `leg` swings as its thing walks; give the other one `side: -1`
- `put(model, x, z) <turn, size, y, tint, solid: no>`: never moves, costs almost nothing. Use it for scenery
- `scatter(model or [models], count, fn(x, z) = where) <apart, size, vary, area, x, z, solid: no>`
- `add(model, x, z) <name, turn, y, solid: no>`: can move. Fields to read and set: `x y z turn tilt roll size vx vy vz speed on_ground bump skid hidden lights tint glow r data` (`data` is a dict of your own). `remove(thing)`. Keep it in a `var`: a `let` is a locked copy

## Models and sounds from files
`model("fox.glb") <tall: 0.9>` is a model like any other, for `add`, `put` and `scatter`. Its pictures, colours, bones and movements come with it.
- Give `tall` in metres: files come in all sizes. `turn: 3.14` if it walks backwards, `solid: whole | parts | no` (`parts`: a box round each part, so a gate or a ruin can be walked through)
- Standing, walking, running and jumping play by themselves as it moves, when the file has movements named so. Others: `act(thing, "wave") <how: once | loop | stay, speed>`; part of the name will do; `act(thing, "")` ends it. `thing.model.moves` has the names, `thing.plays` the one it's in
- `.glb` only, not packed with Draco. Blender: File, Export, glTF 2.0. Free ones to use in any game (CC0): quaternius.com, kenney.nl, poly.pizza (look at each one's licence)
- `sound_file("door.wav", x, z) <loud: 0.6, pitch, far: 50>`, softer from afar; without a place, the same everywhere. `music("theme.wav")` goes round and round. An app plays `.wav`; a page also what its browser knows (mp3)
- Paths start from the folder the game runs in. `rove build --web` takes along the files whose paths are written out in the program; one put together like `"{name}.wav"` you copy yourself
- `rove web app.rv` shows a model, sound or picture again as soon as another tool saves it

```rove ignore
var hero = game.add(game.model("models/robot.glb") <tall: 1.8>, 0, 0) <name: "hero">
fn frame(dt):
    game.walk(hero, dt)            # walks, runs and jumps with its own legs
    game.follow(hero)
    if game.pressed("e"):
        game.act(hero, "wave")
```

### A whole level from Blender
`var level = game.scene("level.glb", ["coin", "door"])` puts everything there as it stands in Blender, with its lights.
- `level["coin"]` is a list of all called coin, coin.001, coin.002...; `level["door"][0]` is the one door. Names in the second list are things, like from `add`: move, hide, `remove` them. All else never moves and costs almost nothing, and has `.x .y .z .turn`
- An empty in Blender is a place: `let start = level["start"][0]`. Someone's front is -Y in Blender
- Custom properties are `.data`: `coin.data["worth"]`. Some do something: `weight` (it falls and can be pushed), `held`, `bounce`, `grip`, `breaks`, `solid` (false: walk through it)
- Everything is solid as it looks, arches and stairs too. Wide bumpy ground is the land: `ground(x, z)` works, so leave out `land`. Slopes that are a plain box are smooth, others are small steps
- Export with "Custom Properties" and "Punctual Lights" ticked, under Include. What's moved by an animation in Blender is only seen to move: move lifts and doors in code

## Physics
Nothing to set up. `add(model, x, z) <weight: 20>` (kilos; also `bounce: 0 to 1, grip, tilt, breaks`)
makes a thing fall, tumble, stack, float and get knocked about. Crates, barrels,
cones and cars have a weight already. Everything `put` is solid, sloped boxes too.
- `thing.bump` is how hard it was hit this frame, in m/s: over 3 is a good knock
- Crates break into planks when hit harder than 12 m/s. `<breaks: 8>` does that to anything, `<breaks: 0>` never; `shatter(thing)` at once. Then `thing.broken` and `thing.hidden` are true, and the pieces go by themselves
- `slow(0.25) <seconds: 1.2>` slows time for a jump or a crash. Crashing cars spark, sliding ones smoke and leave marks, by themselves
- `push(thing, x, y, z)` adds speed. `blast(x, y, z) <power: 14, reach: 9>` throws everything near, with fire, smoke and sound
- `let rope = tie(a, b)` or `tie(a, [x, y, z]) <long>`; `untie(rope)`. Ropes are drawn by themselves
- People push light things, stand on them, and are thrown aside by cars. Setting `x y z turn` moves a thing at once
- `add(crate(), x, z) <slides: yes>` never turns or tips over: pushed by someone it goes dead straight, for puzzles with plates and gates. Put the plate with `solid: no`, or its edge stops the crate
- `add(...) <held: yes>` moves only as you set it, and carries who and what stands on it: lifts, ferries, platforms
- `var j = joint(a, b, x, y, z) <axis: y>` joins two things at a place (`b` nothing: to the world). `kind: hinge | ball | fixed | slide`, `motor` (speed, rad/s or m/s) with `power`, `low` and `high` ends, `breaks` (force). Read `j.angle j.force j.broken`, set `j.motor j.low j.high`. `unjoin(j)`
- `spring(a, b or [x, y, z]) <long, stiff, damp: 0.2>`: `stiff` is how many kilos pull it a metre longer
- `limp(person) <seconds: 3>` lets someone fall like a doll, then get up; `stand(person)` at once. Cars and blasts do it by themselves. `person.limp` tells
- `ray(x, y, z, to_x, to_y, to_z, skip)` what's in the way: nothing, or `.thing .x .y .z .far .nx .ny .nz` (`.thing` is nothing for walls and ground). For shots, sight and sensors
- Your own car: a model with `weight`, and `wheels = [half the track, radius, front z, back z]`
- Things at rest cost nothing; a few hundred at once is fine

## Moving
- `walk(thing, dt) <speed, run, jump, swim: no>` (`no`: stays out of deep water) and `drive(car, dt) <speed, power, grip>` from keys, touch stick or gamepad. After `drive`: `car.bump` is how hard it hit, `car.skid` how much it slides
- By themselves: `go(thing, x, z, dt) <speed>` and `drive_to(car, x, z, dt) <speed>`, true once there; `move(thing, wx, wz, dt)`; `drive_by(car, gas, wheel, dt)`
- `hunt(wolf, hero, dt) <speed: 4.5, sees: 12, loses: 20, roams: 10, rest: 2>` an enemy: wanders where it was added, chases, goes round things, keeps out of water. True when it catches them, then nobody does for `rest` seconds. `creature("wolf" | "fox" | "deer" | "sheep" | "pig" | "chicken" | "slime" | "ghoul")` is a model that walks with its own legs
- `far(a, b)`, `touching(a, b, room)`
- Walls, houses, trees, ramps, other things, hills and deep water are handled

## Block worlds: dig, build, caves
A whole game to start from: `packages/game/examples/blocks.rv`.

```rove ignore
use game

game.blocks(10)
var me = game.add(game.person(), 0.5, 0.5)
game.give("torch", 16)

fn frame(dt):
    game.walk(me, dt)
    game.follow(me) <style: first>
    let did = game.mine(me, dt)
    if did != nothing and did["name"] == "crystal":
        game.sound("coin")
    let _ = game.craft({"4 planks": "1 log or birch", "wood pickaxe": "4 planks", "4 torch": "1 coal, 1 planks"})
    let _ = game.wild("sheep", 4, me, dt)
    let _ = game.wild("slime", 3, me, dt)

game.play(frame)
```

- `blocks(seed) <high: 64, sea: 24, hills: 14, caves, trees, size: 0, view: 96>`: hills, woods, lakes, caves and ores that never end (`size: 200` gives it an edge). Instead of `land` and `sea`. Or your own: `blocks(1, fn(x, y, z) = if y < 10: "stone" else: "air")`
- A block is a metre, and has whole numbers: block 3 goes from 3 to 4, so its middle is 3.5. `ground(x, z)` is the top
- `mine(me, dt) <free: yes>` is the player's hands: aim, hold to dig, right click or F to build, a row of slots. Gives `{did, name, x, y, z}` or nothing; did: dug, placed, hit, beat (something from `wild`), used (build button with something that's no block, like meat). The bag: `give(name, n)`, `has("log or birch")`, `spend(name, n)` (false if there are too few)
- `craft(recipes)` every frame: E or a button opens the list. Gives the name of what was made. Tools are named `wood|stone|iron|gold|diamond` + `pickaxe|axe|shovel|sword`, and dig faster, hit harder and show in the hand by themselves. With `craft`, rock is slow by hand
- `wild(kind, most, me, dt)` every frame keeps that many living round the player, and gives the list. sheep pig chicken deer fox wander, run when hit, leave wool or meat. slime ghoul come where it's dark (caves too, not near torches), hunt, and melt by day. `life -= game.bites()` every frame is what they did to you. `creature(kind)` is the model alone
- `goals([["Cut a tree", fn() = game.has("log") > 0], ...])` every frame shows what to do next; gives how many are done. `nearest_block("crystal", 40)`: {x, y, z, far} or nothing, for a `marker`
- `nature(dt)` every frame: wind, birds, crickets and fireflies, drips in caves. Steps sound by themselves. `icon("iron pickaxe", x, y, size)` draws a block or tool on the screen
- Yourself: `block_at(x, y, z)`, `place(x, y, z, "brick")`, `dig(x, y, z)`, `aimed()` {name, x, y, z, before}, `light_at(x, y, z)` 0 to 1
- Blocks: stone dirt grass sand water log leaves planks cobble glass brick snow coal iron gold diamond crystal torch "tall grass" poppy dandelion birch "birch leaves" needles bedrock "stone bricks" gravel lamp wool, and air
- Your own: `block("ruby") <look: "ore", color: "red", light: 7, hard: 1, gives: "gem">`. Looks: plain stone dirt grass sand bark leaves planks cobble glass brick snow ore crystal "stone bricks" gravel
- `cube("gold")` is a loose block to `add`. `blast` leaves a hole. Water runs into what's dug beside it. People and `go` hop over one block
- `remember("world", me)` every frame keeps it all for next time: blocks, bag, goals, place. Or only the blocks: `save("world", built())`, and after `blocks(same seed)`: `build_again(load("world"))`

## Camera, keys, screen
- `follow(thing) <far, high, style: behind | fixed | above | side | first>` (`fixed` never turns, so up is always +z, or the way of `face(turn)`, and it sees through trees and walls in front of the thing), `look(x, y, z, at_x, at_y, at_z)`, `face(turn)`, `shake(0.4)`, `lens(metres in focus) <blur: 0.5, film: natural | warm | cold | noir | vivid | dream>`: 0 keeps all sharp
- `held("e")`, `pressed("space")`, `stick()` {x, y}, `pointer()`, `button("e", "OPEN")` a thumb button on touch screens, `on_touch()`
- `words(text, x, y) <size, color, align: left | center | right, bold: no>`, `♥ ★` work too, `panel(x, y, w, h)`, `bar(x, y, w, share)`, `ring(x, y, r, share)`, `dot(x, y, r)`, `map_of(thing, x, y, r, [[x, z, color]], route)`, `marker(text, x, y, z)`, `say(big, small)`, `wide()`, `high()`. A y below 0 counts from the bottom; with `align: right`, x counts from the right
- `menu(["Play", ["Buy", "20 coins"]], y)` gives the number chosen, or nothing. `tapped(x, y, w, h)`

## Light, puffs, sound
- `lamp(x, y, z)` stays, lit at night. For this frame: `light(x, y, z) <color, bright, reach>`, `beam(x, y, z, turn)`. `thing.lights = true` for a car's
- `puff(x, y, z) <what: smoke | dust | spray | sparks | glow | fire, count, size>`
- `sound("coin" | "hit" | "jump" | "win" | "lose" | "click" | "splash" | "horn" | "step" | "power")`, `tone(pitch) <seconds, loud, slide, shape>`, `hum(name, pitch, loud)` each frame, `music("calm" | "bright" | "tense" | "")`
- `save(name, value)`, `load(name, default)` keep text between visits. `time()`, `finish()`

## Test it without a screen
Keep the game in `mygame.rv` with a `start()` that calls `play`, and `main.rv` that
only calls it, so tests can `use mygame`. Nothing needs a window until `play`.

```rove ignore
test "walking ahead reaches the coin":
    game.hold("up")
    let took = game.try_out(mygame.frame, 20, fn() = mygame.coins == 1)
    expect took < 20
```

- `clear()` takes away all that was added (not what was `put`): for another go, and first in each test
- `hold("up shift")`, `press("e")`, `try_out(frame, seconds, until)` plays much faster than real time
- `seen()` what the camera sees, in words; `words_shown()`, `things_said()`, `sounds_heard()`
- A picture, when you need one: `SHOT=a.png@3 HOLD="up" SIZE=960x600 rove run main.rv` plays 3 s, saves a.png and prints `seen()`. Look at one picture after building the world, then rely on tests. In a browser without a graphics card (a cloud computer) the game draws plainer pictures by itself, about 8 a second: judge the rules there, and the looks with SHOT or with `?level=3` after the address, which is what players see. The game keeps its own speed either way, in steps of at most 0.05 s
- A film: `FILM=folder@2@6` saves 60 pictures a second, from second 2 to 6
- `random.seed(1)` first in a test makes it the same every run

## Going fast
`put` over `add`. Make a model once and add it many times: 50 cars of one `let taxi = car()` are drawn as one. Aim for under 300 things that move. Skip work for what's
far from the player. Far models get fewer corners, and slow computers
fewer effects, by themselves.
