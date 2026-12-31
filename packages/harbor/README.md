# harbor

Web apps and sites in Rove: routes, pages from templates, forms, cookies, sessions, JSON APIs, live pages that change without writing JavaScript, and sockets for chats and anything else the server tells the page as it happens.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add harbor
```

That puts a copy in `rove_packages/harbor/`, where you can read it and even change it. Then `use harbor` in your program.

[GUIDE.md](GUIDE.md) walks through building a web app with it, from the first page to putting it online.

## Examples

- [examples/notes](examples/notes): a small notes app
- [examples/chat](examples/chat): a chat room, with a socket route
- [examples/poll](examples/poll): a live poll; the page is Rove too (page and wire), and the server hangs up when the poll ends
- [examples/shopping](examples/shopping): a shopping list whose pages are made of `page` pieces: no HTML, CSS or JavaScript to write

## Using it

```text
use harbor

fn home(request) = harbor.page("pages/home.html", {"name": "Mia"})
fn note(request) = {"id": request.params["id"], "text": "Buy milk"}

harbor.serve({
    "/": home,
    "/notes/:id": note,
    "POST /notes": add,
    "/static": "public",
})
```

Then open http://localhost:8000 in a browser.

A route is a method (GET, if you don't say), a path and a function. A folder's name in place of the function serves the files in it. Or make the app first and add to it one route at a time, which is the same:

```text
var app = harbor.app()
harbor.get(app, "/", home)
harbor.folder(app, "/static", "public")
harbor.serve(app)
```

A route's function gets a Request and gives back what to answer with:

```text
text                  plain text, shown as it is (harbor.html() or
                      harbor.page() for a page: see "Safe by default")
a dictionary or list  JSON, for apps and other programs
a record              JSON too, with its fields as names
nothing               204 No Content: done, nothing to show
ok(value)             the value, answered as above
err(why)              400 Bad Request, with why as the message
harbor.page(...)      a template filled in with your values
pieces of a page      a web page, with the page package: hand
                      harbor.serve its page.reply (see harbor.app)
harbor.redirect(...), harbor.not_found(...), harbor.status(...),
harbor.as_json(...), harbor.file(...)  for anything else
```

If a route stops with an error, the app keeps running: that request gets 500 Internal Server Error, and the error is printed.

Safe by default: text a route gives back is sent as plain text, never as HTML. So "Hello, {request.query["name"]}" can't be turned into a page that runs someone's script. For HTML, use a template with harbor.page(), which makes every value safe, or harbor.html() for HTML you put together yourself (with harbor.escape() around anything a visitor sent).

A socket route keeps a connection open both ways (a WebSocket), for chats and anything else the server tells the page as it happens:

```text
fn chat(event):
    if event.kind == "message":
        harbor.send_all(event.socket, harbor.escape(event.text))
harbor.socket(app, "/chat", chat)
```

Inside the package:

```text
harbor.rv     this file: apps, routes, requests, answers, serving
template.rv   the template language for pages
live.rv       live pages: parts that update without JavaScript
```

Built on the standard library's http and net. harbor reads many requests at once, so a slow visitor doesn't hold up the others, and a route that waits for another server or a program doesn't either. Routes that change something (every method but GET) wait for each other, so they never trip over each other's data. That needs Rove 0.7.0 or later.

### Types

#### `harbor.Request`

What a visitor asked for.

| Field | About |
| --- | --- |
| `method: text` |  |
| `path: text` | Like "/notes/7". |
| `params: dict = {}` | The : parts of the route's path: {"id": "7"}. |
| `query: dict = {}` | After the ? in the address: ?q=rove gives {"q": "rove"}. |
| `form: dict = {}` | What a form sent, by each field's name. |
| `files: dict = {}` | Files a form sent, by each field's name: an Upload, or a list of them if one field sent several. See Upload. |
| `headers: dict = {}` | Header names are lowercase, like "user-agent". |
| `body: text = ""` | The body as it came, for JSON and the like: see harbor.json_body. |
| `cookies: dict = {}` | The browser's cookies, by name. |
| `session: dict = {}` | Values kept between this visitor's requests, until they close the browser: request.session["user"] = "mia". Kept in memory. |
| `ip: text = ""` | The visitor's address, like "127.0.0.1". Behind an HTTPS proxy on this computer (see harbor.serve), the one the proxy says they have. |
| `secure: bool = false` | True if visitors use https:// (harbor.serve(app) <proxy: https>). Cookies are then only ever sent over HTTPS. |
| `live: bool = false` | True for a request from a live- attribute (see live.rv). |
| `new_cookies: list = []` | Cookies to send back, made by set_cookie. |

#### `harbor.Reply`

What harbor sends back. Routes make these with the functions below, or give back plain values (see the top of this file).

| Field | About |
| --- | --- |
| `status: number = 200` |  |
| `headers: dict = {}` |  |
| `body: text = ""` |  |
| `file: text = ""` | A file to send as the body, straight from the disk. |

#### `harbor.Upload`

A file somebody sent with a form. The form needs a file box, and has to say it sends files:

```text
<form method="post" action="/photos" enctype="multipart/form-data">
  <input type="file" name="photo"> <button>Send</button>
