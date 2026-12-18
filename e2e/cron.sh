#!/usr/bin/env bash
# End-to-end: cron jobs. Bad input is refused with a code; two jobs set to
# every minute call a stub app on 127.0.0.1 at the app's port; the failing
# one mails a "Cron" alert with the response, a fixed one mails "resolved";
# "run now" records a manual run; the toggle and delete work. In the browser
# the cron tab lists the jobs and opens one in place.
# Needs git, curl, jq, sqlite3, python3, agent-browser.
# Writes e2e/artifacts/cron-<timestamp>/ with the run log, hits.log (every
# request the stub app got), mails.jsonl, jobs.json and cron-tab.png.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
PORT=15153
APP_PORT=18084
MAIL_PORT=18984
SLUG=e2e-cron
ART="$ROOT/e2e/artifacts/cron-$(date +%Y%m%d-%H%M%S)"
MAILS="$ART/mails.jsonl"
HITS="$ART/hits.log"
mkdir -p "$ART"
exec > >(tee "$ART/run.log") 2>&1

export LOCO_ENV=development
export PORT DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
export TATU_ALERT_TO=dev@tatu.test TATU_ALERT_FROM=tatu@tatu.test TATU_MAIL_KEY=e2e-key TATU_ALERT_EVERY=1
export TATU_MAIL_PROVIDER=resend TATU_MAIL_API="http://127.0.0.1:$MAIL_PORT/emails"
BIN="$ROOT/target/debug/tatu-cli"

cleanup() {
  for p in "${SERVER_PID:-}" "${STUB_PID:-}" "${APP_PID:-}"; do [[ -n $p ]] && kill "$p" 2>/dev/null; done
  agent-browser close >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; tail -30 "$WORK/server.log" 2>/dev/null; exit 1; }
# until_ok <seconds> <command...>: retries the command once a second
until_ok() { local n=$1; shift; for _ in $(seq "$n"); do "$@" >/dev/null 2>&1 && return 0; sleep 1; done; return 1; }
mail_with() { [[ -f $MAILS ]] && jq -e "select($1)" "$MAILS" >/dev/null; }

echo "== build"
cd "$ROOT" && cargo build -q && (cd frontend && pnpm run build >/dev/null)

echo "== stub app: /ok answers 200, anything else 500"
python3 - "$APP_PORT" "$HITS" <<'PY' &
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
port, out = int(sys.argv[1]), sys.argv[2]
class H(BaseHTTPRequestHandler):
    def do_GET(self):
        open(out, "a").write(self.path + "\n")
        ok = self.path.startswith("/ok")
        self.send_response(200 if ok else 500)
        self.end_headers()
        self.wfile.write(b'{"done":true}' if ok else b'{"error":"boom upstream 403"}')
    def log_message(self, *_): pass
ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()
PY
APP_PID=$!
python3 "$ROOT/e2e/mail_stub.py" "$MAIL_PORT" "$MAILS" &
STUB_PID=$!

echo "== app + server"
git init -q --bare -b main "$WORK/repo.git"
"$BIN" db migrate >/dev/null
"$BIN" task app:create slug:$SLUG repo:"$WORK/repo.git" branch:main >/dev/null
# The domain tab sets the port together with a domain; the fixture skips Caddy.
sqlite3 "$WORK/tatu.sqlite" "update apps set port = $APP_PORT where slug = '$SLUG'"
"$BIN" start >>"$WORK/server.log" 2>&1 &
SERVER_PID=$!
until_ok 30 curl -sf "localhost:$PORT/_ping" || fail "server did not start"

PW=e2e-cron-pass-123
"$BIN" task user:create email:e2e@tatu.test name:e2e password:"$PW" >/dev/null
JAR="$WORK/cookies"
. "$ROOT/e2e/signin.sh"
[[ $(signin "$JAR" "localhost:$PORT" e2e@tatu.test "$PW") == 204 ]] && pass "signed in" || fail "sign in"
api() { curl -s -b "$JAR" -c "$JAR" -X "$1" "localhost:$PORT$2" -H 'Content-Type: application/json' "${@:3}"; }
job() { printf '{"title":"%s","path":"%s","schedule":"%s","timezone":"%s","enabled":%s}' "$@"; }

echo "== input checked on save"
api POST /api/apps/$SLUG/cron -d "$(job x http://evil.test/ '* * * * *' UTC true)" | grep -q cron.bad_path \
  && pass "host in path refused" || fail "host in path accepted"
api POST /api/apps/$SLUG/cron -d "$(job x /ok '61 * * * *' UTC true)" | grep -q cron.bad_schedule \
  && pass "bad crontab refused" || fail "bad crontab accepted"
api POST /api/apps/$SLUG/cron -d "$(job x /ok '* * * * *' Mars/Base true)" | grep -q cron.bad_timezone \
  && pass "bad timezone refused" || fail "bad timezone accepted"
api POST /api/apps/$SLUG/cron -d "$(job x /ok '0 0 * * * *' UTC true)" | grep -q cron.bad_schedule \
  && pass "seconds field refused" || fail "six fields accepted"
