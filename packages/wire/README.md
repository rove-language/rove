# wire

Asking servers for data from the browser, and WebSockets, for page apps. An answer arrives at your function as `ok(data)` or `err(why)`, and the page draws itself again.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add wire
```

That puts a copy in `rove_packages/wire/`, where you can read it and even change it. Then `use wire` in your program, next to `use page` from the [page](https://github.com/rove-language/rove/tree/main/packages/page) package.

Programs that use it are built for the browser:

```console
$ rove build app.rv --web    # a folder for any web host
```

## Examples

- [examples/guestbook](examples/guestbook): both halves of a guestbook in Rove: the page in `client.rv`, and the server in `server.rv`, with [harbor](https://github.com/rove-language/rove/tree/main/packages/harbor)

harbor's own [examples/poll](https://github.com/rove-language/rove/tree/main/packages/harbor/tree/main/examples/poll) is a live poll that uses wire's sockets.

## Using it

```text
use page
use wire

var notes = wire.ask("/api/notes")

fn add(fields):
    wire.post("/api/notes", fields, notes)

fn view() = [
    wire.show(notes, page.bullets),
    page.form([page.field("words"), page.button("Add")], add),
]
```

Asking a server takes time, and the page mustn't freeze while it waits, so each call returns at once. wire.ask gives back an Answer, which fills in when the server has answered, and wire.show shows it: "Loading..." first, then the data, or what went wrong.

What to do with an answer, the last value of each call below, is either an Answer to put it in, or a function of yours. The function is called with ok(data), or err(why) if it couldn't: no network, or the server said no. why is what a harbor route said, like err("a note needs some words"), or else like "404 Not Found". The page is drawn again after.

data is what the server sent: JSON becomes lists and dictionaries, and anything else is text. What you send goes as JSON, unless it's text.

A harbor app answers these: the same language on both ends, so a dictionary a route gives back arrives here as the same dictionary.

### Types

#### `wire.Answer`

What a server answered, or will. Keep it in a var: a let would hold on to how it was before the answer came. (wire.show and wire.again work either way.)

| Field | About |
| --- | --- |
| `data: any = nothing` | What it sent, or nothing until it has. |
| `problem: text = ""` | What went wrong the last time, or "". |
| `waiting: bool = false` | Is a request on its way? |
| `address: text = ""` | Where it was asked for. |
| `id: number = 0` | Which one it is, for wire's own use. |


### Functions

#### `wire.ask(address) <headers: text = "">`

Ask for something, and get an Answer, which fills in when it comes.

#### `wire.show(answer, shown)`

An Answer as a piece of a page: "Loading..." until it comes, then what shown(data) gives back. If something went wrong, it says what, above the data from before if there is any.

#### `wire.again(answer) <headers: text = "">`

Ask for the same thing again, to see what's new. What came before stays until the new answer is there.

#### `wire.get(address, then) <headers: text = "">`

Ask for something: then(ok(data)) with what the server sent.

#### `wire.post(address, data, then) <headers: text = "">`

Send something new, like a form's values or a new note.

#### `wire.put(address, data, then) <headers: text = "">`

Send something to replace what's at an address.

#### `wire.delete(address, then) <headers: text = "">`

Ask the server to remove something.

#### `wire.send(method, address, data, then) <headers: text = "">`

Any method. <headers:> adds request headers, one per line or separated by ";", like <headers: "Authorization: Bearer abc123">.

#### `wire.form(values)`

Values and files to send together, as a form in a page would: give it to post. A file is what page.file_box hands over, or a list of them.

```text
wire.post("/photos", wire.form({"title": title, "photo": files[0]}), added)
```

A harbor route finds them in request.form and request.files.

#### `wire.connect(address, on_message, on_change = nothing)`

Connect, and call on_message(data) for each message. Gives back the socket, for wire.say and wire.close. on_change(state), if given, hears "open" and "closed".

#### `wire.say(socket, data)`

Send a message (as JSON, unless it's text). False if the socket isn't open (yet, or any more).

#### `wire.close(socket)`

Hang up a socket.

## Testing it

```console
$ node tests/in_browser.js path/to/rove
```

builds a page that uses every function here, and the guestbook, and checks both in a real browser, as JavaScript and as WebAssembly. It needs Playwright, and clang for WebAssembly.

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