</form>

fn add(request):
    let photo = request.files.get("photo", nothing)
    if photo == nothing or photo.kind != "image/png":
        return err("choose a PNG picture")
    files.write("photos/{random.token(16)}.png", photo.content)
```

The name and kind are what the visitor's browser says, and anyone can say anything: pick your own name for the file you keep, and serve only the kinds you mean to. A whole request can be 10 MB at most, and a slow line gets the time it needs to send it.

| Field | About |
| --- | --- |
| `name: text` | What it was called on the visitor's computer, without folders. |
| `kind: text` | Like "image/png", or "" if the browser didn't say. |
| `content: text` | What's in it, ready for files.write. It can be any bytes. |
| `size: number` | In bytes. |

#### `harbor.Socket`

A browser connected to a socket route.

| Field | About |
| --- | --- |
| `connection: number` | The net connection it travels on. |
| `request: any` | The request that opened it: its params, query, cookies and session. |
| `handler: any` | The route's function. |
| `everyone: list = []` | The connections open on the same route, this one too. |

#### `harbor.SocketEvent`

What happened on a socket, as its route's function gets it.

| Field | About |
| --- | --- |
| `kind: text` | "open" (a browser connected), "message" (it sent one) or "close" (it went away; sending to it does nothing now). |
| `socket: any` | Which browser: give it to harbor.send_to or harbor.send_all. |
| `text: text = ""` | The message, as it came. |
| `form: dict = {}` | A message that is a JSON object, like the fields a live-socket form sends ({"text": "Hi"}), read into a dictionary. |


### Functions

#### `harbor.app(routes = {}, show = nothing)`

A new app: empty, or with routes, written "METHOD /path": function. Leave out the method for GET, write SOCKET for a socket route, and give a folder's name in place of a function to serve the files in it.

```text
var app = harbor.app({"/": home, "POST /notes": add, "/static": "public"})
```

show makes the HTML for a route that gives back pieces of a page. With the page package that's page.reply:

```text
use harbor
use page

fn home(request) = [page.heading("Notes"), page.bullets(notes)]

harbor.serve({"/": home}, page.reply)
```

It gets the piece, and whether this is a live request, which wants a part of a page and not a whole one.

#### `harbor.get(app, path, handler)`

Add a route for GET requests to `path`: `harbor.get(app, "/notes/:id", show_note)`.

#### `harbor.post(app, path, handler)`

Add a route for POST requests, which forms send.

#### `harbor.put(app, path, handler)`

Add a route for PUT requests.

#### `harbor.patch(app, path, handler)`

Add a route for PATCH requests.

#### `harbor.delete(app, path, handler)`

Add a route for DELETE requests.

#### `harbor.route(app, method, path, handler)`

Add a route: when a request with this method asks for this path, call handler with it. A part of the path starting with : matches anything, and shows up in request.params: "/notes/:id" matches "/notes/7", with params {"id": "7"}. A last part starting with * matches the rest of the path, slashes and all: "/docs/*page".

#### `harbor.folder(app, prefix, path)`

Serve the files in a folder as they are, for pictures, CSS and the like: folder(app, "/static", "public") answers /static/logo.png with public/logo.png.

#### `harbor.when_missing(app, handler)`

Choose what to show when no route matches: a function like any route's.

#### `harbor.before(app, ask)`

Ask something before every route. ask gets the request, and gives back nothing to go on to the route, or an answer to send instead:

```text
fn closed(request) = if open: nothing else: harbor.redirect("/closed")

harbor.before(app, closed)
```

It's asked for addresses with no route too, but not for files in a folder or for sockets.

#### `harbor.socket(app, path, handler)`

Add a socket route: a browser that opens a WebSocket to this path (`live-socket="/chat"` in a page, or `new WebSocket(...)` in a script) stays connected, and handler gets a SocketEvent each time something happens: "open" when it connects, "message" for each message it sends, and "close" when it goes away. Answer with harbor.send_to (just that browser) or harbor.send_all (every browser on this route), and hang up on a browser with harbor.close.

#### `harbor.send_to(socket, message)`

Send a message to one browser on a socket: text as it is, and a dictionary or list as JSON, for a page that uses wire.connect. Text a page puts in as HTML (live-socket does) should be made safe first: harbor.escape or harbor.fill. False if that browser has gone.

#### `harbor.send_all(socket, message)`

Send a message to every browser connected to the same socket route, the one that sent the message too.

#### `harbor.close(socket)`

Hang up on one browser, politely: it is told the conversation is over (a WebSocket close, code 1000), so a page using wire.connect hears "closed" and live-socket doesn't try to reconnect. The route then gets its "close" event as usual. Closing a socket twice does nothing.

#### `harbor.follow(going, hear)`

Hear another server's answer piece by piece, as it arrives, while everyone else is still being served. going is from http.start, made with `var`, and hear gets it with each new piece of the answer's body:

```text
var going = http.start("POST", "https://api.example.com/write", question)?
harbor.follow(going, fn(going, piece) = harbor.send_all(room, piece))
```

hear is called one last time when there is no more, with going.ended true and why it broke off in going.problem ("" if it didn't). Look at going.response.status too: a server can also answer that it won't. http.stop_waiting(going) hangs up before the end. A piece can stop in the middle of a word, or of a letter.

#### `harbor.later(going, then)`

A route's answer that needs another server's answer first. The visitor waits, and nobody else does. then gets ok(response) or err(why), as from http.request, and gives back what a route would:

```text
fn weather(request):
    let going = http.start("GET", "https://api.example.com/pune")?
    return harbor.later(going, fn(answer) = shown(answer))
