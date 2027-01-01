# `secrets`: passwords and signatures

```text
use secrets

let saved = secrets.hash_password("correct horse")
print(secrets.check_password("correct horse", saved))   # true
print(secrets.check_password("wrong horse", saved))     # false
```

Never save a password itself. Save what hash_password gives: it can check a password, but nobody can turn it back into one, not even with a copy of your whole database. Each guess is made slow and hungry for memory on purpose, so trying millions of them costs too much. Inside a `test` block the hash is a light one, so tests that sign people in stay quick.

For a whole sign-up and sign-in system, see the login package, which uses this one.

Passwords are hashed with scrypt, with the settings OWASP recommends (32 MB of memory, 3 rounds). The sums are in secrets.h, in plain C, so there is nothing to install. It works in programs and servers, not in the browser, where a secret would not stay one.

## Functions

### `secrets.hash_password(password)`

What to save instead of a password. Each call gives a different text, even for the same password, so two people with one password don't show.

### `secrets.check_password(password, saved)`

Is this the password that was saved? A password with a \u{0} in it is never right.

### `secrets.token()`

A random text nobody can guess, for links and keys, 64 characters long.

### `secrets.sign(words, key)`

A signature only someone with the key can make (HMAC with SHA-256, as hex), the way payment companies sign what they send.

### `secrets.is_signed(words, signature, key)`

Was this signature made with this key, for exactly this text?

### `secrets.same(a, b)`

Are two secret texts the same? Unlike ==, it takes as long when they differ at the start as at the end, so timing it tells nothing.

### `secrets.fingerprint(words)`

The SHA-256 of a text, as hex: a fingerprint. Use it for tokens and files, never for passwords, because it is far too quick to guess with.


---

*This page is made from the comments in `secrets.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/secrets). Add it with `rove add secrets`. Read the file itself for every detail.*
