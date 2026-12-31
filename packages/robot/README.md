# robot

Building blocks for robot programs: vectors, angles, PID control, smoothing, timing and paths. Not a ready-made robot, but the pieces most robot code needs.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add robot
```

That puts a copy in `rove_packages/robot/`, where you can read it and even change it. Then `use robot` in your program.

## Examples

- [examples/altitude.rv](examples/altitude.rv): holding a drone at an altitude with PID control

## Using it

Not a ready-made robot: the pieces most robot code needs, so you can build your own drone, rover or arm on top of them.

```text
vectors      Vec, vec, plus, minus, times, length, distance, unit, dot,
             rotate, heading, from_heading, lerp
angles       wrap, turn_to
control      Pid, pid, update, reset
shaping      clamp, deadband, ramp, map_range
smoothing    Smoother, smoother, smooth, Window, window, average_of,
             median_of
timing       Timer, timer, elapsed, restart, every
paths        path_length, point_along, closest, Route, route, next_goal

use robot
var steer = robot.pid(2.0, 0.1, 0.4)
let turn = robot.update(steer, robot.turn_to(heading, goal_heading), 0.1)
```

Angles are in degrees: 0 points along x, 90 along y. Distances are in whatever unit you use (meters, say). Things that remember (Pid, Smoother, Window, Timer, Route) change as they work, so make them with var.

### Types

#### `robot.Vec`

A point or a direction in 2D.

```text
x: number = 0
y: number = 0
```

#### `robot.Pid`

A PID controller. Give it the error (how far off you are) at each step; it gives back how hard to correct:

```text
p: the error now, times kp
i: the error added up over time, times ki (fixes a steady drift)
d: how fast the error is changing, times kd (damps overshoot)
```

`limit` caps the output, and stops the i part growing past it.

```text
kp: number
ki: number = 0
kd: number = 0
limit: any = nothing
total: number = 0
last: any = nothing
```

#### `robot.Smoother`

Smooths jumpy sensor readings: each new reading moves the value only part of the way (`weight`, from 0 to 1). Small weights are smoother but slower.

```text
weight: number
value: any = nothing
```

#### `robot.Window`

The last few readings, for averages that ignore older ones.

```text
size: number
readings: list = []
```

#### `robot.Timer`

A stopwatch.

```text
started: number
```

#### `robot.Route`

Waypoints to visit in order, and which one is next.

| Field | About |
| --- | --- |
| `points: list` |  |
| `reach: number = 0.1` | Close enough to a waypoint to count as reached. |
| `next: number = 0` |  |

### Functions

#### `robot.vec(x, y)`

A `Vec` from x and y.

#### `robot.plus(a, b)`

Two vectors added.

#### `robot.minus(a, b)`

The vector from `b` to `a`: `a` minus `b`.

#### `robot.times(v, k)`

A vector scaled by `k`.

#### `robot.dot(a, b)`

The dot product of two vectors.

#### `robot.length(v)`

How long the arrow is.

#### `robot.distance(a, b)`

How far apart two points are.

#### `robot.unit(v)`

The same direction, length 1. A zero vector stays zero.

#### `robot.rotate(v, degrees)`

Turned by an angle, counterclockwise.

#### `robot.heading(v)`

The direction it points, in degrees.

#### `robot.from_heading(degrees, size = 1)`

An arrow pointing at `degrees`, this long.

#### `robot.lerp(a, b, part)`

Part of the way from a to b: 0 is a, 1 is b, 0.5 halfway.

#### `robot.wrap(angle)`

The same angle moved into -180 to 180.

#### `robot.turn_to(from, to)`

The shortest turn from one heading to another: positive turns left.

#### `robot.pid(kp, ki = 0, kd = 0, limit = nothing)`

#### `robot.update(controller, error, dt)`

One step: the error now, and the seconds since the last step.

#### `robot.reset(controller)`

Forget the past, as when starting a new move.

#### `robot.clamp(x, limit)`

x kept between -limit and limit. nothing means no limit.

#### `robot.deadband(x, band)`

Small values count as zero, like a joystick resting near the middle.

#### `robot.ramp(current, target, step)`

Move from `current` toward `target`, but by no more than `step`. Use it every tick to speed up or slow down smoothly.

#### `robot.map_range(x, in_low, in_high, out_low, out_high)`

A value from one range moved to another: map_range(512, 0, 1023, 0, 100) is about 50.

#### `robot.smoother(weight)`

#### `robot.smooth(s, reading)`

#### `robot.window(size)`

#### `robot.remember(w, reading)`

#### `robot.average_of(w, reading)`

The average of the last few readings, after adding this one.

#### `robot.median_of(w, reading)`

The middle of the last few readings, after adding this one. One wild reading can't move it, so it's good against glitches.

#### `robot.timer()`

#### `robot.elapsed(t)`

Seconds since it started.

#### `robot.restart(t)`

#### `robot.every(seconds, step, limit = 0)`

A control loop: call step(dt) every `seconds`, keeping to that pace, until step gives back false or `limit` seconds have passed (0: no limit). dt is the real time since the last step. Gives back how many steps ran.

#### `robot.path_length(points)`

How far it is along a path of points.

#### `robot.point_along(points, far)`

The point `far` along a path from its start. Past the end it's the end.

#### `robot.closest(points, p)`

Where the point of a list closest to `p` is.

#### `robot.route(points, reach = 0.1)`

#### `robot.next_goal(r, position)`

The waypoint to head for from `position`, moving on past any already reached. nothing once the route is done.

*Made from the comments in [robot.rv](robot.rv). Read the file itself for every detail.*

## Testing

```console
$ rove test .
```

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
