# Project: A Command-Line Expense Tracker

Time to put the pieces together. In this chapter we'll build a complete,
useful program: an expense tracker you run from the terminal. It remembers
your expenses in a file, lists them in a neat table, and reports where your
money went.

```console
$ rove run tracker.rv add 4.50 food lunch with Mia
✓ Added 4.50 for food.
$ rove run tracker.rv report
┌──────────┬───────┬───────┐
│ Category │ Total │ Share │
...
```

Along the way you'll use types, dictionaries, `match` on lists, results and
`?`, settings tags, three standard libraries, and tests.

## The plan

The tracker understands three commands, typed after the program's name:

- `add AMOUNT CATEGORY NOTE...` records an expense, like
  `add 4.50 food lunch with Mia`.
- `list` shows every expense.
- `report` shows the total for each category, biggest first.

Expenses are kept in a file called `expenses.json`, so they're still there
the next time you run it. JSON is a good choice: it's readable, and the
`json` library does the work.

We'll build it in pieces, testing each one, and then put it all together.

## The shape of an expense

Each expense has an amount, a category and an optional note. That's a
type:

```rove
type Expense:
    amount: number
    category: text
    note: text = ""

print(Expense(4.5, "food", "lunch"))
print(Expense(32, "travel"))
```

```output
Expense(amount: 4.5, category: "food", note: "lunch")
Expense(amount: 32, category: "travel", note: "")
```

## Reading an amount

What the user types arrives as text, and people make typos. Turning `"4.50"`
into a number is a job that can fail, so it gives back a result. Let's
write it, and its tests, first:

```rove test
fn parse_amount(t):
    if not t.matches("[0-9]+(\\.[0-9][0-9]?)?"):
        return err("\"{t}\" isn't an amount, like 12 or 4.50")
    let amount = number(t)
    if amount == 0:
        return err("an expense can't be zero")
    return ok(amount)

test "amounts":
    expect parse_amount("12") == ok(12)
    expect parse_amount("4.50") == ok(4.5)
    expect parse_amount("4.505") == err("\"4.505\" isn't an amount, like 12 or 4.50")
    expect parse_amount("0") == err("an expense can't be zero")
```

```output
main.rv
  ok      amounts

1 passed, 0 failed
```

The pattern `[0-9]+(\.[0-9][0-9]?)?` means "some digits, then optionally a
dot and one or two more digits". Checking with a pattern first means
`number` is only called on text we know it can read, so it can never stop
the program.

## Reading a whole expense

The words after `add` arrive as a list, like `["4.50", "food", "lunch",
"with", "Mia"]`. A list pattern takes them apart neatly: the first word is
the amount, the second is the category, and `...note` collects everything
else. `?` passes a bad amount straight back to the caller:

```rove test
type Expense:
    amount: number
    category: text
    note: text = ""

fn parse_amount(t):
    if not t.matches("[0-9]+(\\.[0-9][0-9]?)?"):
        return err("\"{t}\" isn't an amount, like 12 or 4.50")
    return ok(number(t))

fn parse_expense(words):
    match words:
        [amount, category, ...note] =>
            let n = parse_amount(amount)?
            return ok(Expense(n, category.lower(), join(note) <with: " ">))
        _ => return err("add needs an amount and a category, like: add 4.50 food lunch")

test "reading an expense":
    expect parse_expense(["3", "Food", "hot", "tea"]) == ok(Expense(3, "food", "hot tea"))
    expect parse_expense(["3", "food"]) == ok(Expense(3, "food", ""))
    expect parse_expense(["x", "food"]) == err("\"x\" isn't an amount, like 12 or 4.50")
    match parse_expense(["3"]):
        ok(_) => expect false
        err(why) => expect why.contains("needs an amount")
```

```output
main.rv
  ok      reading an expense

1 passed, 0 failed
```

Notice `join(note) <with: " ">`: `join` puts `", "` between items by
default, and a settings tag changes that for this one call. And
`category.lower()` means "Food" and "food" end up in the same category.

## Adding up by category

The report needs a total for each category. That's the counting pattern
from Chapter 6, adding amounts instead of ones:

