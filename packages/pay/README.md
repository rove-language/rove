# pay

Take payments in a harbor app, with Stripe or Razorpay, or with a practice company until you have an account.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add pay
```

That puts a copy in `rove_packages/pay/`, where you can read it and even change it. Then `use pay` in your program. It needs the harbor, money and secrets packages, which `rove add` brings along, and the curl program, which most systems have.

## Using it

```text
use harbor
use money
use pay

let shop = pay.practice()

fn buy(request):
    match pay.start(shop, money.of(499, "INR"), "Blue mug", "http://localhost:8000/thanks") <reference: "order-7">:
        ok(checkout) => return harbor.redirect(checkout.url)
        err(why) => return harbor.status(502, "The payment didn't start: {why}")

fn paid(payment):
    print("{payment.reference} is paid: {money.show(payment.amount)}")

var app = harbor.app()
harbor.post(app, "/buy", buy)
pay.add_pages(app, shop, paid)
harbor.serve(app)
```

The visitor pays on the company's own page, so card numbers never reach your server. Then the company tells your app, and `paid` is called.

`pay.practice()` shows a page with a Pay button, and no money moves. It only answers on the computer the app runs on, so it can't be used online.

## Three rules for an honest shop

- Work the price out on the server. Never take it from a form.
- An order is paid when `paid` is called or `pay.check(shop, checkout.id)` says so, not when somebody opens your thank-you page.
- `paid` can be called twice for one payment, so make it safe to run twice. [examples/shop.rv](examples/shop.rv) shows how.

## Real payments

Your app has to be online, over HTTPS, for the company to reach it. Keep keys in environment variables, and use the test keys first.

**Stripe:** `pay.stripe(system.env("STRIPE_KEY"), system.env("STRIPE_HOOK_SECRET"))`

1. Copy the secret key (`sk_test_...`) from the dashboard.
2. Under Webhooks, add a destination for `https://yoursite.com/pay/hook` with the **Snapshot** payload and these events: `checkout.session.completed`, `checkout.session.async_payment_succeeded`, `checkout.session.async_payment_failed`.
3. Copy its signing secret (`whsec_...`).

**Razorpay:** `pay.razorpay(system.env("RAZORPAY_ID"), system.env("RAZORPAY_SECRET"), system.env("RAZORPAY_HOOK_SECRET"))`

1. Make an API key: it has an id (`rzp_test_...`) and a secret.
2. Add a webhook for `https://yoursite.com/pay/hook` with the event `payment_link.paid`, and a secret you make up.

## Refunds

`pay.refund(shop, payment)` gives all of it back, and `pay.refund(shop, payment, money.of(100, "INR"))` a part.

## How far it has been tested

The tests cover signatures, prices, refunds and the practice company, and the requests were checked against a stand-in server written from the companies' documentation. It has not been run with a real Stripe or Razorpay account yet. Make a payment and a refund with test keys before you use it for real money.

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
