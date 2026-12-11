"""Fake Resend / Cloudflare for e2e/alerts.sh: appends each POST as one JSON
line {path, auth, body} to <out>. Usage: mail_stub.py <port> <out>."""
import json, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT, OUT = int(sys.argv[1]), sys.argv[2]


class H(BaseHTTPRequestHandler):
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        with open(OUT, "a") as f:
            f.write(json.dumps({"path": self.path, "auth": self.headers["Authorization"], "body": body}) + "\n")
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(b'{"id":"e2e"}')

    def log_message(self, *_):
        pass


ThreadingHTTPServer(("127.0.0.1", PORT), H).serve_forever()
