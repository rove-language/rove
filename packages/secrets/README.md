# secrets

Keep passwords safely, and prove that a message is real. Nothing to install.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add secrets
```

That puts a copy in `rove_packages/secrets/`, where you can read it and even change it. Then `use secrets` in your program.

## Using it

```rove
use secrets

let saved = secrets.hash_password("correct horse")
print(secrets.check_password("correct horse", saved))
print(secrets.check_password("wrong horse", saved))

let signature = secrets.sign("total=500", "a key only you know")
print(secrets.is_signed("total=500", signature, "a key only you know"))
print(secrets.is_signed("total=900", signature, "a key only you know"))
```

```output
true
false
true
false
```

## What's in it

- Passwords: `hash_password` and `check_password`, with scrypt and settings from the [OWASP list](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html) (32 MB of memory, 3 rounds). A check takes a fraction of a second on purpose.
- Tokens: `token` gives a random text nobody can guess, and `fingerprint` (SHA-256) is what to save of it.
- Signatures: `sign` and `is_signed` (HMAC with SHA-256), the way many companies sign what they send your server.
- `same` compares two secrets without giving anything away by its timing.

The sums are in [secrets.h](secrets.h), in plain C. `rove test secrets.rv` checks them against the answers published in FIPS 180-4, RFC 4231 and RFC 7914. Nobody outside the project has reviewed the code yet.

It is for programs and servers, not for the browser.

For sign-up and sign-in pages, use the [login](https://github.com/rove-language/rove/tree/main/packages/login) package.

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
