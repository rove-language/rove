# Automating things with clockwork

## 1. A first job

Make a folder, add the package, and write `jobs.rv`:

```text
use clockwork

fn hello(run):
    print("Hello! This is try {run.try_number}.")

clockwork.job("hello", hello) <every: "10 seconds">
clockwork.start()
```

```console
$ rove add clockwork
$ rove run jobs.rv
Running 1 job. Ctrl-C stops.
  hello: every 10 seconds, next Mon 4 Jan, 09:00
09:00:10  hello  started
09:00:10  hello  done in 0.2 seconds
```

What a job prints isn't shown there, because many jobs may run at once. It's kept: `rove run jobs.rv log hello` shows it.

You don't have to wait for the clock to try a job. In another window, or with nothing running:

```console
$ rove run jobs.rv run hello
Hello! This is try 1.
✓ hello went well in 0.2 seconds
```

`list` shows every job, when it's next due and how it last went. `history` shows the last runs. `help` shows the rest.

## 2. When

| Write | For |
| --- | --- |
| `<every: "10 minutes">` | also "30 seconds", "hour", "2 hours"; counted from midnight, so "hour" is on the hour |
| `<every: "day", at: "02:30">` | "9am", "9:30 pm", "noon"; several with commas: "9am, 5pm" |
| `<every: "weekday", at: "9am">` | also "weekend", "monday", "monday, thursday" |
| `<every: "month">` | the 1st; also "15th", "1st, 15th", "last day" |
| `<cron: "*/5 9-17 * * mon-fri">` | a cron line |
| `<zone: "Asia/Kolkata">` | that place's clock, wherever the computer is |

A schedule that makes no sense, like 31 February, stops the program as it starts.

If the computer was off at 02:30, the job runs once when it's back. For a job that's no use late, like a good morning message, say `<missed: skip>`.

When clocks go forward over a job's time, it runs an hour later that day. When they go back, it runs once. If a job is still busy when its time comes again, that time is skipped, and the program says so.

## 3. When a file arrives

```text
fn invoice(run):
    for path in run.files:
        print("read {path}: {files.lines(path).length} lines")

clockwork.watch("invoices", "inbox", invoice)
```

The job runs when files in `inbox` are new or have changed, once they've stopped growing. Files that came while the program was off are found when it starts. The files that are there the very first time are left alone, unless you say `<already_there: run>`.

If a job writes new files, put them outside the folder it watches, or they'll set it off again.

## 4. When something calls

```text
fn paid(run):
    let order = json.parse(run.body)
    print("order {order["id"]} is paid")

clockwork.hook("paid", "/paid", paid) <token: clockwork.secret("HOOK_TOKEN")>
clockwork.start() <port: 8700>
```

A POST to `http://localhost:8700/paid?token=...` sets it off. The caller gets its answer at once, and the job runs after, so a slow job doesn't keep it waiting. It listens to this computer only; `<host: "">` hears others too. For the internet, put a proxy that does HTTPS (Caddy, nginx) in front.

## 5. When it goes wrong

A run fails if its function gives back `err(why)`, or stops (as it does when something in it fails and nothing looks at the result), or crashes, or takes longer than its `limit` (an hour unless you say), or is cut off because the computer went down.

```text
clockwork.job("backup", backup) <every: "day", tries: 4, wait: "1 minute">
```

tries again after 1, 2 and 4 minutes. If the last try fails too:

```text
fn tell_me(failure):
    if failure.in_a_row == 1:
        clockwork.phone("{failure.job} failed: {failure.why}")

clockwork.when_fails(tell_me)
```

`failure.in_a_row == 1` means you hear about a broken job once, not all night. In the job itself, `run.failed_before > 0` tells it that it's working again. If the message can't be sent, that's tried three times, and then shown where the program runs.

`rove run jobs.rv again backup` goes on with the last failed run, once you've fixed the cause.

### Not twice

A job that's tried again starts from its first line. Put what must not happen twice in a step:

```text
fn order(run):
    let receipt = clockwork.step(run, "charge", charge_card)
    clockwork.email("mia@example.com", "Thank you", "Receipt {receipt["id"]}")
```

If the email fails, the next try gets the receipt from the first one, and no card is charged. Steps last for one run and its tries; the next run starts afresh. One gap can't be closed from here: if the power goes in the moment between the card being charged and that being written down, the step is done again. For money, also send the payment service a key that's the same each time.

## 6. Between runs

Each run is a separate program, so a job that hangs or crashes harms no other. It also means a variable changed in one run is back to its start in the next, and that the lines at the top of your program run again for each job: keep them quick. What should last goes here:

```text
fn new_orders(run):
    let last = clockwork.recall(run, "last id", 0)
    ...
    clockwork.remember(run, "last id", newest)
```

## 7. Messages and secrets

Passwords and addresses go in a file called `.env` next to the program. Keep it out of git.

| Function | What `.env` needs |
| --- | --- |
| `clockwork.phone(words)` | `NTFY_TOPIC`: the topic you follow in the free [ntfy](https://ntfy.sh) app. Anyone who knows it can read along, so make it hard to guess |
| `clockwork.slack(words)` | `SLACK_WEBHOOK`: an incoming webhook's address |
| `clockwork.discord(words)` | `DISCORD_WEBHOOK` |
| `clockwork.telegram(words)` | `TELEGRAM_TOKEN` (from @BotFather) and `TELEGRAM_CHAT` |
| `clockwork.email(to, subject, words)` | `EMAIL_SERVER` (like `smtps://smtp.gmail.com:465`), `EMAIL_USER`, `EMAIL_PASSWORD` |
| `clockwork.notify(words)` | nothing: it shows on this computer's screen |

Each stops if the message didn't get through, so the job counts as failed instead of looking fine. `clockwork.secret("NAME")` reads any other secret. What a job prints is kept on disk, readable only by you, so don't print secrets.

## 8. Testing a job

A job is a function, so a test can call it with a practice run. `rove test jobs.rv` doesn't start the jobs.

```text
test "an empty inbox is fine":
    expect invoice(clockwork.practice([])) == nothing
```

## 9. Keeping it going

Build the program, then ask it how to start with the computer:

```console
$ rove build jobs.rv
$ ./jobs service
```

It prints a small file and the commands that switch it on (systemd on Linux, launchd on macOS).

If you already have something that starts programs, like cron, let that run `./jobs once` every few minutes. It runs what is due, waits for it, and ends with exit code 1 if a job failed. It needs the `.clockwork` folder to still be there the next time, because that's where it keeps what is due. Hooks need the program running all the time.

Only one copy runs the jobs at a time. A job that's running when the program is stopped goes on, and the next start picks it up.
