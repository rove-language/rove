# clockwork

Jobs that run by themselves, in Rove: on a schedule, when a file arrives, when another service calls, or after each other. They try again when something goes wrong, and tell you when trying again didn't help.

A package for [Rove](https://github.com/rove-language/rove). Made for Linux and macOS; so far it has been tested on Linux.

```text
use clockwork
use http

fn check_site(run):
    let page = http.get("https://example.com")?
    if page.status != 200:
        return err("the site answered {page.status}")

fn tell_me(failure):
    clockwork.phone("{failure.job} failed: {failure.why}")

clockwork.job("check the site", check_site) <every: "10 minutes", tries: 3>
clockwork.when_fails(tell_me)
clockwork.start()
```

That's a whole program. `rove run jobs.rv` starts it.

## Add it to a project

```console
$ rove add clockwork
```

That puts a copy in `rove_packages/clockwork/`, where you can read it and even change it. Then `use clockwork` in your program.

[GUIDE.md](GUIDE.md) goes from a first job to one that starts with the computer.

## Examples

- [examples/tidy](examples/tidy): sorts new downloads into folders by kind
- [examples/site](examples/site): tells your phone when a website goes down, and when it's back
- [examples/backup](examples/backup): packs a folder every night and keeps the last seven
- [examples/report](examples/report): emails the day's sales every weekday at six

## What it does for you

- **Schedules in words**: `<every: "weekday", at: "9am">`, or a cron line if you have one. Time zones and clock changes are handled.
- **Catches up**: a job whose time passed while the computer was off runs once when it's back.
- **Tries again**, waiting longer each time, and never repeats a `clockwork.step` that already went well, so nobody is charged twice.
- **Failures reach you**: a job that returns `err`, stops, crashes, hangs past its limit or is cut off by a power cut counts as failed, and `clockwork.when_fails` is called.
- **Remembers**: the last runs, why they failed, and everything they printed.

## The functions

| Function | For |
| --- | --- |
| `clockwork.job(name, action)` | a job set off by the clock: `every`, `at`, `cron`, `zone`, `missed` |
| `clockwork.watch(name, paths, action)` | a job set off by new or changed files |
| `clockwork.hook(name, path, action)` | a job set off by a web request: `token` |
| `clockwork.after(name, other, action)` | a job set off by another one going well |
| `clockwork.when_fails(action)` | what to do when a job has failed its last try |
| `clockwork.start()` | run them; last line of the program: `folder`, `at_once`, `port`, `host` |
| `clockwork.step(run, name, action)` | part of a job that must not be done twice |
| `clockwork.remember(run, name, value)`, `clockwork.recall(run, name, default)` | keep a value for later runs |
| `clockwork.retry(action)`, `clockwork.wait_until(check)` | try one shaky thing again; wait for something |
| `clockwork.slack`, `discord`, `telegram`, `phone`, `notify`, `email` | tell someone |
| `clockwork.secret(name)` | a password or address from `.env` or the environment |
| `clockwork.practice(files, body, query)` | a run to test a job's function with |

Every kind of job also takes `tries` (1), `wait` ("1 minute"), `limit` ("1 hour") and `keep` (30 runs).

## Tests

`rove test clockwork.rv` checks the parts. `rove test tests/whole.rv` starts real programs and breaks them: crashes, hangs, power cuts, missed times. It needs this folder where `use clockwork` finds it: put it in a folder and name that one in `ROVE_PATH`.

## License

Apache License 2.0. See [LICENSE](LICENSE).
