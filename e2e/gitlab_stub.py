"""Fake GitLab for e2e/gitlab.sh: OAuth, the v4 API and git over dumb HTTP.

Usage: gitlab_stub.py <port> <dir>. <dir> holds <group>/<project>.git bare
repos. Access tokens expire in 60s, under Tatu's 5-minute margin, so every
use refreshes, and each refresh token works once, like GitLab's.
"""
import base64, json, os, sys, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, unquote, urlsplit

PORT, DIR = int(sys.argv[1]), sys.argv[2]
CLIENT_ID, SECRET = "cid-e2e", "csec-e2e"
REDIRECT = sys.argv[3]
PROJECTS = ["e2e/site", "e2e/sub/old"]
state = {"n": 0, "access": None, "refresh": None, "refreshes": 0, "hooks": []}
lock = threading.Lock()


def issue():
    state["n"] += 1
    state["access"], state["refresh"] = f"glat_e2e_{state['n']}", f"glrt_e2e_{state['n']}"
    return {"access_token": state["access"], "refresh_token": state["refresh"], "expires_in": 60, "token_type": "Bearer"}


class H(BaseHTTPRequestHandler):
    def send(self, code, body):
        data = json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def body(self):
        return json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}")

    def bearer_ok(self):
        return self.headers.get("Authorization") == f"Bearer {state['access']}"

    def do_POST(self):
        path = urlsplit(self.path).path
        b = self.body()
        with lock:
            if path == "/oauth/token":
                if (b.get("client_id"), b.get("client_secret"), b.get("redirect_uri")) != (CLIENT_ID, SECRET, REDIRECT):
                    return self.send(401, {"error": "invalid_client"})
                if b.get("grant_type") == "authorization_code" and b.get("code") == "good-code":
                    return self.send(200, issue())
                if b.get("grant_type") == "refresh_token" and b.get("refresh_token") == state["refresh"]:
                    state["refreshes"] += 1
                    return self.send(200, issue())
                return self.send(400, {"error": "invalid_grant"})
            if path.startswith("/api/v4/projects/") and path.endswith("/hooks"):
                if not self.bearer_ok():
                    return self.send(401, {"message": "401 Unauthorized"})
                project = unquote(path.removeprefix("/api/v4/projects/").removesuffix("/hooks"))
                if project not in PROJECTS:
                    return self.send(403, {"message": "403 Forbidden"})
                state["hook_id"] = state.get("hook_id", 0) + 1
                state["hooks"].append({"id": state["hook_id"], "project": project, **b})
                return self.send(201, {"id": state["hook_id"]})
        self.send(404, {"message": "404 Not Found"})

    def do_DELETE(self):
        path = urlsplit(self.path).path
        with lock:
            if not self.bearer_ok():
                return self.send(401, {"message": "401 Unauthorized"})
            hook_id = int(path.rsplit("/", 1)[1])
            before = len(state["hooks"])
            state["hooks"] = [h for h in state["hooks"] if h["id"] != hook_id]
            if len(state["hooks"]) == before:
                return self.send(404, {"message": "404 Not Found"})
        self.send_response(204)
        self.end_headers()

    def do_GET(self):
        url = urlsplit(self.path)
        path, q = url.path, parse_qs(url.query)
        if path == "/_state":
            return self.send(200, state)
        if path.startswith("/api/v4/"):
            if not self.bearer_ok():
                return self.send(401, {"message": "401 Unauthorized"})
            if path == "/api/v4/user":
                return self.send(200, {"username": "e2e"})
            if path == "/api/v4/projects":
                page = int(q.get("page", ["1"])[0])
                return self.send(200, [] if page > 1 else [
                    {"path_with_namespace": p, "default_branch": "main", "visibility": "private", "last_activity_at": f"2026-12-0{9 - i}T00:00:00Z"}
                    for i, p in enumerate(PROJECTS)])
            if path.endswith("/hooks"):
                project = unquote(path.removeprefix("/api/v4/projects/").removesuffix("/hooks"))
                return self.send(200, [{"id": h["id"], "url": h["url"]} for h in state["hooks"] if h["project"] == project])
            if path.endswith("/repository/branches"):
                return self.send(200, [{"name": "main"}, {"name": "dev"}])
            return self.send(404, {"message": "404 Not Found"})
        # git dumb HTTP, private: only the current access token reads it.
        if self.headers.get("Authorization") != "Basic " + base64.b64encode(f"oauth2:{state['access']}".encode()).decode():
            self.send_response(401)
            self.send_header("WWW-Authenticate", 'Basic realm="GitLab"')
            self.end_headers()
            return
        file = os.path.normpath(os.path.join(DIR, path.lstrip("/")))
        if not file.startswith(DIR + "/") or not os.path.isfile(file):
            self.send_response(404)
            self.end_headers()
            return
        data = open(file, "rb").read()
        self.send_response(200)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, fmt, *args):
        sys.stderr.write("stub: " + fmt % args + "\n")


ThreadingHTTPServer(("127.0.0.1", PORT), H).serve_forever()