```rove
type Expense:
    amount: number
    category: text
    note: text = ""

fn totals_by_category(expenses):
    var totals = {}
    for e in expenses:
        totals[e.category] = totals.get(e.category, 0) + e.amount
    return totals

let es = [Expense(2, "food"), Expense(5, "travel"), Expense(3.5, "food")]
let totals = totals_by_category(es)
print(totals)
print(sort(totals.items()) <by: fn(pair) = pair[1], order: high_first>)
```

```output
{"food": 5.5, "travel": 5}
[["food", 5.5], ["travel", 5]]
```

## Saving and loading

`json.pretty` turns the list of expenses (records and all) into JSON text,
and `files.write` saves it. Loading goes the other way: if the file
doesn't exist yet, there are no expenses; otherwise `json.parse` gives
back a list of dictionaries, which we turn back into `Expense` records:

```rove
use files
use json

type Expense:
    amount: number
    category: text
    note: text = ""

fn load(path):
    if not files.exists(path):
        return []
    var expenses = []
    for item in json.parse(files.read(path)):
        expenses.add(Expense(item["amount"], item["category"], item["note"]))
    return expenses

fn save(path, expenses):
    files.write(path, json.pretty(expenses) + "\n")

save("try.json", [Expense(4.5, "food", "lunch")])
print(files.read("try.json"))
print(load("try.json"))
print(load("not-there.json"))
files.delete("try.json")
```

```output
[
  {
    "amount": 4.5,
    "category": "food",
    "note": "lunch"
  }
]

[Expense(amount: 4.5, category: "food", note: "lunch")]
[]
```

## Choosing the command

The words typed after the program's name come from `system.args()`, as a
list. Once again, `match` on a list is the perfect tool: each command is a
list pattern, and `_` catches anything else and shows how to use the
program.

```rove args="add 4.50 food lunch"
use system

match system.args():
    ["add", ...rest] => print("adding {rest}")
    ["list"] => print("listing")
    ["report"] => print("reporting")
    _ => print("usage: add | list | report")
```

```output
adding ["4.50", "food", "lunch"]
```

## The whole program

Here is everything together, in one file called `tracker.rv`. The new
parts are the `show_list` and `show_report` functions, which build rows
for `cli.table`, and the error handling for `add`: a bad amount prints a
`✗` line and ends with exit code 1, so scripts can tell it failed.

```rove file=tracker.rv
# tracker.rv: a small expense tracker that remembers.
use cli
use files
use json
use system

let data_file = "expenses.json"

type Expense:
    amount: number
    category: text
    note: text = ""

# ---- Storage ----

fn load(path):
    if not files.exists(path):
        return []
    var expenses = []
    for item in json.parse(files.read(path)):
        expenses.add(Expense(item["amount"], item["category"], item["note"]))
    return expenses

fn save(path, expenses):
    files.write(path, json.pretty(expenses) + "\n")

# ---- Reading what the user typed ----

fn parse_amount(t):
    if not t.matches("[0-9]+(\\.[0-9][0-9]?)?"):
        return err("\"{t}\" isn't an amount, like 12 or 4.50")
    let amount = number(t)
    if amount == 0:
        return err("an expense can't be zero")
    return ok(amount)

fn parse_expense(words):
    match words:
        [amount, category, ...note] =>
            let n = parse_amount(amount)?
            return ok(Expense(n, category.lower(), join(note) <with: " ">))
        _ => return err("add needs an amount and a category, like: add 4.50 food lunch")

# ---- Working with the data ----

fn totals_by_category(expenses):
    var totals = {}
    for e in expenses:
        totals[e.category] = totals.get(e.category, 0) + e.amount
    return totals

fn money(n) = "{n <digits: 2>}"

# ---- Commands ----

fn show_list(expenses):
    if expenses.length == 0:
        print("No expenses yet. Add one with: add 4.50 food lunch")
        return
    var rows = [["#", "Amount", "Category", "Note"]]
    var i = 1
    for e in expenses:
        rows.add([i, money(e.amount), e.category, e.note])
        i += 1
    cli.table(rows)

fn show_report(expenses):
    let totals = totals_by_category(expenses)
    let ranked = sort(totals.items()) <by: fn(pair) = pair[1], order: high_first>
    let grand = sum(totals.values())
    var rows = [["Category", "Total", "Share"]]
    for pair in ranked:
        rows.add([pair[0], money(pair[1]), "{pair[1] / grand * 100 <digits: 0>}%"])
    rows.add(["all", money(grand), "100%"])
    cli.table(rows)

fn usage():
    print("Usage:")
    print("  add AMOUNT CATEGORY [NOTE...]   record an expense")
    print("  list                            show every expense")
    print("  report                          totals by category")

# ---- The program ----

var expenses = load(data_file)

match system.args():
    ["add", ...rest] =>
        match parse_expense(rest):
            ok(e) =>
                expenses.add(e)
                save(data_file, expenses)
                cli.success("Added {money(e.amount)} for {e.category}.")
            err(why) =>
                cli.failure(why)
                system.exit(1)
    ["list"] => show_list(expenses)
    ["report"] => show_report(expenses)
    _ => usage()

# ---- Tests ----

test "amounts":
    expect parse_amount("12") == ok(12)
    expect parse_amount("4.50") == ok(4.5)
    expect parse_amount("4.505") == err("\"4.505\" isn't an amount, like 12 or 4.50")
    expect parse_amount("0") == err("an expense can't be zero")

test "reading an expense":
    expect parse_expense(["3", "Food", "hot", "tea"]) == ok(Expense(3, "food", "hot tea"))
    expect parse_expense(["3", "food"]) == ok(Expense(3, "food", ""))
    match parse_expense(["3"]):
        ok(_) => expect false
        err(why) => expect why.contains("needs an amount")

test "totals":
    let es = [Expense(2, "food"), Expense(5, "travel"), Expense(3, "food")]
    expect totals_by_category(es) == {"food": 5, "travel": 5}
```

