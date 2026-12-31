# `mail`: sending email

```text
use mail
use system

let box = mail.server("smtps://smtp.gmail.com:465", "you@gmail.com", system.env("MAIL_PASSWORD"))

var letter = mail.letter("mia@example.com", "Your order", "It's on its way.")
mail.attach(letter, "receipt.pdf")

match mail.send(box, letter):
    ok(_) => print("sent")
    err(why) => print("not sent: {why}")
```

Rove hands the letter to a mail server, and that server delivers it. Any mailbox you have comes with one: look for "SMTP" in its help pages. Many want an "app password", made just for programs, and not your usual one.

ok means that the server took the letter. It can still bounce later, to the address it was sent from.

While you build, use mail.practice(): it keeps the letters and sends nothing, so no customer gets a test.

A program can't send to thousands of people this way. Mail servers have limits, often a few hundred a day, and shut out senders who pass them.

It needs the curl program, which comes with macOS and most Linux systems. It works in programs and servers, not in the browser.

## Types

### `mail.Box`

Where letters go: a mail server or a practice box. Make one with mail.server or mail.practice.

| Field | About |
| --- | --- |
| `address: text` |  |
| `user: text` |  |
| `password: text` |  |
| `from: text` | Who letters are from, like "Mia's Shop <hello@miashop.com>". |
| `practice: any` | Which practice box this is, or nothing for a mail server. |
| `folder: text` | In a practice box: the folder its letters are saved in, or "". |

### `mail.Letter`

An email that hasn't been sent yet. Make one with mail.letter.

```text
to: list
subject: text
words: text
html: text
reply_to: text
copy: list
hidden: list
files: list
```


## Functions

### `mail.server(address, user = "", password = "") <from: text = "">`

A mail server. The address starts with smtps:// (nearly always with :465) or smtp:// (with :587), and a password is only ever sent over a connection nobody else can read. from is who letters are from; leave it out when the user name is the address itself.

### `mail.practice() <from: text = "practice@example.com", folder: text = "">`

A practice box: nothing is sent. mail.sent(box) has the letters, for tests, and with <folder: "outbox"> each is also saved there as a file that mail programs can open.

### `mail.letter(to, subject, words) <html: text = "", reply_to: text = "">`

A letter. `to` is an address, like "mia@example.com" or "Mia <mia@example.com>", or a list of them. `words` is the plain text.

`html` is the same letter as a web page, for mail programs that show those. Put harbor.escape(...) around anything a visitor typed in it. Answers go to `reply_to`.

Everyone in `to` can see each other's address. To write to customers who shouldn't, send each their own letter.

### `mail.attach(letter, path) <name: text = "">`

Put a file in a letter. It arrives with the name it has here, unless you give another. Stops if the file can't be read.

### `mail.attach_text(letter, name, words)`

Put a file in a letter that is only text in your program, like a table as CSV: mail.attach_text(letter, "sales.csv", words).

### `mail.copy_to(letter, address) <seen: yes | no = yes>`

Send a copy to someone else too. Everyone can see that; with <seen: no> nobody can.

### `mail.send(box, letter) <seconds: number = 60>`

Send a letter: ok(nothing) if the mail server took it, or err(why). If the server refuses one of the addresses, nobody gets it.

### `mail.sent(box)`

The letters a practice box has kept, oldest first.

### `mail.is_address(words)`

Could this be an email address? Only a letter that arrives shows that it really is one.


---

*This page is made from the comments in `mail.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/mail). Add it with `rove add mail`. Read the file itself for every detail.*
