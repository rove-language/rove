-- Driven by tests/editor/run.sh: a real editor (Neovim) talks to
-- `rove lsp`, and this writes what came back, one line each.
local out = {}
local function say(s) table.insert(out, s) end
vim.cmd("edit " .. rove_file)
local buf = vim.api.nvim_get_current_buf()
local client_id = vim.lsp.start({ name = "rove", cmd = { rove_path, "lsp" }, root_dir = vim.fn.getcwd() })
local ok = vim.wait(10000, function() return #vim.diagnostic.get(buf) > 0 end, 100)
for _, d in ipairs(vim.diagnostic.get(buf)) do
  say(string.format("mistake on line %d, column %d: %s", d.lnum + 1, d.col + 1, (d.message:gsub("\n.*", ""))))
end
if not ok then say("no mistakes arrived") end
local client = vim.lsp.get_client_by_id(client_id)
local function ask(method, line, col)
  local params = { textDocument = { uri = vim.uri_from_bufnr(buf) }, position = { line = line, character = col } }
  local r = client.request_sync(method, params, 5000, buf)
  return r and r.result
end
local h = ask("textDocument/hover", 2, 1)
local shown = h and h.contents and (h.contents.value or "") or ""
say("hover on sort: " .. ((shown:match("sort%(list%)[^\n]*")) or "nothing"))
local c = ask("textDocument/completion", 2, 15)
local labels = {}
for _, it in ipairs(c and (c.items or c) or {}) do table.insert(labels, it.label) end
table.sort(labels)
say("completion inside < >: " .. table.concat(labels, ", "))
local def = ask("textDocument/definition", 3, 7)
local d = def and (def[1] or def)
say("go to definition of double: " .. (d and ("line " .. ((d.range or d.targetRange).start.line + 1)) or "nothing"))
vim.api.nvim_buf_set_lines(buf, 4, 5, false, { "print(scores)" })
local cleared = vim.wait(10000, function() return #vim.diagnostic.get(buf) == 0 end, 100)
say("after fixing the typo: " .. (cleared and "no mistakes" or (#vim.diagnostic.get(buf) .. " mistakes")))
vim.api.nvim_buf_set_lines(buf, 4, 5, false, { "fn less(n):", "    promises result >= 0", "    return n - 1" })
vim.wait(10000, function() return #vim.diagnostic.get(buf) > 0 end, 100)
for _, d in ipairs(vim.diagnostic.get(buf)) do
  local kind = d.severity == vim.diagnostic.severity.WARN and "warning" or "mistake"
  say(string.format("%s on line %d: %s", kind, d.lnum + 1, (d.message:gsub("\n.*", ""))))
end
vim.fn.writefile(out, result_file)
vim.lsp.stop_client(client_id)
vim.cmd("qa!")
