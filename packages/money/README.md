# money

Exact amounts of money: prices, tax, discounts, invoices and splitting a bill. Nothing is lost to rounding, currencies can't be mixed by accident, and amounts print the way people write them.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add money
```

That puts a copy in `rove_packages/money/`, where you can read it and even change it. Then `use money` in your program.

## Using it

```rove
use money

let price = money.of(499.50, "INR")
let bill = money.times(price, 3)
let due = money.with_tax(bill, 18)

print(money.show(due.net), "+", money.show(due.tax), "GST")
print(money.show(due.total))
print(money.words(due.total))
print(map(money.split(due.total, 4), fn(part) = money.show(part)))
```

```output
₹1,498.50 + ₹269.73 GST
₹1,768.23
one thousand seven hundred sixty-eight rupees and twenty-three paise
["₹442.06", "₹442.06", "₹442.06", "₹442.05"]
```

## What's in it

- Making amounts: `of`, `from_units` (paise or cents, as payment companies send them), `zero`, and `parse` for what somebody typed, which gives `ok(amount)` or `err(why)`.
- Sums: `plus`, `minus`, `total`, `times`, `percent`, `discount`, `exchange`.
- Tax: `with_tax` adds it to a price, `tax_inside` finds it in a price that already has it.
- Sharing: `split` into equal parts and `share` by weight. The parts always add up to exactly the amount.
- Comparing: `compare`, `is_more`, `is_less`, `is_zero`, `is_negative`.
- Showing: `show`, with `<symbol: yes | code | no>` and `<coins: show | hide>`, and `words` for an invoice or a cheque.

Where something has to be rounded, half a coin goes up. Say `<rounding: half_even>`, `up` or `down` to change that for one call.

28 currencies are built in, with lakhs and crores for rupees. `money.add_currency` adds another.

## Examples

- [examples/invoice.rv](examples/invoice.rv): an invoice with a discount, GST and three payments

`rove test money.rv` runs the tests.

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
