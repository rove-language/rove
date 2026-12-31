# `pay`: taking payments

```text
use harbor
use money
use pay
use system

let shop = pay.stripe(system.env("STRIPE_KEY"), system.env("STRIPE_HOOK_SECRET"))

fn buy(request):
    let price = money.of(499, "INR")
    match pay.start(shop, price, "Blue mug", "https://myshop.com/thanks") <reference: "order-7">:
        ok(checkout) => return harbor.redirect(checkout.url)
        err(why) => return harbor.status(502, "The payment didn't start: {why}")

fn paid(payment):
    print("{payment.reference} is paid: {money.show(payment.amount)}")

var app = harbor.app()
harbor.post(app, "/buy", buy)
pay.add_pages(app, shop, paid)
harbor.serve(app)
```

The visitor pays on the company's own page, so card numbers never reach your server. Then the company tells your app, at /pay/hook, and paid is called. Tell the company that address once, on its website: see the README.

Three rules that keep a shop honest, and how this package helps:

```text
- Work the price out on the server. Never take it from a form.
- An order is paid when paid is called, or pay.check says so, not when
  somebody opens your thank-you page. Anyone can open that.
- The same payment can be told twice, so make paid safe to run twice,
  like UPDATE orders SET paid = 1 WHERE id = ? AND paid = 0.
```

pay.practice() is a pretend company for building your app before you have an account. It only works on your own computer.

Talking to the companies goes through the curl program, which comes with macOS, Windows and most Linux systems.

## Types

### `pay.Shop`

Who takes the payments. Make one with pay.stripe, pay.razorpay or pay.practice.

| Field | About |
| --- | --- |
| `company: text` |  |
| `login: text` | What curl sends as name:password. |
| `hook_secret: text` |  |
| `address: text` |  |
| `checkouts: dict = {}` | For practice: the checkouts made so far, by id. |

### `pay.Checkout`

A page where the visitor can pay. Keep the id with the order, for pay.check.

```text
id: text
url: text
```

### `pay.Payment`

A payment, as pay.check and your paid function get it.

| Field | About |
| --- | --- |
| `id: text` | The checkout's id. |
| `status: text` | "paid", "waiting" (nothing yet, or the bank is still working on it), "failed" or "ended" (it ran out of time or was called off). |
| `amount: any` |  |
| `reference: text` | What you gave pay.start. |
| `receipt: text` | The company's name for the money itself, for refunds. "" until paid. |


## Functions

### `pay.practice()`

A pretend company, for trying your app without an account. Its page has a button that says the payment worked and one that says it didn't. It only answers visitors on this computer, so nobody online can use it to get things for free.

### `pay.stripe(key, hook_secret) <address: text = "https://api.stripe.com">`

Stripe. The key starts with sk_test_ or sk_live_ (or rk_), and the hook secret with whsec_.

### `pay.razorpay(key_id, key_secret, hook_secret) <address: text = "https://api.razorpay.com">`

Razorpay. The key id starts with rzp_test_ or rzp_live_. You choose the hook secret yourself when you add the webhook on their website.

### `pay.start(shop, amount, what, back) <reference: text = "", email: text = "", cancelled: text = "">`

Start a payment: ok(checkout) with the address to send the visitor to, or err(why). what is shown to the visitor. back is the full address they return to, whether or not they paid; <cancelled:> is another one for those who changed their mind (Stripe only). <reference:> comes back with the payment, so use it for your order's number.

### `pay.add_pages(app, shop, paid)`

Add /pay/hook to an app, where the company tells about payments, and the practice company's pages. paid is called with each payment that is paid, maybe more than once. If it stops or gives back an err, the company is told to try again later.

### `pay.check(shop, id)`

Ask the company how a payment is going: ok(payment) or err(why). Good for the thank-you page, which the visitor can reach before the company has told your app.

### `pay.refund(shop, payment, amount = nothing)`

Give the money back: all of it, or an amount for a part. ok(id of the refund) or err(why). payment is one from pay.check or your paid function.

### `pay.hear(shop, request)`

Read what the company sent to your app: ok(payment), ok(nothing) for news that isn't about a payment from pay.start, or err(why) if it isn't really from them. add_pages calls this for you.


---

*This page is made from the comments in `pay.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/pay). Add it with `rove add pay`. Read the file itself for every detail.*
