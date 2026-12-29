# Rove in your code editor

`rove lsp` gives code editors the same help `rove check` gives in the
terminal, while you type. Editors start it themselves: you don't run it.

## VS Code

Install the Rove extension (`rove-vscode`), and make sure `rove` is on
your PATH, or set **Rove: Path** in the settings to where it is. Open any
`.rv` or `.rove` file and you get:

- **colours** for keywords, text and its `{slots}`, settings tags and
  sections
- **mistakes underlined** as you type, with the same message and fix as
  `rove check`. A mistake inside a library is shown on its `use` line.
- **warnings** for what `rove check` notes: a line that's sure to stop the
  program, a value that may be nothing, a promise that isn't kept and the
  numbers that break it
- **hover**: what a built-in does and its settings with their defaults,
  your own functions with the comment above them, what they need and
  promise, and whether that promise is certain, what a setting in a tag
  means, and what each keyword is for
- **completion**: names in reach, built-ins, `math.` and any library's
  functions, the libraries after `use`, a type's fields, and inside a tag
  like `sort(x) <` each setting, then its choices after `order:`
- **go to definition**, also into libraries and the standard library
- **the outline** of a file (functions, types, tests and sections)
- **help with a call's values** as you type them

## Other editors

Any editor that speaks the Language Server Protocol can use `rove lsp`:
tell it to start the command `rove lsp` for files ending in `.rv` and
`.rove`. It talks over standard input and output.

For Neovim:

```lua
vim.filetype.add({ extension = { rv = "rove", rove = "rove" } })
vim.api.nvim_create_autocmd("FileType", {
  pattern = "rove",
  callback = function()
    vim.lsp.start({ name = "rove", cmd = { "rove", "lsp" } })
  end,
})
```

For Helix, in `languages.toml`:

```toml
[language-server.rove]
command = "rove"
args = ["lsp"]

[[language]]
name = "rove"
scope = "source.rove"
file-types = ["rv", "rove"]
comment-token = "#"
indent = { tab-width = 4, unit = "    " }
language-servers = ["rove"]
```

## How it works

The code is in `tools/src/lsp/`. Each time the text changes, the server
checks the file exactly as `rove check` does and sends back its mistakes, or its notes when it has none.
Separately, it reads the file into a tree and works out what every name
refers to (`index.rs`), which only needs the file to read without
mistakes, so hover and go-to-definition keep working while the program
still has a type mistake in it.
