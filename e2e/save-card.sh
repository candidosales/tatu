#!/usr/bin/env bash
# End-to-end: cards that save on their own (variables, domain). A headless
# browser edits the variables: the card's top row turns into "Unsaved changes"
# with the save buttons; leaving through a tab asks first and stays when
# cancelled; Discard restores the file; Save writes it and the row says so;
# Save and deploy starts a deploy and links to it. On the domain card a save
# the server rejects shows the error under the fields, and the unsaved row
# stays so the edit is not lost.
# Needs agent-browser. Writes e2e/artifacts/save-card-<timestamp>/{run.log,*.png}.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
ART="$ROOT/e2e/artifacts/save-card-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$ART"
exec > >(tee "$ART/run.log") 2>&1

export LOCO_ENV=development PORT=15163 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
BIN="$ROOT/target/debug/tatu-cli"
URL="http://localhost:$PORT"

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  agent-browser close >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT
pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; agent-browser screenshot "$ART/fail.png" >/dev/null 2>&1 || true; exit 1; }

echo "== build"
(cd "$ROOT" && cargo build -q && cd frontend && pnpm run build >/dev/null)

echo "== server"
cd "$ROOT"
"$BIN" db migrate >/dev/null
"$BIN" task app:create slug:demo repo:https://github.com/octocat/Hello-World.git branch:master >/dev/null
"$BIN" task user:create email:e2e@tatu.test name:e2e password:savecard-pass-123 >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done

. "$ROOT/e2e/signin.sh"
agent-browser set viewport 1280 900 >/dev/null
browser_signin "$URL" e2e@tatu.test savecard-pass-123
agent-browser eval "localStorage.setItem('lang', 'en')" >/dev/null

shot() { agent-browser screenshot "$ART/$1.png" >/dev/null; }
row() { agent-browser get text 'section > div:first-child'; }
path() { agent-browser eval 'location.pathname' | tr -d '"'; }
env_file() { agent-browser eval 'fetch("/api/apps/demo/env").then(r => r.text())' | tr -d '"'; }
deploys() {
  agent-browser eval 'fetch("/api/apps").then(r => r.json()).then(a => a.find(x => x.slug === "demo").deployments.length)'
}
type_env() {
  agent-browser fill textarea "$1" >/dev/null
  sleep 0.3
}

echo "== variables: idle row shows the count and the eye"
agent-browser open "$URL/apps/demo/variables" >/dev/null
agent-browser wait 'section' >/dev/null
[[ $(row) == *"0 variables"* ]] && pass "idle row shows the count" || fail "row: $(row)"
shot 1-idle

echo "== editing turns the row into the save bar"
agent-browser click 'section button[aria-label="Show"]' >/dev/null
type_env "FOO=bar"
[[ $(row) == *"Unsaved changes"* && $(row) == *"Discard"* && $(row) == *"Save and deploy"* ]] &&
  pass "row shows Unsaved changes, Discard, Save, Save and deploy" || fail "row: $(row)"
shot 2-unsaved

echo "== leaving with unsaved edits asks first"
agent-browser find role link click --name Deploys >/dev/null &
CLICK=$!
sleep 0.8
[[ $(agent-browser dialog status) == *"Leave without saving"* ]] && pass "confirm asks before leaving" ||
  fail "no confirm: $(agent-browser dialog status)"
agent-browser dialog dismiss >/dev/null
wait $CLICK || true
sleep 0.3
[[ $(path) == /apps/demo/variables && $(row) == *"Unsaved changes"* ]] &&
  pass "cancel keeps the page and the edit" || fail "path $(path), row: $(row)"

echo "== Discard restores the file"
agent-browser find role button click --name Discard >/dev/null
sleep 0.3
[[ $(row) == *"0 variables"* && -z $(env_file) ]] && pass "Discard clears the edit" || fail "row: $(row)"

echo "== Save writes the file and says so"
type_env "FOO=bar"
agent-browser find role button click --name Save --exact >/dev/null
agent-browser wait --text "Saved" >/dev/null
[[ $(env_file) == "FOO=bar" ]] && pass "file saved" || fail "env: $(env_file)"
[[ $(row) == *"Saved"* && $(row) != *"Unsaved"* ]] && pass "row says Saved" || fail "row: $(row)"
shot 3-saved

echo "== Save and deploy starts a deploy and links to it"
before=$(deploys)
type_env $'FOO=bar\nBAZ=qux'
agent-browser find role button click --name "Save and deploy" >/dev/null
agent-browser wait --text "deploy started" >/dev/null
[[ $(deploys) -gt $before ]] && pass "deploy started ($before -> $(deploys))" || fail "no new deployment"
shot 4-deploy-started
agent-browser find role link click --name "View deploy" >/dev/null
sleep 0.8
[[ $(path) == /apps/demo ]] && pass "View deploy opens the deploys tab without asking" || fail "path $(path)"

echo "== domain: a rejected save shows the error under the fields and keeps the edit"
agent-browser open "$URL/apps/demo/domain" >/dev/null
agent-browser wait 'section' >/dev/null
agent-browser fill 'input[placeholder]' demo.example.com >/dev/null
sleep 0.3
agent-browser find role button click --name Save --exact >/dev/null
agent-browser wait '[role=alert]' >/dev/null
[[ -n $(agent-browser get text '[role=alert]') ]] && pass "error under the fields: $(agent-browser get text '[role=alert]')" ||
  fail "no error"
[[ $(row) == *"Unsaved changes"* ]] && pass "edit kept after the error" || fail "row: $(row)"
shot 5-domain-error

echo "screenshots: $ART"
echo "ALL PASSED"
