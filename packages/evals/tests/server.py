# A stand-in for a model server, for the tests: python3 server.py PORT_FILE
# It answers "What is A + B?" and does what the prompt says goes wrong.
import http.server, json, os, re, socketserver, sys, threading, time

seen, lock = {}, threading.Lock()
open_now = most = asked = 0


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def send(self, code, body, headers=()):
        data = json.dumps(body).encode() if not isinstance(body, bytes) else body
        self.send_response(code)
        for name, value in headers:
            self.send_header(name, value)
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        self.send(200, {"asked": asked, "most": most})

    def do_POST(self):
        global open_now, most, asked
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        prompt = body["messages"][-1]["content"]
        with lock:
            open_now += 1
            most = max(most, open_now)
            asked += 1
            seen[prompt] = seen.get(prompt, 0) + 1
            times = seen[prompt]
        try:
            self.answer(body, prompt, times)
        finally:
            with lock:
                open_now -= 1

    def answer(self, body, prompt, times):
        claude = self.path == "/v1/messages"
        key = self.headers.get("x-api-key") if claude else self.headers.get("authorization")
        if (key not in ("sesame", "Bearer sesame") and "ANY_KEY" not in os.environ) or (claude and not self.headers.get("anthropic-version")):
            return self.send(401, {"error": "bad key"})
        if "busy" in prompt and times == 1:
            return self.send(429, {"error": "slow down"}, [("retry-after", "1")])
        if "overloaded" in prompt and times == 1:
            return self.send(529, {"error": "overloaded"})
        if "forbidden" in prompt:
            return self.send(400, {"error": "that isn't allowed"})
        if "broken" in prompt:
            return self.send(200, b"<html>oops")
        if "drops" in prompt:
            self.close_connection = True
            return self.connection.close()
        time.sleep(3 if "slow" in prompt else 0.05)
        a, b = map(int, re.search(r"(\d+) \+ (\d+)", prompt).groups())
        said = str(a + b + (1 if "wrong" in prompt else 0))
        stop = "max_tokens" if "long" in prompt else "end_turn"
        if claude:
            self.send(200, {"content": [{"type": "thinking", "thinking": ""}, {"type": "text", "text": said}],
                            "stop_reason": stop, "usage": {"input_tokens": 10, "output_tokens": 5}})
        else:
            self.send(200, {"choices": [{"message": {"content": said}, "finish_reason": "stop"}],
                            "usage": {"prompt_tokens": 10, "completion_tokens": 5}})


class Server(http.server.ThreadingHTTPServer):
    request_queue_size = 512

    # Python's own looks up this computer's name, which takes 30 seconds on
    # some Macs.
    def server_bind(self):
        socketserver.TCPServer.server_bind(self)
        self.server_name, self.server_port = self.server_address[:2]


server = Server(("127.0.0.1", 0), Handler)
with open(sys.argv[1], "w") as f:
    f.write(str(server.server_port))
threading.Timer(300, lambda: server.shutdown()).start()
server.serve_forever()
