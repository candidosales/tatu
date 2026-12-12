#!/usr/bin/env bash
# End-to-end: email alerts. An app's container stops -> mail through Resend;
# it starts again -> "resolved" mail; a pushed deploy fails -> mail through
# Cloudflare; the panel API changes the recipient, sends a test, and turns a
# rule off. A stub stands in for both APIs. Needs git, docker, curl, jq,
# openssl, python3. Writes e2e/artifacts/alerts-<timestamp>/ with the run log
# and mails.jsonl, every request the stub received, plus each mail rendered
# as <subject>.html and .txt.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
PORT=15152
APP_PORT=18082
MAIL_PORT=18983
SLUG=e2e-alerts
ART="$ROOT/e2e/artifacts/alerts-$(date +%Y%m%d-%H%M%S)"
MAILS="$ART/mails.jsonl"
mkdir -p "$ART"
exec > >(tee "$ART/run.log") 2>&1

export LOCO_ENV=development
export PORT DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
export TATU_ALERT_TO=dev@tatu.test TATU_ALERT_FROM=tatu@tatu.test TATU_MAIL_KEY=e2e-key TATU_ALERT_EVERY=1
BIN="$ROOT/target/debug/tatu-cli"

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  [[ -n "${STUB_PID:-}" ]] && kill "$STUB_PID" 2>/dev/null || true
  docker compose -p "$SLUG" --project-directory "$WORK/apps/$SLUG" down --rmi local -v >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; cat "$WORK/server.log" 2>/dev/null | tail -30; exit 1; }
# mail_with <jq filter>: waits up to 30 s for a received mail matching the filter
mail_with() {
  for _ in $(seq 30); do
    [[ -f $MAILS ]] && jq -e "select($1)" "$MAILS" >/dev/null 2>&1 && return 0
    sleep 1
  done
  return 1
}
serve() { # serve <provider>
  [[ -n "${SERVER_PID:-}" ]] && { kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null || true; }
  TATU_MAIL_PROVIDER=$1 "$BIN" start >>"$WORK/server.log" 2>&1 &
  SERVER_PID=$!
  for _ in $(seq 30); do curl -sf "localhost:$PORT/_ping" >/dev/null && return 0; sleep 0.5; done
  fail "server did not start"
}

echo "== build"
(cd "$ROOT" && cargo build -q)

echo "== fixture app"
git init -q -b main "$WORK/src"
git init -q --bare -b main "$WORK/repo.git"
printf 'FROM mirror.gcr.io/library/nginx:alpine\nCOPY index.html /usr/share/nginx/html/index.html\n' > "$WORK/src/Dockerfile"
printf 'services:\n  web:\n    build: .\n    ports: ["127.0.0.1:%s:80"]\n' "$APP_PORT" > "$WORK/src/compose.yaml"
echo v1 > "$WORK/src/index.html"
git -C "$WORK/src" add -A && git -C "$WORK/src" -c user.name=e2e -c user.email=e2e@tatu.test commit -qm v1
git -C "$WORK/src" push -q "$WORK/repo.git" main
"$BIN" db migrate >/dev/null
SECRET=$("$BIN" task app:create slug:$SLUG repo:"$WORK/repo.git" branch:main | sed -n 's/^secret: //p')
"$BIN" task deploy slug:$SLUG 2>/dev/null | grep -q ' success ' && pass "v1 deployed" || fail "v1 deploy"

echo "== stub + server (resend)"
python3 "$ROOT/e2e/mail_stub.py" "$MAIL_PORT" "$MAILS" &
STUB_PID=$!
export TATU_MAIL_API="http://127.0.0.1:$MAIL_PORT"
TATU_MAIL_API="$TATU_MAIL_API/emails" serve resend
sleep 3
mail_with ".body.subject == \"$SLUG is down\"" && fail "alert while the app runs" || pass "no app alert while it runs"

echo "== app stops -> alert"
docker compose -p "$SLUG" stop >/dev/null 2>&1
mail_with ".body.subject == \"$SLUG is down\"" && pass "stop alert mailed" || fail "no stop alert"
jq -e "select(.body.subject == \"$SLUG is down\") | .path == \"/emails\" and .auth == \"Bearer e2e-key\" and .body.to == \"dev@tatu.test\" and .body.from == \"Tatu <tatu@tatu.test>\" and (.body.text | contains(\"web · exited\")) and (.body.html | contains(\"Open logs\"))" "$MAILS" >/dev/null \
  && pass "resend request: path, key, to, from, text" || fail "bad resend request: $(cat "$MAILS")"

