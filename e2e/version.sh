#!/usr/bin/env bash
# End-to-end for the running version: /api/version -> the Tatu row on /server
# and the footer on every signed-in page. The latest release comes from GitHub.
# Needs python3, curl, jq, pnpm, agent-browser.
# Writes e2e/artifacts/version-<timestamp>.{log,png} and -footer.png.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
PORT=15152
ART="$ROOT/e2e/artifacts/version-$(date +%Y%m%d-%H%M%S).log"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART") 2>&1

export LOCO_ENV=development
export PORT DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_ROOT_SOCKET="$WORK/root.sock"
BIN="$ROOT/target/debug/tatu-cli"

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  agent-browser close >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; tail -30 "$WORK/server.log" 2>/dev/null; exit 1; }

echo "== build"
(cd "$ROOT" && cargo build -q)
(cd "$ROOT/frontend" && pnpm build >/dev/null 2>&1)
CURRENT=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)

echo "== start server"
"$BIN" db migrate >/dev/null
PW=$(openssl rand -hex 16)
"$BIN" task user:create email:e2e@tatu.test name:e2e password:"$PW" >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "localhost:$PORT/_ping" >/dev/null && break; sleep 0.5; done
curl -sf "localhost:$PORT/_ping" >/dev/null || fail "server did not start"

echo "== api"
[[ $(curl -s -o /dev/null -w '%{http_code}' "localhost:$PORT/api/version") == 401 ]] \
  && pass "signed out -> 401" || fail "version open without sign-in"
. "$ROOT/e2e/signin.sh"
JAR="$WORK/cookies"
[[ $(signin "$JAR" "localhost:$PORT" e2e@tatu.test "$PW") == 204 ]] || fail "sign in failed"
V=$(curl -s -b "$JAR" "localhost:$PORT/api/version")
echo "$V"
[[ $(jq -r .current <<<"$V") == "$CURRENT" ]] && pass "current is Cargo.toml's $CURRENT" || fail "current: $V"
LATEST=$(jq -r '.latest // empty' <<<"$V")
GH=$(curl -s https://api.github.com/repos/candidosales/tatu/releases/latest | jq -r '.tag_name // empty' | sed 's/^v//')
newer=$(printf '%s\n%s\n' "$CURRENT" "$GH" | sort -V | tail -1)
if [[ -n $GH && $GH != "$CURRENT" && $newer == "$GH" ]]; then
  [[ $LATEST == "$GH" ]] && pass "latest $GH offered" || fail "expected latest $GH: $V"
else
  [[ -z $LATEST ]] && pass "no newer release offered (GitHub: ${GH:-unreachable})" || fail "offered $LATEST, GitHub has $GH"
fi

echo "== browser"
URL="http://localhost:$PORT"
agent-browser open "$URL/" >/dev/null
agent-browser set viewport 1280 900 >/dev/null
agent-browser eval "localStorage.setItem('lang', 'en')" >/dev/null
sleep $((31 - $(date +%s) % 30)) # the API sign-in spent this window's code
agent-browser open "$URL/login" >/dev/null
agent-browser fill 'input[type=email]' e2e@tatu.test >/dev/null
agent-browser fill 'input[type=password]' "$PW" >/dev/null
agent-browser press Enter >/dev/null
agent-browser wait 'input[name=code]' >/dev/null || fail "no code step: $(agent-browser get text body)"
agent-browser fill 'input[name=code]' "$(python3 "$ROOT/e2e/totp.py" "$(cat "$JAR.secret")")" >/dev/null
agent-browser wait --fn "location.pathname === '/'" >/dev/null || fail "browser sign in: $(agent-browser get text body)"
agent-browser wait --fn "[...document.querySelectorAll('footer button')].some((b) => b.textContent.startsWith('tatu $CURRENT'))" >/dev/null \
  && pass "footer shows tatu $CURRENT on the apps page" || fail "footer: $(agent-browser get text body)"
agent-browser screenshot "${ART%.log}-footer.png" >/dev/null
agent-browser open "$URL/server" >/dev/null
ROW="[...document.querySelectorAll('section')].find((s) => s.textContent.includes('Release notes'))"
agent-browser wait --fn "!!$ROW" >/dev/null || fail "no Tatu row: $(agent-browser get text body)"
TEXT=$(agent-browser eval "$ROW.textContent" | tr -d '"')
echo "row: $TEXT"
[[ $TEXT == *"$CURRENT"* ]] && pass "row shows $CURRENT" || fail "row: $TEXT"
if [[ -n $LATEST ]]; then
  [[ $TEXT == *"$LATEST available"*"How to upgrade"* ]] && pass "row offers $LATEST and the upgrade guide" || fail "row: $TEXT"
else
  [[ $TEXT == *"up to date"* && $TEXT != *"How to upgrade"* ]] && pass "row says up to date" || fail "row: $TEXT"
fi
agent-browser screenshot "${ART%.log}.png" >/dev/null
agent-browser open "$URL/login" >/dev/null
[[ $(agent-browser eval "document.querySelectorAll('footer').length") == 0 ]] && pass "no footer on /login" || fail "footer on /login"
echo "== done"
