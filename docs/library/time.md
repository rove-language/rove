# `time`: clocks and waiting

Times are in seconds, as decimals.

```rove
use time
```

## Contents

### `time.now()`

Seconds since the program started, as a decimal.

### `time.sleep(seconds)`

Wait this many seconds (decimals are fine).

### `time.seconds()`

Seconds since 1 January 1970, the usual clock time.

### `time.date(seconds) <zone: "local">`

A moment as a calendar date and clock time: a dictionary with `year`,
`month`, `day`, `hour`, `minute`, `second`, `weekday`, `month_name`,
`day_of_year`, `zone` and `offset_minutes`. The `zone` setting is
`"local"` (the default), `"UTC"`, or a name from the time zone database,
like `"Asia/Kolkata"`. The `zone` field names the zone by its distance
from UTC, the same everywhere: `"UTC"`, `"UTC+05:30"`, `"UTC-04:00"`.
In a web browser, `"local"` is the visitor's time zone. On a board and on Windows only `"local"` and
`"UTC"` work for now.

## In a web browser

`time.now()`, `time.seconds()` and `time.date` work the same in a page
app (JavaScript or WebAssembly), so an app needs no `js` call to read the
clock. `time.sleep` would freeze the page, so in a browser it stops with a
message (in both kinds of build): wait with `page.after(seconds, then)` or repeat with
`page.every(seconds, then)` from the `page` package instead.

## Example

```rove
use time

let start = time.now()
time.sleep(0.05)
print(time.now() - start >= 0.05, time.seconds() > 1700000000)
```

```output
true true
```
