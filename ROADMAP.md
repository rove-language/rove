# Rove roadmap

This is the public plan for where Rove is going. It's a plan, not a
promise: things move as we learn. For what works today, see
[STABILITY.md](STABILITY.md).

## Now: v0.7 (today)

Rove compiles to C and runs on Linux and macOS. It has settings tags,
records, `match`, errors as values, tests, tasks, pipelines and sections, calling
C, a standard library (math, files, time, random, json, system, net,
process, cli, compare, http, js). Programs also run in web browsers,
built as WebAssembly, in place of JavaScript or TypeScript. Everything for
one kind of program is a package in its own folder in
[`packages/`](packages), added with `rove add`: `harbor` and `cellar` for servers, `page`, `wire`, `kit`,
`motion`, `shape`, `markdown` and `chart` for apps in the browser, and `robot` and
`robot_sim`. The Rove Book and full docs are
written, and every example in them is run on each change.

## Next: making it easy to start

- `rove fmt` to tidy code
- An online playground running the real compiler
- Editor support: syntax colours and errors in VS Code
- Signed releases (ready-made downloads: done)
- Types that say a call may fail (`T!`)

## Then: robots and devices

- Tasks that wait at the same time, `spawn` and `await`: done. Next: channels
- `<parallel: yes>` on loops
- More settings on lists, numbers and loops (`size`, `overflow`, `simd`, ...)
- Easier builds for small boards such as the Raspberry Pi (microcontroller
  boards like the ESP32 and Pi Pico: done, with `rove build --board`)
- More `robot` features: sensors, motors, simple path planning

## Later: toward 1.0

- Windows support
- A package registry: publish packages and add them by name
- `memory` setting: `owned` and `manual` memory alongside garbage collection
- `import c` to read C headers directly, and `import python` (calling C++
  with `cpp fn` lines: done)
- **1.0**: a stability promise. Code that works on 1.0 keeps working on
  every 1.x release.

## Have an idea?

Open an [issue](https://github.com/rove-language/rove/issues) that starts with
"Proposal:".
See [CONTRIBUTING.md](CONTRIBUTING.md#proposing-a-language-change).
