# `login`: accounts for web apps

```text
use harbor
use cellar
use login

let accounts = login.open(cellar.open("shop.db"))

fn orders(request, person) = "Your orders, {person["email"]}"

var app = harbor.app()
login.add_pages(app, accounts)
harbor.get(app, "/orders", login.only(accounts, orders))
harbor.serve(app)
```

add_pages makes /signup, /login and /logout. A visitor who isn't signed in and opens /orders is sent to /login, and back to /orders after.

What it takes care of:

```text
- Passwords are never saved, only a slow scrypt hash of each one (see
  the secrets package).
- Staying signed in uses a long random cookie that scripts can't read,
  and the database only has its fingerprint, so a stolen copy of the
  database signs nobody in.
- After 10 wrong passwords in 15 minutes, that visitor has to wait,
  and so does one who makes 50 accounts.
- A wrong email and a wrong password give the same answer, after the
  same time.
- Forms on other websites can't sign a visitor in or out.
```

What is left to you: serve the app over HTTPS (harbor's guide shows how, with <proxy: https>), and send the emails for a forgotten password. The mail package can, and its examples/forgot.rv shows how.

## Types

### `login.Accounts`

The accounts in one database.

| Field | About |
| --- | --- |
| `db: any` |  |
| `days: number` | How many days somebody stays signed in. |
| `joining: text` | "open" lets anyone sign up; "closed" leaves it to login.add_person. |
| `shortest: number` | The fewest characters a password may have. |
| `decoy: text` | A hash to check when the email is unknown, so that takes as long. |
| `forgot: text = ""` | Your page for a forgotten password, if there is one: see open. |


## Functions

### `login.open(db) <days: number = 30, joining: open | closed = open, shortest: number = 8, forgot: text = "">`

Keep accounts in a cellar database. It makes the tables it needs, whose names all start with login_, and leaves your own tables alone.

If you have a page for people who forgot their password (see start_reset), <forgot: "/forgot"> puts a link to it on the sign-in page.

### `login.add_pages(app, accounts) <home: text = "/">`

Add /login, /signup and /logout to an app. home is where people go after, unless they came from a page that asked them to sign in.

To sign out, a page posts to /logout:

```text
<form method="post" action="/logout"><button>Sign out</button></form>
```

### `login.who(accounts, request)`

Who is asking: {"id": 1, "email": "mia@x.com", "role": "member"}, or nothing for a visitor who isn't signed in.

### `login.only(accounts, handler) <role: text = "">`

A route for people who are signed in. The function gets the request and the person: harbor.get(app, "/orders", login.only(accounts, orders)). For one role: login.only(accounts, reports) <role: "admin">.

### `login.sign_up(accounts, request, email, password)`

Make an account and sign this visitor in: ok(person) or err(why).

### `login.sign_in(accounts, request, email, password)`

Check an email and password, and sign this visitor in: ok(person), or err(why) with a reason to show them.

### `login.sign_out(accounts, request)`

Sign this visitor out.

### `login.sign_out_everywhere(accounts, person)`

Sign a person out on every device.

### `login.change_password(accounts, request, person, old, new)`

Change a password, given the old one: ok(person) or err(why). Every other device is signed out.

### `login.start_reset(accounts, email, request = nothing)`

For someone who forgot their password: a code that works once, for an hour, or nothing if there's no such account. Email them a link with it, like https://yourshop.com/reset?code=..., and tell the visitor the same thing either way ("if there's an account, we sent an email").

On a page that anybody can open, give the visitor's request too. After 5 codes for one email in 15 minutes, or 50 from one place, it then gives nothing, so nobody can fill somebody's mailbox. The last 5 codes work side by side, and using one ends them all.

### `login.finish_reset(accounts, code, new)`

Set a new password with a code from start_reset: ok(person) or err(why). Signs them out everywhere, so whoever knew the old one is out too.

### `login.find(accounts, email)`

The person with this email, as {"id": 1, "email": "mia@x.com", "role": "member"}, or nothing.

### `login.everyone(accounts)`

Everyone with an account, oldest first.

### `login.add_person(accounts, email, password, role = "member")`

Add someone: ok(person), or err(why) with a reason to show them.

### `login.set_role(accounts, email, role)`

Give someone another role, like "admin". The names are up to you. false if nobody has that email.

### `login.remove(accounts, email)`

Delete an account and sign it out everywhere. Your own tables keep what they have about that person. false if nobody has that email.


---

*This page is made from the comments in `login.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/login). Add it with `rove add login`. Read the file itself for every detail.*
