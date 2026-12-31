# robot_sim

A simulated 2D robot, built on [robot](https://github.com/rove-language/rove/tree/main/packages/robot), to try robot programs on without a robot.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add robot_sim
```

That puts a copy in `rove_packages/robot_sim/`, where you can read it and even change it. Then `use robot_sim` in your program.

`rove add robot_sim` brings robot along too.

## Examples

- [examples/waypoints.rv](examples/waypoints.rv): driving through waypoints, with the path drawn as a text map

## Using it

Built on the robot package's building blocks (vectors, angles, PID and routes), so it's also an example of putting them together.

```text
use robot_sim
var bot = robot_sim.new(0, 0)
let trip = robot_sim.follow(bot, [[4, 0], [4, 3]]) <tuning: precise>
robot_sim.draw(trip, [[4, 0], [4, 3]])
```

x and y are in meters, and the heading is in degrees: 0 faces along x, 90 faces along y. Needs the robot package too: rove add robot

### Functions

#### `robot_sim.new(x, y, heading = 0)`

A simulated robot at (x, y), facing `heading` degrees. Make it with `var`.

#### `robot_sim.follow(bot, waypoints, max_seconds = 120) <tuning: smooth | fast | precise = smooth, log: turns | ticks | quiet = turns>`

Drive `bot` through each point in `waypoints`, in order. Changes `bot` as it goes, and gives back the trip: one [x, y] for every tick.

```text
<tuning: smooth | fast | precise>  how the controller is tuned
<log: turns | ticks | quiet>       what to print on the way
```

#### `robot_sim.drive(bot, speed, turn_rate, dt = DT)`

Move the bot for one tick: forward at `speed` m/s while turning at `turn_rate` degrees per second.

#### `robot_sim.trip_length(trip)`

How long a trip is, in meters.

#### `robot_sim.draw(trip, waypoints, scale = 0.25)`

Draw a trip as a map made of text: . for the path, o for a waypoint, and S where it started. Each character is `scale` meters wide, and each line twice that tall, since letters are about twice as tall as they are wide.

#### `robot_sim.point(p)`

A point as a robot.Vec, from a Vec or an [x, y] list.

*Made from the comments in [robot_sim.rv](robot_sim.rv). Read the file itself for every detail.*

## Testing

```console
$ rove test .
```

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
