#!/usr/bin/env bash
# End-to-end: alerts. An app's container stops -> mail through Resend, a
# Slack message and a signed webhook; it starts again -> "resolved" on all
# three; a pushed deploy fails -> mail through Cloudflare; the panel API
# changes the recipient, swaps the webhook URL (new secret, shown once),
# reports a refusing channel, sends a test, and turns a rule off. In the
# browser, Cloudflare shows token steps until a key is saved and explains a
# rejected token. A stub
# stands in for every API. Needs git, docker, curl, jq, openssl, python3.
# Writes e2e/artifacts/alerts-<timestamp>/ with the run log and mails.jsonl,
# every request the stub received, plus each mail rendered as <subject>.html
# and .txt, each Slack message as .slack.json, each webhook as .webhook.json,
# cf-steps.png / cf-denied.png, and inbox.png: the mails as a phone inbox lists them.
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
export TATU_SLACK_URL="http://127.0.0.1:$MAIL_PORT/slack" TATU_WEBHOOK_URL="http://127.0.0.1:$MAIL_PORT/hook" TATU_WEBHOOK_SECRET=e2e-whsec
BIN="$ROOT/target/debug/tatu-cli"

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  [[ -n "${STUB_PID:-}" ]] && kill "$STUB_PID" 2>/dev/null || true
  agent-browser close >/dev/null 2>&1 || true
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
# the gray inbox line, from a mail's html
PRE='capture("overflow:hidden\">(?<p>[^<]*)</div>").p | gsub("&quot;"; "\"") | gsub("&lt;"; "<") | gsub("&gt;"; ">") | gsub("&amp;"; "&")'
# signed <path> <event> <secret>: the newest webhook with that event carries a valid signature
signed() {
  local m; m=$(jq -c "select(.path == \"$1\" and .event == \"$2\")" "$MAILS" | tail -1)
  [[ -n $m ]] || return 1
  [[ "sha256=$(jq -j .raw <<<"$m" | openssl dgst -sha256 -hmac "$3" | awk '{print $NF}')" == "$(jq -r .sig <<<"$m")" ]]
}
serve() { # serve <provider>
  [[ -n "${SERVER_PID:-}" ]] && { kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null || true; }
  TATU_MAIL_PROVIDER=$1 "$BIN" start >>"$WORK/server.log" 2>&1 &
  SERVER_PID=$!
  for _ in $(seq 30); do curl -sf "localhost:$PORT/_ping" >/dev/null && return 0; sleep 0.5; done
  fail "server did not start"
}

echo "== build"
cd "$ROOT" && cargo build -q && (cd frontend && pnpm run build >/dev/null)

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
mail_with ".body.subject == \"🔴 $SLUG down\"" && fail "alert while the app runs" || pass "no app alert while it runs"

echo "== app stops -> alert"
docker compose -p "$SLUG" stop >/dev/null 2>&1
mail_with ".body.subject == \"🔴 $SLUG down\"" && pass "stop alert mailed" || fail "no stop alert"
jq -e "select(.body.subject == \"🔴 $SLUG down\") | .path == \"/emails\" and .auth == \"Bearer e2e-key\" and .body.to == \"dev@tatu.test\" and .body.from == \"Tatu <tatu@tatu.test>\" and (.body.text | contains(\"web · exited\")) and (.body.html | contains(\"Open logs\"))" "$MAILS" >/dev/null \
  && pass "resend request: path, key, to, from, text" || fail "bad resend request: $(cat "$MAILS")"
jq -e "select(.body.subject == \"🔴 $SLUG down\") | .body.html | $PRE | startswith(\"web · exited\")" "$MAILS" >/dev/null \
  && pass "down preheader starts with the service, not the slug or time" || fail "bad down preheader"
mail_with ".path == \"/slack\" and .body.text == \"🔴 $SLUG down\" and .body.attachments[0].color == \"#c25b45\"" \
  && pass "slack message: text, red bar" || fail "no slack message"
mail_with ".path == \"/hook\" and .body.event == \"down\" and .body.rule == \"apps\" and .body.key == \"app $SLUG\" and .body.title == \"$SLUG down\"" \
  && pass "webhook: event, rule, key" || fail "no webhook: $(jq -c "select(.path == \"/hook\") | .body.key" "$MAILS")"
signed /hook down e2e-whsec && pass "webhook signature verifies" || fail "bad webhook signature"
signed /hook down wrong-secret && fail "signature verifies with any secret" || pass "wrong secret fails"

echo "== app starts -> resolved"
docker compose -p "$SLUG" start >/dev/null 2>&1
mail_with "(.body.subject // \"\" | startswith(\"✅ $SLUG back · \") and endswith(\" min\"))" && pass "resolved mailed, duration in the subject" || fail "no resolved mail"
jq -e "select(.body.subject // \"\" | startswith(\"✅ $SLUG back\")) | .body.html | $PRE | startswith(\"down \") and contains(\" UTC · \")" "$MAILS" >/dev/null \
  && pass "resolved preheader: down from–to" || fail "bad resolved preheader"
