# `http`: the web: clients and the parts of a server

```text
use http

# Ask a website for a page:
match http.get("https://example.com"):
    ok(page) => print(page.status, page.body.length)
    err(why) => print("couldn't: {why}")

# Send JSON to a web service:
let reply = http.post_json("https://api.example.com/notes", {"text": "hi"})?
```

HTTP is plain text sent over a network connection. A request looks like:

```text
GET /search?q=rove HTTP/1.1          <- method, target, version
Host: example.com                    <- headers, one per line
Accept: text/html
                                     <- an empty line ends the headers
(the body, if there is one)
```

and a response looks the same, with a status line first instead:

```text
HTTP/1.1 200 OK
Content-Type: text/html
Content-Length: 13

<h1>Hi!</h1>
```

This file reads and writes that text, and fetches pages. It has no opinions about how a web app is laid out: the `harbor` package builds a server framework on top of it. It is written in Rove, on the built-in `net` library. "https://" addresses go through curl, which comes with macOS, Windows and most Linux systems: the library it's made of where that's there, and the program otherwise.

## Example

```rove
use http

print(http.encode("a b&c"), http.decode("a%20b"), http.status_text(404))
print(http.parse_query("q=rove&page=2"), http.make_query({"q": "a b"}))
print(http.parse_url("http://localhost:8000/a?b=1"))
```

```output
a%20b%26c a b Not Found
{"q": "rove", "page": "2"} q=a%20b
ok({"scheme": "http", "host": "localhost", "port": 8000, "target": "/a?b=1"})
```

Fetching (this needs the network, so it isn't run when these docs are
tested):

```rove check
use http

match http.get_json("https://api.example.com/weather?city=Pune"):
    ok(weather) => print(weather["temperature"])
    err(why) => print("no weather today: {why}")
```

## Functions

### `http.get_json(url, headers = {}) <seconds: number = 30>`

Fetch an address and read its JSON: ok(value) or err(why).

### `http.post_json(url, value, headers = {}) <seconds: number = 30>`

Send a value as JSON, and read the answer's JSON: ok(value) or err(why).

### `http.request(method, url, body = "", headers = {}) <seconds: number = 30>`

Ask a server for something. method is "GET", "POST" and so on; headers is a dictionary like {"Accept": "application/json"}. <seconds: 10> sets the most to wait (30 unless you say). Gives back ok(response), or err(why) if no answer came. The seconds are for the whole answer, and one that breaks off is an err. Any status, 404 included, is an answer: check response.status.

### `http.get(url, headers = {}) <seconds: number = 30>`

Fetch an address: `ok(response)` or `err(why)`. `<seconds: 30>` is the most to wait. When the server says the page moved (a status like 301 or 302), that is the answer: the new address is in response.headers["location"].

### `http.post(url, body, headers = {}) <seconds: number = 30>`

Send a body to an address: `ok(response)` or `err(why)`. `<seconds: 30>` is the most to wait.

### `http.start(method, url, body = "", headers = {}) <seconds: number = 600>`

Ask a server for something, and go on at once, without waiting for the answer: ok(going), or err(why). Each time net.ready says that going.connection has something, more(going) gives the next piece of the answer's body. So an answer can be shown while it is still being written, and a server can wait for another server without keeping its own visitors waiting (harbor.follow and harbor.later do this for you).

```text
var going = http.start("GET", "https://example.com/big.txt")?
while not going.ended:
    print(http.more(going))
if going.problem != "":
    print("it broke off: {going.problem}")
```

<seconds: 600> is the most the whole answer may take. stop_waiting hangs up before the end. It needs curl, for http:// too.

### `http.more(going)`

The next piece of the answer's body, waiting for it if it isn't here yet. "" can mean that only the headers came, or that it has ended: look at going.ended. A piece can stop in the middle of a line, or even of a letter, so put pieces together before you read them.

### `http.stop_waiting(going)`

Hang up on an answer you no longer want.

### `http.status_text(code)`

The words that go with a status code: status_text(404) is "Not Found".

### `http.encode(t)`

Make text safe to put in an address: encode("a b&c") is "a%20b%26c".

### `http.decode(t, plus_is_space = true)`

Turn %XX back into letters: decode("a%20b") is "a b". In a query or a form, + also means a space; plus_is_space = false keeps + as it is.

### `http.parse_query(t)`

Read a query like "q=rove&page=2" into {"q": "rove", "page": "2"}. Every value is text. A name with no = gets "".

### `http.make_query(values)`

Write a dictionary as a query: make_query({"q": "a b"}) is "q=a%20b".

### `http.parse_url(url)`

Split an address into its parts:

```text
parse_url("http://localhost:8000/a?b=1")
is {"scheme": "http", "host": "localhost", "port": 8000, "target": "/a?b=1"}
```

### `http.read_request(connection, seconds = 10, limit = 10000000)`

Read one request from a connection. Gives back ok(request), err(why) if what arrived isn't a request this can read, or nothing if the other side hung up before sending anything. seconds is how long the whole request may take to arrive, so a client sending one byte at a time can't keep the server waiting forever. Bodies over limit bytes are turned away.

### `http.parse_request(got, bytes, limit = 10000000)`

Read a request from the text that has arrived so far. bytes is that text's size in bytes (kept by the caller, so it isn't counted again for each new piece). Gives back nothing if more is still to come, ok(request) once it's all here, or err(why) if it isn't a request this can read.

A body sent in pieces (Transfer-Encoding: chunked) isn't read: the request comes back with an empty body and that header, and a server should answer 501 Not Implemented. Browsers don't send bodies that way.

### `http.waits_to_send(got)`

Is a request whose body hasn't arrived yet waiting to be told to send it? got is the text that has arrived so far. Some programs, like curl, ask first before they send a big body. A server answers with `net.send(connection, http.GO_AHEAD)`, once, and then reads on. `http.read_request` and harbor do this for you.

### `http.response_head(response, body_size)`

The start of a response, up to and including the empty line. body_size is the body's size in bytes. Connection: close says the connection ends after this response.

### `http.write_response(connection, response)`

Send a response. Gives back false if the other side hung up first.

### `http.header_line(name, value)`

One "Name: value" line. A new line inside a header would end it and start another, so text from a visitor (like an address to redirect to) could add headers of its own, like a cookie. That's refused.

### `http.byte_size(t)`

How many bytes some text takes up when sent. Content-Length counts bytes, not letters, and letters like é take two bytes or more.


---

*This page is made from the comments in `library/std/http.rv`. Read the file itself for every detail.*