api GET "/api/cron/preview?schedule=20+7+*+*+*&timezone=America/Toronto" \
  | jq -e '.next | length == 3 and (.[0] | test("T07:20:00-0[45]:00$"))' >/dev/null \
  && pass "preview: next 3 at 07:20 Toronto" || fail "bad preview"

echo "== two jobs, every minute"
OK=$(api POST /api/apps/$SLUG/cron -d "$(job 'Sertão · G1' '/ok?source=g1&status=publish' '* * * * *' America/Toronto true)" | jq .id)
BAD=$(api POST /api/apps/$SLUG/cron -d "$(job 'Turismo · Sebrae' /scrape/fail '* * * * *' UTC true)" | jq .id)
[[ $OK =~ ^[0-9]+$ && $BAD =~ ^[0-9]+$ ]] && pass "created $OK and $BAD" || fail "create"
api GET /api/apps/$SLUG/cron | jq -e ".target == \"127.0.0.1:$APP_PORT\"" >/dev/null && pass "target is the app port" || fail "bad target"
runs() { api GET /api/apps/$SLUG/cron | jq -e ".jobs[] | select(.id == $1) | .runs[0] | $2"; }
until_ok 75 runs "$OK" '.status == 200 and .ok and .trigger == "schedule"' && pass "scheduled run: 200" || fail "no scheduled run"
grep -qx '/ok?source=g1&status=publish' "$HITS" && pass "stub got the full path and query" || fail "path lost: $(cat "$HITS")"
until_ok 10 runs "$BAD" '.status == 500 and (.ok | not) and (.body | contains("boom"))' \
  && pass "failing run keeps status and body" || fail "no failing run"

echo "== alert"
until_ok 30 mail_with ".body.subject == \"❌ $SLUG: Turismo · Sebrae failed\" and (.body.text | contains(\"boom upstream 403\")) and (.body.html | contains(\"/apps/$SLUG/cron\"))" \
  && pass "cron alert mailed with the response" || fail "no cron alert: $(cat "$MAILS" 2>/dev/null)"
mail_with ".body.subject == \"❌ $SLUG: Sertão · G1 failed\"" && fail "alert for a passing job" || pass "no alert for the passing job"

echo "== fix it, run now -> resolved"
api PUT /api/cron/$BAD -d "$(job 'Turismo · Sebrae' /ok/sebrae '0 3 * * *' UTC true)" | jq -e '.schedule == "0 3 * * *"' >/dev/null \
  && pass "updated" || fail "update"
[[ $(api POST /api/cron/$BAD/run -o /dev/null -w '%{http_code}') == 202 ]] && pass "run now: 202" || fail "run now"
until_ok 10 runs "$BAD" '.ok and .trigger == "manual"' && pass "manual run recorded" || fail "no manual run"
until_ok 30 mail_with "(.body.subject // \"\" | startswith(\"✅ $SLUG: Turismo · Sebrae works again · \"))" && pass "resolved mailed" || fail "no resolved"

echo "== toggle off stops runs"
api PUT /api/cron/$OK -d "$(job 'Sertão · G1' '/ok?source=g1&status=publish' '* * * * *' America/Toronto false)" >/dev/null
BEFORE=$(grep -c '^/ok?source=g1' "$HITS")
sleep 65
[[ $(grep -c '^/ok?source=g1' "$HITS") == "$BEFORE" ]] && pass "disabled job not called" || fail "disabled job ran"

echo "== browser"
"$BIN" task user:create email:web@tatu.test name:web password:"$PW" >/dev/null
browser_signin "http://localhost:$PORT" web@tatu.test "$PW"
agent-browser set viewport 1280 1000 >/dev/null
agent-browser open "http://localhost:$PORT/apps/$SLUG/cron" >/dev/null
agent-browser wait --text 'Turismo · Sebrae' >/dev/null && pass "tab lists jobs" || fail "jobs not listed"
agent-browser get text body | grep -qE 'daily 03:00|todo dia 03:00' && pass "schedule in words" || fail "schedule not described"
agent-browser find text 'Turismo · Sebrae' click >/dev/null
agent-browser wait --text "127.0.0.1:$APP_PORT" >/dev/null && pass "row opens in place" || fail "row did not open"
agent-browser wait 400 >/dev/null; agent-browser screenshot "$ART/cron-tab.png" >/dev/null
# The row is a role=button, so Space toggles it like Enter.
agent-browser press Space >/dev/null; agent-browser wait 400 >/dev/null
agent-browser get text body | grep -q "127.0.0.1:$APP_PORT" && fail "Space did not close the row" || pass "Space closes the row"
agent-browser press Space >/dev/null
agent-browser wait --text "127.0.0.1:$APP_PORT" >/dev/null && pass "Space opens the row" || fail "Space did not open the row"

echo "== delete"
[[ $(api DELETE /api/cron/$OK -o /dev/null -w '%{http_code}') == 204 ]] && pass "deleted" || fail "delete"
api GET /api/apps/$SLUG/cron | tee "$ART/jobs.json" | jq -e '.jobs | length == 1' >/dev/null && pass "one job left" || fail "delete left the job"
grep -q panicked "$WORK/server.log" && fail "server panicked" || pass "no panic in the server log"
echo "ALL PASS"
