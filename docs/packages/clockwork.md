# `clockwork`: jobs that run by themselves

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

A job is a name, a function, and what sets it off:

```text
clockwork.job(name, action) <every: "weekday", at: "09:00">   the clock
clockwork.watch(name, "inbox", action)       new or changed files
clockwork.hook(name, "/paid", action) <token: ...>   a web request
clockwork.after(name, "backup", action)      another job going well
```

The function gets one value, a Run, which says what set it off. The run fails if the function gives back err(why), or if it stops. A failed run is tried again as often as <tries: ...> says. When the last try fails, the function given to clockwork.when_fails is called, so a failure reaches someone.

The program is its own command line: `rove run jobs.rv` starts it, and `rove run jobs.rv list`, `run NAME`, `history`, `again NAME` and `once` look at it and drive it by hand (`help` shows them all).

Each run is a program of its own (this program, started again for one job). So jobs run side by side, a job that hangs is ended at its limit, and one that crashes takes nothing else with it. It also means that a variable changed in one run is back to its start in the next: keep what should last with clockwork.remember and clockwork.recall.

What happened is kept in a folder called .clockwork, next to where the program runs: when each job is next due, the last runs and everything they printed. A program that is stopped and started again carries on from there.

Inside the package:

```text
clockwork.rv  this file: jobs, running them, and the command line
times.rv      schedules: words like "weekday" and "9am", and cron lines
messages.rv   Slack, Discord, Telegram, phones, email, and secrets
```

Made for Linux and macOS, and so far tested on Linux.

## Types

### `clockwork.Run`

One run of a job: what its function is given.

| Field | About |
| --- | --- |
| `job: text` |  |
| `try_number: number = 1` | 1 the first time, 2 when trying again, and so on. |
| `failed_before: number = 0` | How many runs in a row failed before this one, so a job can say "it works again". |
| `files: list = []` | For clockwork.watch: the files that are new or changed. |
| `body: text = ""` | For clockwork.hook: what was sent, and the ?name=value parts of the address. The body is text: json.parse(run.body) reads JSON. |
| `query: dict = {}` |  |
| `folder: text = ""` | Where this run keeps its things, for step, remember and recall. |
| `memory: text = ""` |  |

### `clockwork.Failure`

A job that failed its last try: what clockwork.when_fails is given.

| Field | About |
| --- | --- |
| `job: text` |  |
| `why: text` | Why, in one line. |
| `tries: number` |  |
| `in_a_row: number` | How many runs of this job have failed since one last went well. To hear about a broken job once and not each time: if failure.in_a_row == 1. |
| `output: text` | The end of what the run printed. |
| `log: text` | The file that has all of it. |


## Functions

### `clockwork.job(name, action) <every: text = "", at: text = "", cron: text = "", zone: text = "local", tries: number = 1, wait: text = "1 minute", limit: text = "1 hour", missed: run | skip = run, keep: number = 30>`

A job set off by the clock. `every` is a length of time ("10 minutes", "hour") or days ("day", "weekday", "weekend", "monday", "monday, thursday", "month", "15th", "last day"), with `at` for the time of day ("09:00", "9am", "9am, 5pm"; midnight unless you say). `cron` takes a cron line instead. `zone` is a time zone like "Asia/Kolkata"; "local" is this computer's. With none of these, it runs only by hand.

`tries` is how often to try before giving up, `wait` how long before the second try (each wait after that is twice as long), `limit` the longest a try may take ("none" for no limit). `missed` is what to do about a time that passed while the program or the computer was off: run it once, late, or skip it. `keep` is how many past runs to remember.

### `clockwork.watch(name, paths, action) <already_there: skip | run = skip, tries: number = 1, wait: text = "1 minute", limit: text = "1 hour", keep: number = 30>`