[[ $(jq -s "map(select(.body.subject == \"🔴 $SLUG down\")) | length" "$MAILS") == 1 ]] \
  && pass "stop alert sent once" || fail "stop alert repeated"
mail_with ".path == \"/hook\" and .body.event == \"resolved\" and .body.key == \"app $SLUG\" and .body.ok" \
  && pass "webhook resolved with the same key" || fail "no resolved webhook"
mail_with ".path == \"/slack\" and (.body.text | startswith(\"✅ $SLUG back · \")) and .body.attachments[0].color == \"#6b9a5b\"" \
  && pass "slack resolved, green bar" || fail "no resolved slack"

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
for _ in $(seq 4); do mail_with ".body.subject == \"❌ $SLUG deploy failed\"" && break; done
jq -e "select(.body.subject == \"❌ $SLUG deploy failed\") | .path == \"/accounts/acc-e2e/email/sending/send\" and .auth == \"Bearer e2e-key\"" "$MAILS" >/dev/null \
  && pass "deploy failure mailed through cloudflare" || fail "no cloudflare deploy mail: $(cat "$MAILS")"
jq -e "select(.body.subject == \"❌ $SLUG deploy failed\") | .body.html | $PRE | startswith(\"#\") and (ascii_downcase | contains(\"error\"))" "$MAILS" >/dev/null \
  && pass "deploy preheader is the error line, not the rollback" || fail "bad deploy preheader: $(jq -r "select(.body.subject == \"❌ $SLUG deploy failed\") | .body.html | $PRE" "$MAILS")"
mail_with ".path == \"/hook\" and .body.event == \"deploy_failed\" and .body.key == \"deploy $SLUG\"" \
  && pass "deploy failure on the webhook" || fail "no deploy webhook"

echo "== panel API"
PW=e2e-alerts-pass-123
"$BIN" task user:create email:e2e@tatu.test name:e2e password:"$PW" >/dev/null
JAR="$WORK/cookies"
. "$ROOT/e2e/signin.sh"
[[ $(signin "$JAR" "localhost:$PORT" e2e@tatu.test "$PW") == 204 ]] && pass "signed in" || fail "sign in"
api() { curl -s -b "$JAR" -c "$JAR" -X "$1" "localhost:$PORT$2" -H 'Content-Type: application/json' "${@:3}"; }
api GET /api/alerts > "$ART/alerts-before.json"
jq -e '.recipient == "dev@tatu.test" and .provider == "cloudflare" and .key_hint == "-key" and (.rules | length) == 8' "$ART/alerts-before.json" >/dev/null \
  && pass "GET shows env settings" || fail "bad GET: $(cat "$ART/alerts-before.json")"
grep -q e2e-key "$ART/alerts-before.json" && fail "API key leaked" || pass "API key not in response"
jq -e '.slack_hint == "lack" and (.webhook_url | endswith("/hook")) and (has("webhook_secret") | not)' "$ART/alerts-before.json" >/dev/null \
  && pass "GET shows slack hint and webhook URL" || fail "bad channels in GET"
grep -q -e e2e-whsec -e hooks/slack "$ART/alerts-before.json" && fail "secret or slack URL leaked" || pass "secret and slack URL not in response"
api PUT /api/alerts -d '{"webhook_url":"ftp://x"}' | grep -q alerts.bad_url && pass "bad URL refused" || fail "bad URL accepted"
api PUT /api/alerts -d "{\"webhook_url\":\"http://127.0.0.1:$MAIL_PORT/hook2\"}" > "$ART/alerts-webhook.json"
NEW_SECRET=$(jq -r '.webhook_secret // empty' "$ART/alerts-webhook.json")
[[ $NEW_SECRET == whsec_* ]] && pass "new webhook URL gets a new secret" || fail "no new secret: $(cat "$ART/alerts-webhook.json")"
api GET /api/alerts | grep -q "$NEW_SECRET" && fail "secret shown twice" || pass "secret shown once"
api PUT /api/alerts -d "{\"slack_url\":\"http://127.0.0.1:$MAIL_PORT/missing\"}" >/dev/null
api POST /api/alerts/test > "$ART/test-refused.json"
grep -q 'slack: 404' "$ART/test-refused.json" && pass "refusing channel named in test reply" || fail "bad test reply: $(cat "$ART/test-refused.json")"
signed /hook2 test "$NEW_SECRET" && pass "other channels still sent, signed with the new secret" || fail "webhook test missing"
api PUT /api/alerts -d '{"slack_url":""}' | jq -e '.slack_hint == null' >/dev/null && pass "blank slack URL removes it" || fail "slack not removed"
api PUT /api/alerts -d '{"recipient":"nope"}' | grep -q alerts.bad_email && pass "bad email refused" || fail "bad email accepted"
api PUT /api/alerts -d '{"recipient":"ops@tatu.test","off":["apps"]}' > "$ART/alerts-after.json"
jq -e '.recipient == "ops@tatu.test" and .key_hint == "-key" and (.rules[] | select(.key == "apps") | .on == false)' "$ART/alerts-after.json" >/dev/null \
  && pass "PUT saves recipient, keeps key, turns apps off" || fail "bad PUT: $(cat "$ART/alerts-after.json")"
