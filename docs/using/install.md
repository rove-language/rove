# Installing Rove

Rove runs on **Linux** and **macOS**. (Windows support is planned; until
then, use WSL.)

```console
$ curl -fsSL https://raw.githubusercontent.com/rove-language/rove/main/install.sh | sh
```

This puts `rove` in `~/.rove/bin` and on your `PATH`, and Rove's packages in
`~/.rove/packages`, without `sudo`. Run
it again to update. When there's no ready-made Rove for your computer, it
builds one, which needs `git` and Rust's `cargo`. To remove Rove, delete
`~/.rove`.

Then start a project:

```console
$ rove new my_app
```

## What you need

- **Rust's `cargo`**, only to build the `rove` tool yourself: get it from
  [rustup.rs](https://rustup.rs).
- **A C compiler**, `cc`, `gcc` or `clang`, which `rove` uses to compile
  your programs. On Debian or Ubuntu: `sudo apt install build-essential`.
  On macOS: `xcode-select --install`.
- Optional: SQLite's library for the `cellar` package
  (`sudo apt install libsqlite3-dev`; macOS has it), `curl` for `https://`
  in the `http` library, and `zig` for building for other computers.

## Building `rove` yourself

In a copy of the Rove source code ([github.com/rove-language/rove](https://github.com/rove-language/rove)):

```console
$ cargo build --release
$ ./target/release/rove run examples/hello.rv
Hello, Rove!
```

Then put `target/release` on your `PATH`, for example in `~/.bashrc` or
`~/.zshrc`:

```console
$ export PATH="$HOME/rove/target/release:$PATH"
```

## Checking it works

```console
$ rove test examples
```

runs the example programs that come with Rove and checks their output.

## Your first program

```rove
print("Hello, Rove!")
```

```output
Hello, Rove!
```

Save it as `hello.rv` and run `rove run hello.rv`.
