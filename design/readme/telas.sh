#!/usr/bin/env bash
# README screenshots: the sign-in page (docs/login.webp) and the apps screen
# (docs/apps.webp). The apps are fictional: /api/apps and /api/server are
# mocked in the browser.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
WORK=$(mktemp -d)
export LOCO_ENV=development PORT=15162 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
BIN="$ROOT/target/debug/tatu-cli"; URL="http://localhost:$PORT"
trap '[[ -n "${PID:-}" ]] && kill $PID; agent-browser close >/dev/null 2>&1 || true; rm -rf "$WORK"' EXIT
python3 "$ROOT/design/readme/apps-ficticios.py"
cd "$ROOT"
"$BIN" db migrate >/dev/null
"$BIN" task user:create email:readme@tatu.test name:readme password:readme-pass-123 >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 & PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done
agent-browser set viewport 1280 1000 >/dev/null
agent-browser open "$URL/" >/dev/null
sleep 2
agent-browser screenshot /tmp/readme-login.png >/dev/null
cwebp -quiet -q 85 /tmp/readme-login.png -o "$ROOT/docs/login.webp"
. "$ROOT/e2e/signin.sh"
browser_signin "$URL" readme@tatu.test readme-pass-123
agent-browser network route "$URL/api/apps" --body "$(cat /tmp/readme-apps.json)" >/dev/null
agent-browser network route "$URL/api/server" --body "$(cat /tmp/readme-checks.json)" >/dev/null
agent-browser set viewport 1280 820 >/dev/null
agent-browser open "$URL/" >/dev/null
sleep 2
agent-browser screenshot /tmp/readme-apps.png >/dev/null
python3 -c "from PIL import Image; Image.open('/tmp/readme-apps.png').crop((240,20,1040,815)).save('/tmp/readme-apps-crop.png')"
cwebp -quiet -q 85 /tmp/readme-apps-crop.png -o "$ROOT/docs/apps.webp"
