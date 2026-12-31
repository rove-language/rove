# login

Accounts for a harbor app: sign up, sign in, sign out, roles, and pages only the right people can open.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add login
```

That puts a copy in `rove_packages/login/`, where you can read it and even change it. Then `use login` in your program. It needs the harbor, cellar and secrets packages, which `rove add` brings along, and SQLite (see [cellar](https://github.com/rove-language/rove/tree/main/packages/cellar)).

## Using it

```text
use harbor
use cellar
use login

let accounts = login.open(cellar.open("shop.db"))

fn orders(request, person) = "Your orders, {person["email"]}"
fn reports(request, person) = "This month's sales"

var app = harbor.app()
login.add_pages(app, accounts)
harbor.get(app, "/orders", login.only(accounts, orders))
harbor.get(app, "/reports", login.only(accounts, reports) <role: "admin">)
harbor.serve(app)
```

`add_pages` makes `/signup`, `/login` and `/logout`. A visitor who opens `/orders` without being signed in goes to `/login`, and back to `/orders` after.

## What it takes care of

- Passwords are never saved, only a slow scrypt hash of each.
- Staying signed in uses a long random cookie that scripts can't read. The database only has its fingerprint, so a stolen copy of the database signs nobody in.
- After 10 wrong passwords in 15 minutes, a visitor has to wait. So does one who makes 50 accounts.
- A wrong email and a wrong password give the same answer. (The sign-up page does say when an email already has an account.)
- Forms on other websites can't sign a visitor in or out, or reach a page behind `login.only`.
- Changing or resetting a password signs out every other device.

## What is left to you

- Serve the app over HTTPS: harbor's [guide](https://github.com/rove-language/rove/tree/main/packages/harbor/blob/main/GUIDE.md) shows how, with `<proxy: https>`.
- Send the email for a forgotten password. `login.start_reset(accounts, email, request)` gives a code for the link, or nothing if there is no such account or too many were asked for, and `login.finish_reset(accounts, code, new_password)` uses it. The [mail](https://github.com/rove-language/rove/tree/main/packages/mail) package sends it, and has [an example](https://github.com/rove-language/rove/tree/main/packages/mail/blob/main/examples/forgot.rv).

## The rest of it

- Settings for `login.open`: `<days: 30>` to stay signed in, `<joining: closed>` when only you add people, `<shortest: 8>` for passwords, `<forgot: "/forgot">` to link to your page for a forgotten password.
- People: `add_person`, `find`, `everyone`, `set_role`, `remove`.
- Signing in from your own pages: `sign_in`, `sign_up`, `sign_out`, `sign_out_everywhere`, `who`, `change_password`.

## Examples

- [examples/members.rv](examples/members.rv): a club's notice board, with members and an admin

`rove test login.rv` runs the tests.

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
