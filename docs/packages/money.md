# `money`: exact amounts of money

```text
use money

let price = money.of(499.50, "INR")
let bill = money.times(price, 3)
let due = money.with_tax(bill, 18)

print("{money.show(due.net)} + {money.show(due.tax)} tax")
print("Total: {money.show(due.total)}")
```

Decimals are the wrong tool for money: 0.1 + 0.2 is a tiny bit more than 0.3, and after a few thousand sales the till is out. Here an amount is a whole number of the currency's smallest coin (paise, cents, pence), so adding never loses anything, and wherever something has to be rounded the function says so.

Every amount knows its currency. Adding rupees to dollars stops the program instead of giving a number that means nothing.

Works everywhere: in a harbor server, in the browser with page, and in a program on your computer.

## Types

### `money.Money`

An amount of money: how many of the smallest coin, and the currency's three letters. Make one with money.of, not by hand.

```text
units: number
currency: text
```

### `money.Taxed`

What money.with_tax and money.tax_inside give back.

```text
net: Money
tax: Money
total: Money
```


## Functions

### `money.of(amount, currency) <rounding: none | half_up | half_even | up | down = none>`

An amount: money.of(499.50, "INR"). More decimals than the currency has stops the program, unless you say how to round them.

### `money.from_units(units, currency)`

An amount from its smallest coins, the way payment companies send it: money.from_units(49950, "INR") is ₹499.50.

### `money.zero(currency)`

No money, in this currency. A place to start adding from.

### `money.parse(typed, currency)`

Read an amount somebody typed: ok(amount) or err(why). It takes "1,234.50", "₹1,234.50", "INR 1234.5" and "-20". A comma that could be meant as a decimal point, like "12,50", is an err, not a guess.

### `money.show(amount) <symbol: yes | code | no = yes, coins: show | hide = show>`

An amount as people write it: ₹1,23,456.50, $1,234.50 or ¥500. <symbol: code> writes INR 1,23,456.50, and <symbol: no> only the number. <coins: hide> leaves out .00, but never other coins.

### `money.words(amount)`

An amount in words, for the line at the bottom of an invoice or a cheque: "one lakh twenty-three thousand rupees and fifty paise".

### `money.plus(a, b)`

a + b.

### `money.minus(a, b)`

a - b.

### `money.times(amount, by) <rounding: half_up | half_even | up | down = half_up>`

An amount times a number: 3 of something, or 1.5 hours of work.

### `money.total(amounts, currency)`

Everything in a list added up. The currency is for when it's empty.

### `money.percent(amount, rate) <rounding: half_up | half_even | up | down = half_up>`

A percentage of an amount: money.percent(price, 12.5).

### `money.discount(amount, rate) <rounding: half_up | half_even | up | down = half_up>`

The amount with a percentage taken off: money.discount(price, 10).

### `money.with_tax(net, rate) <rounding: half_up | half_even | up | down = half_up>`

Add tax to a price without it. Gives a record with net, tax and total.

### `money.tax_inside(whole, rate) <rounding: half_up | half_even | up | down = half_up>`

Find the tax in a price that already has it (an MRP, or a UK shelf price). net and tax always add up to the total.

### `money.split(amount, parts)`

Split an amount into equal parts that add up to exactly the amount. Coins that don't divide go to the first parts: ₹100 in 3 is 33.34, 33.33 and 33.33.

### `money.share(amount, weights)`

Share an amount out by weight: money.share(profit, [50, 30, 20]). The shares always add up to exactly the amount.

### `money.exchange(amount, to, rate) <rounding: half_up | half_even | up | down = half_up>`

The amount in another currency, at a rate: how many of the new one you get for 1 of the old. money.exchange(price, "USD", 0.0117).

### `money.compare(a, b)`

-1 when a is less than b, 0 when they're the same, 1 when it's more.

### `money.is_more(a, b)`

Is a more than b?

### `money.is_less(a, b)`

Is a less than b?

### `money.is_zero(amount)`

Is it nothing at all?

### `money.is_negative(amount)`

Is it below zero, like a refund?

### `money.add_currency(code, symbol, name, coin) <decimals: number = 2, groups: thousand | lakh = thousand>`

Add a currency this package doesn't have, or change one: money.add_currency("THB", "฿", "baht", "satang").


---

*This page is made from the comments in `money.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/money). Add it with `rove add money`. Read the file itself for every detail.*
