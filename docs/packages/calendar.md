# `calendar`: days and dates

```text
use calendar

let sent = calendar.day(2026, 12, 27)
let due = calendar.plus_days(sent, 30)

print("Pay by {calendar.show(due)}")
print(calendar.between(calendar.today(), due), "days left")
```

A day here is only a day: no clock and no time zone, so "30 days from now" can't slip by one when the clocks change. For moments, with hours and zones, use Rove's own time library.

A day that doesn't exist, like 30 February, stops the program, and calendar.parse gives an err for one that somebody typed.

Works everywhere: in a harbor server, in the browser with page, and in a program on your computer.

## Types

### `calendar.Day`

One day. Make it with calendar.day, which checks that it exists.

```text
year: number
month: number
day: number
```


## Functions

### `calendar.day(year, month, date)`

A day: calendar.day(2026, 12, 27).

### `calendar.today() <zone: text = "local">`

Today, here or in another time zone: calendar.today() <zone: "Asia/Kolkata">. A server is often set to UTC, so give the zone of your customers there.

### `calendar.parse(typed) <order: year_first | day_first | month_first = year_first>`

Read a day written like 2026-12-27, which is what a date box in a web form sends: ok(day) or err(why). For 27/12/2026 say <order: day_first>, and for 12/27/2026 <order: month_first>.

### `calendar.show(d) <style: medium | long | short | iso = medium>`

A day as text. <style: long> is "Sunday 27 December 2026", medium (the default) is "27 December 2026", short is "27 Dec", and iso is "2026-12-27", for files, databases and date boxes.

### `calendar.away(d, from)`

How far a day is from another in words: "today", "tomorrow", "in 5 days", "3 days ago".

### `calendar.weekday(d)`

The name of the weekday: "Sunday".

### `calendar.is_weekend(d, days_off = ["Saturday", "Sunday"])`

Is it a Saturday or a Sunday? For other days off, say which: calendar.is_weekend(d, ["Friday", "Saturday"]).

### `calendar.plus_days(d, days)`

The day this many days later, or earlier for a number below 0.

### `calendar.plus_months(d, months)`

The same date this many months later. A month that's too short gives its last day: a month after 31 January is 28 February.

### `calendar.plus_years(d, years)`

The same date this many years later (29 February gives the 28th).

### `calendar.plus_workdays(d, days, holidays = [])`

The day this many working days later, leaving out Saturdays, Sundays and the holidays you give: calendar.plus_workdays(sent, 5, holidays).

### `calendar.between(a, b)`

How many days from a to b. Below 0 when b is earlier.

### `calendar.years_between(a, b)`

How many whole years from a to b, like an age.

### `calendar.is_before(a, b)`

Is a earlier than b?

### `calendar.is_after(a, b)`

Is a later than b?

### `calendar.is_within(d, first, last)`

Is d one of the days from first to last, both included?

### `calendar.days_from(first, last)`

Every day from first to last, both included.

### `calendar.repeats(d, count) <every: day | week | month | year = week, step: number = 1>`

The first `count` days of something that repeats, starting with d: calendar.repeats(lesson, 10) is every week. A monthly one that starts on the 31st uses the last day of shorter months.

### `calendar.month_weeks(year, month) <starts: monday | sunday | saturday = monday>`

A month as rows of 7 days, for drawing a calendar. The rows are filled up with days of the months next to it; check day.month to grey them.

### `calendar.slots(opens, closes, length, taken = []) <step: number = 0>`

The times you can still book: start times from opening to closing, without the ones that run into something taken. taken is a list of [from, to] pairs, like [["10:00", "11:30"]].

### `calendar.minutes(clock)`

"9:30" as minutes since midnight, 570. The end of the day is "24:00".

### `calendar.clock(total)`

570 as "09:30".

### `calendar.is_leap(year)`

Does the year have a 29 February?

### `calendar.days_in(year, month)`

How many days a month has: calendar.days_in(2028, 2) is 29.


---

*This page is made from the comments in `calendar.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/calendar). Add it with `rove add calendar`. Read the file itself for every detail.*