echo "== app starts -> resolved"
docker compose -p "$SLUG" start >/dev/null 2>&1
mail_with ".body.subject == \"Resolved: $SLUG is back\"" && pass "resolved mailed" || fail "no resolved mail"
[[ $(jq -s "map(select(.body.subject == \"$SLUG is down\")) | length" "$MAILS") == 1 ]] \
  && pass "stop alert sent once" || fail "stop alert repeated"

echo "== failed deploy -> alert (cloudflare)"
TATU_MAIL_PROVIDER=cloudflare TATU_CF_ACCOUNT=acc-e2e serve cloudflare
echo 'RUN exit 1' >> "$WORK/src/Dockerfile"
git -C "$WORK/src" -c user.name=e2e -c user.email=e2e@tatu.test commit -qam broken
git -C "$WORK/src" push -q "$WORK/repo.git" main
BODY='{"ref":"refs/heads/main"}'
SIG=$(printf '%s' "$BODY" | openssl dgst -sha256 -hmac "$SECRET" | awk '{print $NF}')
curl -sf -o /dev/null -X POST "localhost:$PORT/hooks/$SLUG" -H "X-GitHub-Event: push" \
  -H "X-Hub-Signature-256: sha256=$SIG" -H 'Content-Type: application/json' --data-binary "$BODY" \
  && pass "push accepted" || fail "push rejected"
for _ in $(seq 4); do mail_with ".body.subject == \"Deploy failed: $SLUG\"" && break; done
jq -e "select(.body.subject == \"Deploy failed: $SLUG\") | .path == \"/accounts/acc-e2e/email/sending/send\" and .auth == \"Bearer e2e-key\"" "$MAILS" >/dev/null \
  && pass "deploy failure mailed through cloudflare" || fail "no cloudflare deploy mail: $(cat "$MAILS")"

echo "== panel API"
PW=e2e-alerts-pass-123
"$BIN" task user:create email:e2e@tatu.test name:e2e password:"$PW" >/dev/null
JAR="$WORK/cookies"
. "$ROOT/e2e/signin.sh"
[[ $(signin "$JAR" "localhost:$PORT" e2e@tatu.test "$PW") == 204 ]] && pass "signed in" || fail "sign in"
api() { curl -s -b "$JAR" -c "$JAR" -X "$1" "localhost:$PORT$2" -H 'Content-Type: application/json' "${@:3}"; }
api GET /api/alerts > "$ART/alerts-before.json"
jq -e '.recipient == "dev@tatu.test" and .provider == "cloudflare" and .key_hint == "-key" and (.rules | length) == 7' "$ART/alerts-before.json" >/dev/null \
  && pass "GET shows env settings" || fail "bad GET: $(cat "$ART/alerts-before.json")"
grep -q e2e-key "$ART/alerts-before.json" && fail "API key leaked" || pass "API key not in response"
api PUT /api/alerts -d '{"recipient":"nope"}' | grep -q alerts.bad_email && pass "bad email refused" || fail "bad email accepted"
api PUT /api/alerts -d '{"recipient":"ops@tatu.test","off":["apps"]}' > "$ART/alerts-after.json"
jq -e '.recipient == "ops@tatu.test" and .key_hint == "-key" and (.rules[] | select(.key == "apps") | .on == false)' "$ART/alerts-after.json" >/dev/null \
  && pass "PUT saves recipient, keeps key, turns apps off" || fail "bad PUT: $(cat "$ART/alerts-after.json")"
[[ $(api POST /api/alerts/test -o /dev/null -w '%{http_code}') == 204 ]] && pass "test endpoint 204" || fail "test endpoint"
mail_with '.body.subject == "Tatu alerts reach this inbox" and .body.to == "ops@tatu.test"' && pass "test mail to new recipient" || fail "no test mail"
docker compose -p "$SLUG" stop >/dev/null 2>&1
sleep 8
[[ $(jq -s "map(select(.body.subject == \"$SLUG is down\")) | length" "$MAILS") == 1 ]] \
  && pass "apps rule off: no mail on stop" || fail "mailed with apps off"
jq -e '.rules[] | select(.key == "apps") | .firing == ["'$SLUG'"]' <(api GET /api/alerts) >/dev/null \
  && pass "panel still shows the app down" || fail "panel misses the app"

jq -c '.body' "$MAILS" | while read -r m; do
  f="$ART/$(jq -j .subject <<<"$m" | tr -c 'A-Za-z0-9-' '_')"
  jq -r .html <<<"$m" >"$f.html"; jq -r .text <<<"$m" >"$f.txt"
done
[[ -s "$ART/e2e-alerts_is_down.html" ]] && pass "mails rendered to $ART" || fail "no rendered mails"

echo "ALL PASSED"
