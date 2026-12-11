"""Fake GitHub for e2e/github.sh: the App API and git over dumb HTTP.

Usage: github_stub.py <port> <dir>. <dir> holds key.pem, pub.pem and
<owner>/<repo>.git bare repos. The API lives under /api.
"""
import base64, json, os, subprocess, sys, tempfile, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT, DIR = int(sys.argv[1]), sys.argv[2]
TOKEN, INSTALLATION, APP_ID = "ghs_e2e", 7, 42
REPOS = ["e2e/site", "e2e/old"]


def b64url(s):
    return base64.urlsafe_b64decode(s + "=" * (-len(s) % 4))


def jwt_ok(auth):
    """RS256 signed by the app's key, issued by the app, not expired."""
    try:
        head, claims, sig = auth.removeprefix("Bearer ").split(".")
        c = json.loads(b64url(claims))
        with tempfile.NamedTemporaryFile() as f:
            f.write(b64url(sig))
            f.flush()
            ok = subprocess.run(
                ["openssl", "dgst", "-sha256", "-verify", f"{DIR}/pub.pem", "-signature", f.name],
                input=f"{head}.{claims}".encode(), capture_output=True,
            ).returncode == 0
        return ok and c["iss"] == APP_ID and c["iat"] <= time.time() < c["exp"] and json.loads(b64url(head))["alg"] == "RS256"
    except Exception:
        return False


class H(BaseHTTPRequestHandler):
    def send(self, code, body):
        data = json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_POST(self):
        auth = self.headers.get("Authorization", "")
        if self.path == "/api/app-manifests/good-code/conversions":
            return self.send(201, {"id": APP_ID, "slug": "tatu-e2e", "pem": open(f"{DIR}/key.pem").read(), "webhook_secret": "whsec-e2e"})
        if self.path == f"/api/app/installations/{INSTALLATION}/access_tokens":
            return self.send(201, {"token": TOKEN}) if jwt_ok(auth) else self.send(401, {"message": "bad jwt"})
        self.send(404, {"message": "Not Found"})

    def do_GET(self):
        auth = self.headers.get("Authorization", "")
        path = self.path.split("?")[0]
        if path.startswith("/api/app/installations/"):
            if not jwt_ok(auth):
                return self.send(401, {"message": "bad jwt"})
            return self.send(200, {"id": INSTALLATION, "account": {"login": "e2e"}}) if path.endswith(f"/{INSTALLATION}") else self.send(404, {"message": "Not Found"})
        if path.startswith("/api/"):
            if auth != f"Bearer {TOKEN}":
                return self.send(401, {"message": "bad token"})
            if path == "/api/installation/repositories":
                return self.send(200, {"total_count": len(REPOS), "repositories": [
                    {"full_name": r, "default_branch": "main", "private": True, "pushed_at": f"2026-12-0{i + 1}T00:00:00Z"}
                    for i, r in enumerate(REPOS)]})
            if path.startswith("/api/repos/") and path.endswith("/branches"):
                return self.send(200, [{"name": "main"}, {"name": "dev"}])
            return self.send(404, {"message": "Not Found"})
        # git dumb HTTP, private: only the installation token reads it.
        if auth != "Basic " + base64.b64encode(f"x-access-token:{TOKEN}".encode()).decode():
            self.send_response(401)
            self.send_header("WWW-Authenticate", 'Basic realm="GitHub"')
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
