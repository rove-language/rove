# mail

Send email: plain or styled, with files, from any mailbox that has SMTP.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add mail
```

That puts a copy in `rove_packages/mail/`, where you can read it and even change it. Then `use mail` in your program.

It needs the `curl` program, which comes with macOS and most Linux systems.

## Using it

```rove
use mail

let box = mail.practice()

let letter = mail.letter("Mia <mia@example.com>", "Your order", "It's on its way.")

match mail.send(box, letter):
    ok(_) => print("sent")
    err(why) => print("not sent: {why}")

print(mail.sent(box)[0].subject)
```

```output
sent
Your order
```

A practice box keeps letters and sends nothing, so no customer gets a test while you build. When you're ready, swap it for a real one:

```text
let box = mail.server("smtps://smtp.gmail.com:465", "you@gmail.com", system.env("MAIL_PASSWORD"))
```

Look for "SMTP" in your mailbox's help pages to find its address. Many mailboxes want an "app password", made just for programs. Keep it out of your code: set it where the program runs.

`send` gives `ok` when the mail server took the letter, or `err(why)`, and Rove won't let you forget to look. A letter that was taken can still bounce later.

## What's in it

- `letter(to, subject, words)`, with `<html: ...>` for the same letter as a web page and `<reply_to: ...>`. `to` is an address or a list.
- `attach` puts in a file from the disk, `attach_text` one your program wrote.
- `copy_to` sends a copy to someone else, and `<seen: no>` hides it from the others.
- `server` and `practice`: where letters go. `sent` gives the letters a practice box has kept. `practice` with `<folder: "outbox">` also saves each one as a file that mail programs can open.
- `is_address` checks if something could be an email address.

## What it takes care of

- The password is only sent over a private connection, to a server that proved its name, and never shows in the computer's list of running programs.
- A new line typed into a name, subject or file name can't add headers to the letter.
- If the server refuses one address, nobody gets the letter, so sending it again after a fix sends it once.
- Subjects, names and files can be in any alphabet.

## What it doesn't do

- Read email.
- Send newsletters. Mail servers have limits, often a few hundred letters a day.
- Keep your letters out of spam folders. That depends on the address you send from: your mail provider's help pages say how to set up SPF and DKIM.

It has been tested with a mail server program on the same computer, with and without encryption, and not yet with Gmail or another company's servers.

## Examples

- [examples/invoice.rv](examples/invoice.rv): a styled invoice with a CSV file
- [examples/forgot.rv](examples/forgot.rv): "Forgot your password?" for a website, with [login](https://github.com/rove-language/rove/tree/main/packages/login)

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