A job set off by files: when one is added to a folder, or changed, the job runs with its path in run.files. `paths` is a file, a folder (watched all the way down) or a list of them. A file counts once it has stopped growing. Hidden files and half-finished downloads don't count, and neither do files being deleted. Files that arrive while the program is off are found when it starts. `already_there` is what to do with the files that are there the very first time.

### `clockwork.hook(name, path, action) <token: text = "", tries: number = 1, wait: text = "1 minute", limit: text = "1 hour", keep: number = 30>`

A job set off from the web: a POST to this path on the port that clockwork.start listens on. The answer goes out at once (202 Accepted) and the job runs after. A request must bring the token, as ?token=... in the address or in an "Authorization: Bearer ..." header, so strangers can't set it off. `<token: "none">` lets anyone.

### `clockwork.after(name, other, action) <tries: number = 1, wait: text = "1 minute", limit: text = "1 hour", keep: number = 30>`

A job set off by another one going well.

### `clockwork.when_fails(action)`

What to do when a job has failed its last try: a function that gets a Failure. Usually it sends a message.

### `clockwork.start() <folder: text = ".clockwork", at_once: number = 4, port: number = 8700, host: text = "localhost">`

Run the jobs, until the program is stopped. This comes last, after every job is made. The words after the program's name choose something else to do: see `help`.

`folder` is where to keep what happened. `at_once` is how many jobs may run side by side. `port` and `host` are where hooks are listened for: "localhost" hears only this computer, "" any computer.

### `clockwork.step(run, name, action)`

Do part of a job once. If the run fails later on and is tried again, a step that already went well isn't done again: its value comes from the first time. So an order isn't charged twice because the email after it failed. The value has to be something JSON can hold. A step whose action gives back err(why) fails the run.

### `clockwork.remember(run, name, value)`

Keep a value for this job's later runs, even after a restart.

### `clockwork.recall(run, name, default = nothing)`

A value kept with remember, or `default` if there's none yet.

### `clockwork.retry(action) <tries: number = 3, wait: text = "1 second">`

Do something that can fail, up to `tries` times, and give back its value. For one shaky part of a job; <tries: ...> on the job itself tries the whole of it again.

### `clockwork.wait_until(check) <limit: text = "1 minute", look: text = "1 second">`

Wait until check() gives back true, looking every so often. Stops if the limit passes first.

### `clockwork.practice(files_given = [], body = "", query = {})`

A Run to try a job's function with, in a test: `expect tidy(clockwork.practice(["a.txt"])) == ok(1)`.

### `clockwork.secret(name)`

A secret, like a password, by name: from the environment, or from a file called .env with lines like NAME=value. Stops if it isn't there.

### `clockwork.phone(words) <to: text = "", server: text = "https://ntfy.sh">`

Send a notification to your phone with the free ntfy app. The topic you follow in the app is the secret NTFY_TOPIC. Anyone who knows a topic can read it, so choose one nobody would guess.

### `clockwork.slack(words) <to: text = "">`

Send a message to a Slack channel. The address is the secret SLACK_WEBHOOK (Slack calls it an incoming webhook) unless you say.

### `clockwork.discord(words) <to: text = "">`

Send a message to a Discord channel, whose webhook address is the secret DISCORD_WEBHOOK unless you say.

### `clockwork.telegram(words) <to: text = "", server: text = "https://api.telegram.org">`

Send a Telegram message from your bot. The secrets are TELEGRAM_TOKEN (from @BotFather) and TELEGRAM_CHAT (who it goes to).

### `clockwork.email(to, subject, words)`

Send an email. `to` is an address, or several with commas. The mail server and account are the secrets EMAIL_SERVER (like smtps://smtp.gmail.com:465), EMAIL_USER, EMAIL_PASSWORD, and EMAIL_FROM if it isn't the same as the user.

### `clockwork.notify(words) <title: text = "Clockwork">`

Show a message on this computer's screen.


---

*This page is made from the comments in `clockwork.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/clockwork). Add it with `rove add clockwork`. Read the file itself for every detail.*
