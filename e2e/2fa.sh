#!/usr/bin/env bash
# End-to-end: sign-in needs a code from an authenticator app. A headless browser
# enrolls on first sign-in (QR + secret), then curl checks that the password alone
# opens nothing, wrong codes count down to a lockout, a used code cannot be
# replayed and `user:totp_reset` sets a new password, ends sessions for good, revokes the MCP token and brings enrollment back.
# Needs agent-browser, jq, python3. Writes e2e/artifacts/2fa-<timestamp>/{run.log,*.png}.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
ART="$ROOT/e2e/artifacts/2fa-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$ART"
exec > >(tee "$ART/run.log") 2>&1

export LOCO_ENV=development PORT=15162 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
BIN="$ROOT/target/debug/tatu-cli"
URL="http://localhost:$PORT"
EMAIL=e2e@tatu.test PW=twofa-pass-123

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  agent-browser close >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT
pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; exit 1; }
totp() { python3 "$ROOT/e2e/totp.py" "$SECRET" "${1:-0}"; }
post() { # post <jar> <path> <json> -> status, body in $WORK/body
  curl -s -o "$WORK/body" -w '%{http_code}' -b "$1" -c "$1" -X POST "$URL$2" \
    -H 'Content-Type: application/json' -d "$3"
}
password() { post "$1" /api/session "{\"email\":\"$EMAIL\",\"password\":\"$PW\"}"; }
code() { post "$1" /api/session/totp "{\"code\":\"$2\"}"; }
apps() { curl -s -o /dev/null -w '%{http_code}' -b "$1" "$URL/api/apps"; }

echo "== build"
(cd "$ROOT" && cargo build -q && cd frontend && pnpm run build >/dev/null)

echo "== server"
cd "$ROOT"
"$BIN" db migrate >/dev/null
"$BIN" task user:create email:$EMAIL name:e2e <<< "$PW" >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done

echo "== enroll in the browser"
agent-browser open "$URL/login" >/dev/null
agent-browser set viewport 1280 1000 >/dev/null
agent-browser eval "localStorage.setItem('lang', 'pt')" >/dev/null
agent-browser open "$URL/login" >/dev/null
agent-browser fill 'input[type=email]' $EMAIL >/dev/null
agent-browser fill 'input[type=password]' $PW >/dev/null
agent-browser press Enter >/dev/null
agent-browser wait 'input[name=code]' >/dev/null
agent-browser screenshot "$ART/enroll.png" >/dev/null
agent-browser get text body | grep -q 'Guarde esta chave' && pass "key labelled for safekeeping" || fail "key not explained"
[[ $(agent-browser eval "!!document.querySelector('img[src^=\"data:image/svg+xml;base64\"]')") == true ]] \
  && pass "QR code shown" || fail "no QR code"
SECRET=$(agent-browser get text 'p.font-mono' | tr -d ' ')
[[ $SECRET =~ ^[A-Z2-7]{32}$ ]] && pass "secret shown" || fail "secret: $SECRET"
agent-browser fill 'input[name=code]' 000000 >/dev/null
agent-browser wait --text 'Código inválido' >/dev/null
agent-browser screenshot "$ART/enroll-wrong.png" >/dev/null
pass "wrong code says so"
agent-browser fill 'input[name=code]' "$(totp)" >/dev/null
agent-browser wait --fn "location.pathname === '/'" >/dev/null
agent-browser screenshot "$ART/signed-in.png" >/dev/null
pass "enrolled and signed in"

echo "== code step"
A="$WORK/a"
[[ $(password "$A") == 200 && $(jq -r .step "$WORK/body") == code ]] && pass "enrolled user gets code step" \
  || fail "password step: $(cat "$WORK/body")"
jq -e 'has("secret")' "$WORK/body" >/dev/null && fail "secret sent again" || pass "secret not sent again"
[[ $(apps "$A") == 401 ]] && pass "password alone opens nothing" || fail "password alone signed in"
[[ $(code "$WORK/none" "$(totp)") == 401 ]] && pass "code without password -> 401" || fail "code without password"
NEXT=$(totp 1)
[[ $(code "$A" "$NEXT") == 204 && $(apps "$A") == 200 ]] && pass "code signs in" || fail "code: $(cat "$WORK/body")"
B="$WORK/b"
password "$B" >/dev/null
[[ $(code "$B" "$NEXT") == 400 ]] && pass "used code rejected" || fail "used code accepted"

echo "== lockout"
C="$WORK/c"
password "$C" >/dev/null
for i in 1 2 3 4; do
  [[ $(code "$C" 000000) == 400 && $(jq -r .description "$WORK/body") == bad_code ]] || fail "wrong code $i: $(cat "$WORK/body")"
done
pass "4 wrong codes -> 400 bad_code"
[[ $(code "$C" 000000) == 401 && $(jq -r .description "$WORK/body") == too_many_tries ]] \
  && pass "5th wrong code -> 401 too_many_tries" || fail "no lockout: $(cat "$WORK/body")"
[[ $(code "$C" "$(totp 1)") == 401 ]] && pass "right code after lockout -> 401" || fail "lockout ignored"

echo "== reset"
KEY=$(curl -s -b "$A" "$URL/api/session" | jq -r .api_key)
mcp() { curl -s -o /dev/null -w '%{http_code}' -X POST "$URL/mcp" -H "Authorization: Bearer $1" \
  -H 'Content-Type: application/json' -H 'Accept: application/json, text/event-stream' -d '{}'; }
[[ $(mcp "$KEY") != 401 ]] && pass "MCP token works before reset" || fail "MCP token rejected before reset"
"$BIN" task user:totp_reset email:$EMAIL </dev/null >/dev/null 2>&1 && fail "reset without a new password" || pass "reset needs a new password"
OLD_PW=$PW PW=twofa-pass-456
"$BIN" task user:totp_reset email:$EMAIL <<< "$PW" >/dev/null
[[ $(apps "$A") == 401 ]] && pass "reset ends sessions" || fail "session survived reset"
[[ $(mcp "$KEY") == 401 ]] && pass "reset revokes MCP token" || fail "MCP token survived reset"
[[ $(post "$WORK/old" /api/session "{\"email\":\"$EMAIL\",\"password\":\"$OLD_PW\"}") == 401 ]] \
  && pass "old password cannot enroll" || fail "old password after reset: $(cat "$WORK/body")"
D="$WORK/d"
[[ $(password "$D") == 200 && $(jq -r .step "$WORK/body") == enroll ]] && pass "reset brings enrollment back" \
  || fail "after reset: $(cat "$WORK/body")"
SECRET=$(jq -r .secret "$WORK/body")
[[ $(code "$D" "$(totp)") == 204 && $(apps "$D") == 200 ]] && pass "re-enrolled" || fail "re-enroll: $(cat "$WORK/body")"
[[ $(apps "$A") == 401 ]] && pass "old session stays dead after re-enrollment" || fail "old session came back"

echo "screenshots: $ART"
echo "ALL PASSED"
