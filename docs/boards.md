# Rove on boards and with C++

Rove programs can run on microcontroller boards (an ESP32, a Raspberry Pi
Pico, a Teensy), the small computers inside robots, drones and gadgets,
and they can call C++ libraries directly, the way TypeScript uses
JavaScript libraries. The two go together: most robot hardware comes with
an Arduino library written in C++.

## Calling C++

`use cpp` names a C++ header, and each `cpp fn` line describes one C++
function with the same types as a `c fn` line. Here's a small C++
library, `motor.hpp`:

```rove file=motor.hpp
#include <string>
namespace geo {
inline double circle_area(double r) { return 3.141592653589793 * r * r; }
}
class Motor {
  public:
    explicit Motor(int pin) : pin_(pin) {}
    void spin(double speed) { speed_ = speed; }
    std::string name() const { return "motor on pin " + std::to_string(pin_); }
  private:
    int pin_;
    double speed_ = 0;
};
```

And a Rove program that uses it:

```rove
use cpp "motor.hpp"

cpp fn geo::circle_area(r: double) -> double    # in a namespace: circle_area
cpp fn Motor.new(pin: int)                      # make an object: motor_new
cpp fn Motor.spin(speed: double)                # a method: motor_spin(m, speed)
cpp fn Motor.name() -> text                     # std::string comes back as text
cpp fn Motor.delete()                           # free it: motor_delete(m)

let left = motor_new(4)
motor_spin(left, 0.5)
print(motor_name(left), circle_area(1))
motor_delete(left)
```

```output
motor on pin 4 3.1415926536
```

| `cpp fn` name | What it is | Called in Rove as |
| --- | --- | --- |
| `area` or `geo::area` | a function, maybe in a namespace | `area(...)` |
| `Motor::made` | a static method | `made(...)` |
| `Motor.new` | `new Motor(...)`: gives back a pointer | `motor_new(...)` |
| `Motor.spin` | a method, called on an object | `motor_spin(object, ...)` |
| `Motor.delete` | `delete` the object | `motor_delete(object)` |

`as` gives any of them another name. Overloads work: two `cpp fn` lines
can name the same C++ function with different types.

How it works: for each `cpp fn` line Rove writes a small C++ function with
a plain C name (`extern "C"`) that makes the real call, after a mark at
the end of the C it writes (see it with `rove c`). The `rove` command
compiles that part with the C++ compiler (`c++`, or `$ROVE_CXX`) and links
the two. The bridge:

- turns a Rove `pointer` into whatever pointer or reference the C++
  function takes, so `const Point &` and `Point *` both work;
- copies a `std::string` result, so it can come back as text;
- moves an object given back by value (like a `Point`) to a new one Rove
  holds as a pointer, to free with its `.delete`;
- catches C++ exceptions: they stop the Rove program with a report at the
  call, and `attempt` turns them into `err` values. A method called on
  `nothing` stops the same way, instead of crashing.

The same rules as for C apply: memory C++ gives you is yours to free, and
each `cpp fn` line must match the C++ function.

## Boards

```console
$ rove build robot.rv --board esp32
Made the sketch robot_board for esp32:esp32:esp32.
$ rove build robot.rv --board pico --upload /dev/ttyACM0
```

`rove build --board NAME` makes an **Arduino sketch**: a folder the
Arduino tools build and put on the board. If `arduino-cli` is installed
(or `$ROVE_ARDUINO_CLI` points to it), Rove builds it too, and
`--upload PORT` uploads it. Without it, open the folder in the Arduino
IDE. `rove build --board list` shows the boards Rove knows by name; any
other works by its full Arduino name, like `esp32:esp32:lolin32`.

A board needs a 32-bit chip and at least 128 KB of memory: a small
program uses about 20 KB while it runs. An Arduino Uno R3 (2 KB) or Uno
R4 (32 KB) is too small.

The sketch holds:

| File | What it is |
| --- | --- |
| `rove_program.c` | the program's C, with the runtime in board mode (`RV_BOARD`) |
| `rove_bridge.cpp` | the C++ bridge, if the program has `cpp fn` lines |
| `NAME.ino` | starts the program from Arduino's `setup()`, and gives the runtime the serial port, the clock and the pins |
| headers | the program's own `use c` and `use cpp` headers |

On a board:

- `print` goes out of the serial port (115200 baud), and so do `Stopped:`
  reports. After a stop, the board's light blinks fast.
- `time.now()` counts from when the board started; `time.sleep` waits.
- `time.date` knows only the zones `"UTC"` and `"local"` (which is UTC
  too): a board has no time zone database, so a zone by name, like
  `"Asia/Kolkata"`, stops with a clear report.
- There are no files, folders, other programs, terminal or network
  sockets: `files`, `process`, `system.run` and `net` stop with a clear
  report. Text patterns (`.matches`, `.find_all`) aren't there yet.
- Everything else is the same: the same checks before it runs, the same
  garbage collector (with smaller pages), the same numbers and text.

### `use board`: pins

| Function | What it does |
| --- | --- |
| `board.output(pin)` | use a pin as an output |
| `board.input(pin) <pull: none \| up \| down>` | use a pin as an input |
| `board.write(pin, on)` | turn an output on (`true`) or off (`false`) |
| `board.read(pin)` | `true` if an input is high |
| `board.analog_read(pin)` | the voltage on an analog pin, as a whole number |
| `board.analog_write(pin, level)` | 0 to 255 by switching fast (PWM) |
| `board.led()` | the pin of the board's own light |
| `board.on_board()` | `true` on a board, `false` on a computer |
| `board.pretend(pin, value)` | on a computer, what a pin reads |

On a computer the `board` functions pretend, so the same program runs, and
its tests pass, before it goes onto the board: what's written is kept, and
what's read is what `board.pretend` said.

For anything more (servos, displays, sensors on I2C), use the board's
Arduino library through `use cpp` and `cpp fn` lines.

### Robots

The `robot` package runs on boards unchanged: vectors, PID, smoothing,
timers and routes are plain Rove, and `robot.every(seconds, step)` is the
control loop. A rover that holds a heading (after `rove add robot`):

```rove ignore
use board
use math
use robot

var steer = robot.pid(1.5, 0.2, 0.1, 100)

fn step(dt):
    let heading = robot.map_range(board.analog_read(34), 0, 4095, 0, 360)
    let turn = robot.update(steer, robot.turn_to(heading, 90), dt)
    board.analog_write(18, round(math.clamp(150 - turn, 0, 255)))
    board.analog_write(19, round(math.clamp(150 + turn, 0, 255)))
    return true

robot.every(0.02, step)
```

## Testing without a board

`tests/board/run.sh` builds programs for a board and runs them in QEMU, on
an emulated ARM Cortex-M3, with a pretend Arduino core that prints what the
pins do. `tests/board/run.sh --check` runs every example that doesn't need
files and checks it prints the same as on a computer. See
[tests/README.md](../tests/README.md).
