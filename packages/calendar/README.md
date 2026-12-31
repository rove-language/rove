# calendar

Days, weeks and months: due dates, bookings, rotas and ages. "30 days from now" is always right, dates that don't exist are caught, and the free times in a day are one call.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add calendar
```

That puts a copy in `rove_packages/calendar/`, where you can read it and even change it. Then `use calendar` in your program.

## Using it

```rove
use calendar

let sent = calendar.day(2026, 12, 27)
let due = calendar.plus_days(sent, 30)
print(calendar.show(due) <style: long>)
print(calendar.away(due, sent))
print(calendar.slots("09:00", "13:00", 60, [["10:00", "11:00"]]))
```

```output
Tuesday 26 January 2027
in 30 days
["09:00", "11:00", "12:00"]
```

## What's in it

- Making days: `day`, `today` (with `<zone: "Asia/Kolkata">` for a server that is somewhere else), and `parse` for what somebody typed, which gives `ok(day)` or `err(why)`.
- Counting: `plus_days`, `plus_months`, `plus_years`, `plus_workdays`, `between`, `years_between`.
- Comparing: `is_before`, `is_after`, `is_within`, `is_weekend`, `weekday`.
- Lists: `days_from`, `repeats` (every week, month or year) and `month_weeks` for drawing a month.
- Bookings: `slots` gives the start times still free, around what's taken.
- Showing: `show` with `<style: medium | long | short | iso>`, and `away` for "tomorrow" or "in 5 days".

A day here has no clock and no time zone. For moments, use Rove's own `time` library.

## Examples

- [examples/bookings.rv](examples/bookings.rv): a hairdresser's free times, a month drawn as a calendar, and a due date

`rove test calendar.rv` runs the tests.

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
