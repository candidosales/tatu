#!/usr/bin/env bash
# End-to-end: actions that can't be undone ask in a dialog. Replacing an app's
# deploy key opens the dialog with focus on Cancel; Esc and Enter both cancel
# and the key stays; clicking the red button replaces it. The same dialog
# guards rotating the webhook secret, disconnecting GitLab and removing an SSH key.
# Needs agent-browser. Writes e2e/artifacts/ask-<timestamp>/{run.log,*.png}.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
ART="$ROOT/e2e/artifacts/ask-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$ART"
exec > >(tee "$ART/run.log") 2>&1

export LOCO_ENV=development PORT=15164 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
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
"$BIN" task user:create email:e2e@tatu.test name:e2e password:ask-pass-123 >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done

. "$ROOT/e2e/signin.sh"
agent-browser set viewport 1280 900 >/dev/null
browser_signin "$URL" e2e@tatu.test ask-pass-123
agent-browser eval "localStorage.setItem('lang', 'en')" >/dev/null

shot() { agent-browser screenshot "$ART/$1.png" >/dev/null; }
pub() { agent-browser eval 'fetch("/api/apps/demo/key").then(r => r.json()).then(k => k.public_key)' | tr -d '"'; }
is_open() { agent-browser eval 'document.querySelector("dialog[aria-labelledby=ask-title]").open'; }
focused() { agent-browser eval 'document.activeElement.textContent' | tr -d '"'; }

echo "== a key to replace"
agent-browser open "$URL/apps/demo/github" >/dev/null
agent-browser wait --text "Replace key" >/dev/null
key=$(pub)
[[ -n $key ]] && pass "app has a deploy key" || fail "no key"

echo "== Replace key asks in a dialog, focus on Cancel"
agent-browser find role button click --name "Replace key" >/dev/null
sleep 0.4
[[ $(is_open) == true ]] && pass "dialog open" || fail "dialog closed"
agent-browser get text '#ask-title' | grep -qF "Replace the deploy key?" && pass "title asks the question" || fail "title"
[[ $(focused) == Cancel ]] && pass "focus starts on Cancel" || fail "focus on $(focused)"
shot 1-dialog

echo "== Esc cancels; Enter on Cancel cancels"
agent-browser press Escape >/dev/null
sleep 0.3
[[ $(is_open) == false && $(pub) == "$key" ]] && pass "Esc closes, key unchanged" || fail "Esc"
agent-browser find role button click --name "Replace key" >/dev/null
sleep 0.4
agent-browser press Enter >/dev/null
sleep 0.4
[[ $(is_open) == false && $(pub) == "$key" ]] && pass "Enter (on Cancel) keeps the key" || fail "Enter replaced the key"

echo "== confirming replaces the key"
agent-browser find role button click --name "Replace key" >/dev/null
sleep 0.4
agent-browser click 'dialog[aria-labelledby=ask-title] button:last-child' >/dev/null
sleep 1
[[ $(is_open) == false && $(pub) != "$key" ]] && pass "key replaced" || fail "key not replaced"
shot 2-replaced

echo "screenshots: $ART"
echo "ALL PASSED"
