"""Fake Resend, Cloudflare, Slack and webhook receiver for e2e/alerts.sh:
appends each POST as one JSON line {path, auth, event, sig, raw, body} to
<out>. Answers 404 on /missing and 401 to the key "denied-key". Usage: mail_stub.py <port> <out>."""
import json, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT, OUT = int(sys.argv[1]), sys.argv[2]


class H(BaseHTTPRequestHandler):
    def do_POST(self):
        raw = self.rfile.read(int(self.headers["Content-Length"])).decode()
        with open(OUT, "a") as f:
            f.write(json.dumps({
                "path": self.path,
                "auth": self.headers["Authorization"],
                "event": self.headers["X-Tatu-Event"],
                "sig": self.headers["X-Tatu-Signature"],
                "raw": raw,
                "body": json.loads(raw),
            }) + "\n")
        self.send_response(
            404 if self.path == "/missing"
            else 401 if self.headers["Authorization"] == "Bearer denied-key"
            else 200
        )
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(b'{"id":"e2e"}')

    def log_message(self, *_):
        pass


ThreadingHTTPServer(("127.0.0.1", PORT), H).serve_forever()
