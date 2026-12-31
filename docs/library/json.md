# `json`: reading and writing JSON

JSON objects become dictionaries (in their order), arrays become lists, `null` becomes `nothing`, and numbers become numbers. Records are written as objects. Bad JSON stops with the line and column of the problem.

```rove
use json
```

## Contents

### `json.parse(text)`

The value JSON text holds: objects become dictionaries, arrays lists, null nothing.

### `json.text(value)`

A value written as JSON, on one line.

### `json.pretty(value)`

A value written as JSON, over several lines with indents.

## Example

```rove
use json

let data = json.parse("\{\"name\": \"Ava\", \"tags\": [\"a\", null]\}")
print(data["name"], data["tags"])

type Player:
    name: text
    score: number = 0
print(json.text(Player("Mia", 3)))
print(json.pretty({"ok": true}))
```

```output
Ava ["a", nothing]
{"name":"Mia","score":3}
{
  "ok": true
}
```