[[ $(api POST /api/alerts/test -o /dev/null -w '%{http_code}') == 204 ]] && pass "test endpoint 204" || fail "test endpoint"
mail_with '.body.subject == "📬 Tatu alerts reach this inbox" and .body.to == "ops@tatu.test"' && pass "test mail to new recipient" || fail "no test mail"
docker compose -p "$SLUG" stop >/dev/null 2>&1
sleep 8
[[ $(jq -s "map(select(.body.subject == \"🔴 $SLUG down\")) | length" "$MAILS") == 1 ]] \
  && pass "apps rule off: no mail on stop" || fail "mailed with apps off"
jq -e '.rules[] | select(.key == "apps") | .firing == ["'$SLUG'"]' <(api GET /api/alerts) >/dev/null \
  && pass "panel still shows the app down" || fail "panel misses the app"

echo "== browser: cloudflare token"
"$BIN" task user:create email:web@tatu.test name:web password:"$PW" >/dev/null
browser_signin "http://localhost:$PORT" web@tatu.test "$PW"
agent-browser set viewport 1280 1000 >/dev/null
agent-browser open "http://localhost:$PORT/server/alerts" >/dev/null
agent-browser wait --text 'Cloudflare' >/dev/null
agent-browser get text body | grep -q 'Start from scratch' && fail "steps shown with a saved key" || pass "no steps once a key is saved"
api PUT /api/alerts -d '{"provider":"resend"}' >/dev/null
agent-browser reload >/dev/null
agent-browser find role radio click --name Cloudflare >/dev/null
agent-browser wait --text 'Start from scratch' >/dev/null && pass "picking Cloudflare shows token steps" || fail "no steps"
[[ $(agent-browser get attr 'ol a' href) == *"dash.cloudflare.com/?to=/:account/api-tokens/create"* ]] \
  && pass "step links to token creation" || fail "bad token link"
agent-browser screenshot "$ART/cf-steps.png" >/dev/null
api PUT /api/alerts -d '{"provider":"cloudflare","api_key":"denied-key"}' >/dev/null
agent-browser reload >/dev/null
agent-browser find role button click --name 'Send test' >/dev/null
agent-browser wait --text 'Cloudflare rejected the token' >/dev/null && pass "401 explained" || fail "401 not explained"
agent-browser get text body | grep -q 'Email Sending · Edit' && pass "names the missing permission" || fail "permission not named"
agent-browser get text body | grep -q 'Authentication error' && fail "raw 401 body shown" || pass "raw 401 body hidden"
agent-browser screenshot "$ART/cf-denied.png" >/dev/null

# An emptied limit field goes back to the saved value instead of sending 0.
CPU='input[aria-label=CPU]'
cpu=$(agent-browser get value "$CPU")
agent-browser fill "$CPU" '' >/dev/null; agent-browser press Tab >/dev/null; agent-browser wait 500 >/dev/null
[[ $(agent-browser get value "$CPU") == "$cpu" ]] && pass "emptied CPU limit shows $cpu again" || fail "emptied CPU limit left empty"

name() { tr -c 'A-Za-z0-9-' '_'; }
jq -c 'select(.body.html) | .body' "$MAILS" | while read -r m; do
  f="$ART/$(jq -j .subject <<<"$m" | name)"
  jq -r .html <<<"$m" >"$f.html"; jq -r .text <<<"$m" >"$f.txt"
done
jq -c 'select(.path == "/slack") | .body' "$MAILS" | while read -r m; do
  jq . <<<"$m" >"$ART/$(jq -j .text <<<"$m" | name).slack.json"
done
jq -c 'select(.event) | .body' "$MAILS" | while read -r m; do
  jq . <<<"$m" >"$ART/$(jq -j '.event + "-" + .key' <<<"$m" | name).webhook.json"
done
ls "$ART"/*e2e-alerts_down.html >/dev/null 2>&1 && pass "mails rendered to $ART" || fail "no rendered mails"
python3 "$ROOT/e2e/inbox.py" "$MAILS" "$ART/inbox.html"
agent-browser set viewport 420 900 >/dev/null
agent-browser open "file://$ART/inbox.html" >/dev/null
agent-browser screenshot --full "$ART/inbox.png" >/dev/null && pass "inbox view: $ART/inbox.png" || fail "no inbox screenshot"

echo "ALL PASSED"
