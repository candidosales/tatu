#!/usr/bin/env bash
# End-to-end: the ⌘K command palette. A headless browser signs in, opens the
# palette from the apps list, drills into an app with → and deploys it; on an
# app page the palette starts inside that app and ⌫ goes back to everything;
# a failing action (a domain for an app with no port) keeps the palette open
# with the error; ⌘/Ctrl+Shift+L asks for an app and opens its logs; the sign-in
# screen ignores the shortcut.
# Needs agent-browser. Writes e2e/artifacts/palette-<timestamp>/{run.log,*.png}.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
ART="$ROOT/e2e/artifacts/palette-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$ART"
exec > >(tee "$ART/run.log") 2>&1

export LOCO_ENV=development PORT=15162 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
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
"$BIN" task user:create email:e2e@tatu.test name:e2e password:palette-pass-123 >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done

. "$ROOT/e2e/signin.sh"
agent-browser set viewport 1280 900 >/dev/null
browser_signin "$URL" e2e@tatu.test palette-pass-123
agent-browser eval "localStorage.setItem('lang', 'en')" >/dev/null

# tinykeys' $mod: ⌘ on macOS, Ctrl elsewhere.
MOD=$([[ $(uname) == Darwin ]] && echo Meta || echo Control)
palette() { agent-browser press "$MOD+k" >/dev/null; sleep 0.4; }
key() { agent-browser press "$1" >/dev/null; sleep 0.3; }
typ() { agent-browser keyboard type "$1" >/dev/null; sleep 0.3; }
shot() { agent-browser screenshot "$ART/$1.png" >/dev/null; }
is_open() { agent-browser eval 'document.querySelector("dialog").open'; }
shows() { agent-browser get text dialog | grep -qF "$1"; }
path() { agent-browser eval 'location.pathname' | tr -d '"'; }
deploys() {
  agent-browser eval 'fetch("/api/apps").then(r => r.json()).then(a => a.find(x => x.slug === "demo").deployments.length)'
}

echo "== apps list: find the app, → into it, deploy"
agent-browser open "$URL/" >/dev/null
sleep 1
palette
[[ $(is_open) == true ]] && pass "$MOD+K opens the palette" || fail "palette did not open"
shows "Deploy…" && shows "Server" && pass "root lists apps and actions" || fail "root list"
shot 1-root
typ dem
[[ $(agent-browser get text '#palette-list') == *demo* ]] && pass "typing filters to the app" || fail "demo not listed"
key ArrowRight
shows "Deploy now" && shows "Delete app…" && pass "→ opens the app's actions" || fail "no app actions"
shot 2-app-actions
before=$(deploys)
typ "deploy"
key Enter
sleep 1.5
[[ $(path) == /apps/demo ]] && pass "lands on the app" || fail "path $(path)"
[[ $(deploys) -gt $before ]] && pass "deploy started ($before -> $(deploys))" || fail "no new deployment"
[[ $(is_open) == false ]] && pass "palette closes after the action" || fail "palette still open"
shot 3-deployed

echo "== app page: starts inside the app"
palette
shows "Deploy now" && pass "opens scoped to demo" || fail "not scoped"
shot 4-scoped
key Backspace
shows "Server" && pass "⌫ goes back to everything" || fail "⌫ did not go back"
key Escape
[[ $(is_open) == false ]] && pass "Esc closes" || fail "Esc did not close"

echo "== a failing action keeps the palette open with the error"
palette
typ domain
key Enter
typ demo.example.com
shot 5-domain
key Enter
sleep 1
[[ $(is_open) == true ]] && shows "port" && pass "error shown in the palette" || fail "error not shown"
shot 6-domain-error
key Escape

echo "== Ctrl+Shift+L from the apps list asks for the app"
agent-browser open "$URL/" >/dev/null
sleep 1
key "$MOD+Shift+l"
shows "Logs" && [[ $(is_open) == true ]] && pass "shortcut opens the app picker" || fail "no picker"
key Enter
sleep 1
[[ $(path) == /apps/demo/logs ]] && pass "opens demo's logs" || fail "path $(path)"

echo "== sign-in screen ignores the shortcut"
agent-browser cookies clear >/dev/null
agent-browser open "$URL/login" >/dev/null
sleep 1
palette
[[ $(is_open) == false ]] && pass "no palette on /login" || fail "palette opened on /login"

echo "screenshots: $ART"
echo "ALL PASSED"