```

`<seconds: ...>` of http.start says how long it may take.

#### `harbor.serve(routes, show = nothing) <port: number = 8000, host: text = "localhost", mode: develop | production = develop, log: requests | quiet = requests, proxy: none | https = none, changes: one_by_one | together = one_by_one>`

Start answering requests, until the program is stopped (Ctrl+C). Give it an app, or the routes to make one from, with show if you like, as for harbor.app: harbor.serve({"/": home}, page.reply). Its settings:

```text
port      where to listen: 8000 means http://localhost:8000
host      "localhost" lets only this computer visit; "" lets any
          computer on the network visit
mode      production keeps error pages from showing what went wrong
          inside, only that something did
log       quiet stops the line printed for each request
proxy     https says visitors come through a program in front that
          does HTTPS, like Caddy or nginx: cookies are then kept to
          HTTPS, and request.ip is the visitor's address, not the
          proxy's
changes   together lets routes that change something (every method but
          GET) go on at the same time too. As it is, one waits until
          the one before it is done; GET routes never wait for others

harbor.serve(app) <port: 3000, mode: production>
```

harbor speaks plain HTTP. To put an app online with HTTPS, run a proxy in front of it: GUIDE.md, "Putting it online", has the whole setup.

#### `harbor.html(body, status = 200)`

A web page, with a status (200 unless you say).

#### `harbor.plain(body, status = 200)`

Plain text, with a status.

#### `harbor.as_json(value, status = 200)`

Any value as JSON, with a status: `harbor.as_json(note, 201)`.

#### `harbor.page(path, values = {})`

A page made from a template file and your values (see template.rv):

```text
harbor.page("pages/note.html", {"note": note})
```

#### `harbor.fill(source, values = {})`

Fill in a template written as text, not in a file.

#### `harbor.escape(t)`

Make text safe to put in HTML yourself.

#### `harbor.redirect(to, status = 303)`

Send the browser to another address. With live pages, the whole page moves there.

#### `harbor.not_found(message = "Not found")`

A 404 Not Found answer with a message.

#### `harbor.status(code, message = "")`

Any status with a message, like harbor.status(403, "Members only").

#### `harbor.file(path) <days: number = 0>`

A file from the disk, with its type worked out from its name. Browsers keep a copy, and ask each time whether it's still the newest, which costs them almost nothing when it is.

<days: 365> says not to even ask for that long. Only do that for a file that never changes, like a photo with a new name for each new photo.

#### `harbor.download(name, body)`

Something to save instead of show, like a spreadsheet made just now:

```text
return harbor.download("orders.csv", rows_as_csv)
```

The name is what the browser saves it as, and its end gives the type.

#### `harbor.json_body(request)`

The body read as JSON: ok(value), or err(why) if it isn't JSON.

JSON made to look like a piece of a page is refused too. Without that, a visitor could send one for you to keep, and it would be shown to the next visitor as part of your page, scripts and all.

#### `harbor.fields(request, names)`

What a form or a JSON request sent, for the names you ask for: ok(dictionary), with each one's words without the spaces around them, or err("name is missing") if one isn't there or is empty. With ?, a route answers 400 Bad Request with that message by itself:

```text
fn sign(request):
    let sent = harbor.fields(request, ["name", "words"])?
    messages.add(Message(sent["name"], sent["words"]))
    return messages
```

#### `harbor.set_cookie(request, name, value, days = 0)`

Ask the browser to keep a cookie, sent back with each later request. days is how long to keep it (0: until the browser closes).

#### `harbor.delete_cookie(request, name)`

Ask the browser to forget a cookie.

#### `harbor.end_session(request)`

Forget everything in this visitor's session, like when they log out.

*Made from the comments in [harbor.rv](harbor.rv). Read the file itself for every detail.*

## Testing

```console
$ rove test .
```

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).
