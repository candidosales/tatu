#!/usr/bin/env bash
# End-to-end: a slow load shows grey rows in the list's place, then the real
# rows land in the same spot. Slows the home page's apps list by 2 s, checks the
# skeleton shows, then that the first app starts at the same height.
# Needs agent-browser. Writes e2e/artifacts/loading-<timestamp>/{run.log,*.png}.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
ART="$ROOT/e2e/artifacts/loading-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$ART"
exec > >(tee "$ART/run.log") 2>&1

export LOCO_ENV=development PORT=15165 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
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
"$BIN" task user:create email:e2e@tatu.test name:e2e password:loading-pass-123 >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done

. "$ROOT/e2e/signin.sh"
agent-browser set viewport 1280 900 >/dev/null
browser_signin "$URL" e2e@tatu.test loading-pass-123
agent-browser eval "localStorage.setItem('lang', 'en')" >/dev/null

shot() { agent-browser screenshot "$ART/$1.png" >/dev/null; }
busy() { agent-browser eval '!!document.querySelector("[aria-busy]")'; }

echo "== slow apps list: grey rows hold the place"
agent-browser open "$URL/account" >/dev/null
agent-browser wait 'a[href="/"]' >/dev/null
# Hold /api/apps for 2 s, then follow the in-app link so the patch survives.
agent-browser eval 'const f = window.fetch.bind(window); window.fetch = (u, o) => /\/api\/apps$/.test(String(u)) ? new Promise(r => setTimeout(() => r(f(u, o)), 2000)) : f(u, o); 1' >/dev/null
agent-browser click 'a[href="/"]' >/dev/null
sleep 0.8
[[ $(busy) == true ]] && pass "skeleton shows while loading" || fail "no skeleton"
top=$(agent-browser eval 'Math.round(document.querySelector("[aria-busy]").getBoundingClientRect().top)')
shot 1-loading

echo "== data lands in the same place"
agent-browser wait --text demo >/dev/null
[[ $(busy) == false ]] && pass "skeleton gone, app listed" || fail "skeleton stuck"
now=$(agent-browser eval 'Math.round(document.querySelector("a[href=\"/apps/demo\"]").closest("section").getBoundingClientRect().top)')
[[ $top == "$now" ]] && pass "list starts where the skeleton was ($now px)" || fail "list moved $top -> $now"
shot 2-loaded

echo "screenshots: $ART"
echo "ALL PASSED"
