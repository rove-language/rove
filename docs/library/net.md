# `net`: network connections (TCP)

Plain network connections: a server listens on a port, a client connects, and both send and receive text. Time limits are in seconds; 0 waits as long as it takes. Higher-level web tools are in [`http`](http.md) and the [harbor](../packages/harbor.md) package.

```rove
use net
```

## Contents

### `net.listen(host, port)`

Start a server on a port and give it back; host "localhost" lets only this computer connect, "" any computer; port 0 picks a free one.

### `net.accept(server, seconds)`

Wait for the next connection to a server and give it back; nothing if the seconds pass first (0 waits as long as it takes).

### `net.connect(host, port, seconds)`

Connect to a server, like ("example.com", 80, 10), and give back the connection.

### `net.send(connection, text)`

Send text; false if the other side has hung up.

### `net.receive(connection, seconds)`

The text that has arrived (maybe only part of a message), "" once the other side hangs up, or nothing if the seconds pass first (0 waits as long as it takes).

### `net.send_file(connection, path)`

Send everything in a file, straight from the disk (pictures too); false if the other side has hung up.

### `net.ready(handles, seconds)`

Wait until any of a list of servers and connections has something to read, and give back those that do; [] if the seconds pass first (0 waits as long as it takes).

A program that has called `net.ready` serves many at once, so from then on none of them can hold it up. `net.send` and `net.send_file` don't wait for a connection that is slow to read: what doesn't fit yet goes out while the program waits in `net.ready`, `net.accept` or `net.receive`, and when it ends. A connection that takes nothing for 30 seconds, or has more than 64 MB waiting (16 MB for a WebSocket) when you send it more, is hung up. `net.close` still sends what was sent before it.

### `net.run(command, options)`

Start a program and give back a connection to it, so that yours can go on with other things: `net.receive` gives what it prints, as it's printed, and `net.ready` says when there is some. `command` and `options` are as for [`system.run`](system.md), with `"input"`, `"folder"` and `"env"`. Without `"input"`, `net.send` types into it.

`net.close` stops the program, and it's stopped when yours ends.

### `net.ask(options)`

Ask a website for something and give back a connection its answer arrives over, or `nothing` where that needs the curl program. [`http.start`](http.md) does this for you, and is the one to use.

### `net.outcome(connection)`

How a program from `net.run` or a request from `net.ask` ended, once `net.receive` gives `""`: a dictionary of its `code`, `signal` and `errors`. This closes the connection.

### `net.byte_size(text)`

How many bytes `text` takes when it's sent, as a `Content-Length` header counts them. Letters like é take two or more, so this can be bigger than `text.length`.

### `net.close(handle)`

Hang up a connection, or stop a server.

### `net.port(server)`

The port a server is listening on.

### `net.peer(connection)`

The address of who is on the other end, like "127.0.0.1".

### `net.websocket(connection, key)`

Answer a browser's request for a WebSocket (key is its Sec-WebSocket-Key header) so the connection carries whole messages; false if the other side has hung up.

### `net.send_message(connection, text)`

Send one text message over a WebSocket; false if the other side has hung up.

### `net.receive_message(connection, seconds)`

The next whole message from a WebSocket, "" once the other side hangs up, or nothing if none came before the seconds passed (0 waits as long as it takes; pings are answered for you).

## WebSockets

A WebSocket is a connection a web page keeps open to a server, so either side can send a message at any time: chats, games, live numbers. The browser asks for one with an ordinary request that has an `Upgrade: websocket` header; read it (with `http.read_request`), then answer with `net.websocket(connection, headers["sec-websocket-key"])`. From then on, use `net.send_message` and `net.receive_message` on that connection instead of `send` and `receive`: each gives or takes one whole message. A message bigger than 16 MB, or one that breaks the rules, ends the connection (`receive_message` gives `""`). An empty message is passed over, as if none came. `net.close` on a WebSocket hangs up politely: it tells the browser the conversation is over (a close with code 1000) before it lets go, so the page sees a clean close, not a dropped line.

This is the server's side only, and works in native programs, not in a web page or on a board. Most programs don't need it directly: the [harbor](../packages/harbor.md) package's socket routes (`harbor.socket`) are built on it.

## Example

A server and a client in one program, talking to each other:

```rove
use net

let server = net.listen("localhost", 0)
let client = net.connect("localhost", net.port(server), 5)
let conn = net.accept(server, 5)
net.send(client, "ping")
print(net.receive(conn, 5))
net.send(conn, "pong")
print(net.receive(client, 5))
net.close(client)
net.close(conn)
net.close(server)
```

```output
ping
pong
```