## Trying it out

```console tested
$ rove test tracker.rv
tracker.rv
  ok      amounts
  ok      reading an expense
  ok      totals

3 passed, 0 failed
$ rove run tracker.rv
Usage:
  add AMOUNT CATEGORY [NOTE...]   record an expense
  list                            show every expense
  report                          totals by category
$ rove run tracker.rv list
No expenses yet. Add one with: add 4.50 food lunch
$ rove run tracker.rv add 4.50 Food lunch with Mia
✓ Added 4.50 for food.
$ rove run tracker.rv add 32 travel train
✓ Added 32.00 for travel.
$ rove run tracker.rv add 12.25 food groceries
✓ Added 12.25 for food.
$ rove run tracker.rv add lots food
✗ "lots" isn't an amount, like 12 or 4.50
$ rove run tracker.rv list
┌───┬────────┬──────────┬────────────────┐
│ # │ Amount │ Category │ Note           │
├───┼────────┼──────────┼────────────────┤
│ 1 │ 4.50   │ food     │ lunch with Mia │
│ 2 │ 32.00  │ travel   │ train          │
│ 3 │ 12.25  │ food     │ groceries      │
└───┴────────┴──────────┴────────────────┘
$ rove run tracker.rv report
┌──────────┬───────┬───────┐
│ Category │ Total │ Share │
├──────────┼───────┼───────┤
│ travel   │ 32.00 │ 66%   │
│ food     │ 16.75 │ 34%   │
│ all      │ 48.75 │ 100%  │
└──────────┴───────┴───────┘
```

In a real terminal, the `✓` and `✗` lines are green and red, and the table
borders are dimmed.

When you're happy with it, build it into a program of its own and put it
somewhere on your `PATH`:

```console
$ rove build tracker.rv
Built tracker
$ ./tracker report
```

## Ideas for improving it

Here are some things to try on your own. Each one uses something from an
earlier chapter:

- Add a `remove N` command that deletes expense number N. (Lists have
  `.pop()` and `.slice()`; a pattern like `["remove", n]` matches it.)
- Add a date to each expense, using `time.seconds()`, and a
  `report <month>` command.
- Give `report` a setting: `fn show_report(expenses) <sort: total | name =
  total>`, chosen with a `--by-name` word on the command line.
- Use `attempt` around `json.parse` in `load`, so a damaged
  `expenses.json` gives a friendly message instead of stopping.
- Move storage into its own file, `storage.rv`, and `use storage`.
- Wrap the three commands in named sections and run `rove time` on a file
  with ten thousand expenses to see where the time goes.

## Summary

You've built a real tool from small, tested pieces: a type for the data,
functions that return results for anything that can fail, `match` on
lists for commands and arguments, a dictionary for totals, `json` and
`files` for storage, `cli` for good-looking output, and tests next to the
code. That's the shape of most Rove programs, big or small.
