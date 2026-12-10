#!/usr/bin/env bash
# End-to-end: a Compose app shows one chip per service in the header. Logs and
# terminal follow the picked chip; with none picked they open a service that is
# down, else the one on the app's port. Other tabs pick no chip.
# Needs git, docker, sqlite3, agent-browser.
# Writes e2e/artifacts/services-<timestamp>.{log,png}.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
APP_PORT=18083
SLUG=e2e-services
ART="$ROOT/e2e/artifacts/services-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART.log") 2>&1

export LOCO_ENV=development PORT=15161 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
BIN="$ROOT/target/debug/tatu-cli"
URL="http://localhost:$PORT"

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  agent-browser close >/dev/null 2>&1 || true
  docker compose -p "$SLUG" down -v >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT
pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; agent-browser screenshot "$ART-fail.png" >/dev/null 2>&1 || true; exit 1; }

# open <path>: load a page and give the log stream time to arrive
open() { agent-browser open "$URL$1" >/dev/null; sleep 4; }
picked() { agent-browser eval "[...document.querySelectorAll('a.bg-ink')].map((a) => a.textContent).join(',')" | tr -d '"'; }
logtext() { agent-browser get text .bg-term; }

echo "== build"
(cd "$ROOT" && cargo build -q && cd frontend && pnpm run build >/dev/null)

echo "== fixture: web on the app port, worker, migrate that exits 3"
git init -q -b main "$WORK/src"
cat > "$WORK/src/compose.yaml" <<EOF
services:
  web:
    image: mirror.gcr.io/library/busybox
    command: ["sh", "-c", "while true; do echo web-request; sleep 2; done"]
    ports: ["127.0.0.1:$APP_PORT:8080"]
  worker:
    image: mirror.gcr.io/library/busybox
    environment: { WHO: worker-shell }
    command: ["sh", "-c", "while true; do echo worker-tick; sleep 2; done"]
  migrate:
    image: mirror.gcr.io/library/busybox
    command: ["sh", "-c", "echo migrate-start; sleep 60; echo migrate-boom; exit 3"]
EOF
git -C "$WORK/src" add -A && git -C "$WORK/src" -c user.name=e2e -c user.email=e2e@tatu.test commit -qm v1
git clone -q --bare "$WORK/src" "$WORK/repo.git"

cd "$ROOT"
"$BIN" db migrate >/dev/null
"$BIN" task app:create slug:$SLUG repo:"$WORK/repo.git" branch:main >/dev/null
sqlite3 "$WORK/tatu.sqlite" "update apps set port = $APP_PORT where slug = '$SLUG'"
"$BIN" task user:create email:e2e@tatu.test name:e2e password:services-pass-123 >/dev/null
OUT=$("$BIN" task deploy slug:$SLUG 2>/dev/null | grep '^deployment ')
grep -q ' success ' <<<"$OUT" && pass "deploy success" || fail "deploy: $OUT"

"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done
agent-browser open "$URL/" >/dev/null
agent-browser set viewport 1280 800 >/dev/null
agent-browser eval "localStorage.setItem('lang', 'pt')" >/dev/null
. "$ROOT/e2e/signin.sh"
browser_signin "$URL" e2e@tatu.test services-pass-123

echo "== all running: logs open the service on the app port"
SVC=$(agent-browser eval "fetch('/api/apps/$SLUG/services').then((r) => r.text())")
echo "services: $SVC"
open "/apps/$SLUG/logs"
CHIPS=$(agent-browser eval "document.querySelectorAll('a[href*=\"service=\"]').length")
[[ $CHIPS == 3 ]] && pass "three chips" || fail "chips: $CHIPS"
[[ $(picked) == "web:$APP_PORT" ]] && pass "web picked, shows :$APP_PORT" || fail "picked: $(picked)"
L=$(logtext)
grep -q web-request <<<"$L" && ! grep -q worker-tick <<<"$L" && pass "only web's log" || fail "log: $L"

echo "== click worker"
agent-browser click 'a[href*="service=worker"]' >/dev/null
sleep 4
[[ $(agent-browser get url) == *"/logs?service=worker" ]] && pass "url names worker" || fail "url: $(agent-browser get url)"
L=$(logtext)
grep -q worker-tick <<<"$L" && ! grep -q web-request <<<"$L" && pass "only worker's log" || fail "log: $L"

echo "== terminal follows the chip"
agent-browser click 'nav a[href*="/terminal"]' >/dev/null
sleep 3
[[ $(picked) == worker ]] && pass "worker still picked in terminal" || fail "picked: $(picked)"
agent-browser click .xterm >/dev/null
agent-browser keyboard type 'echo "got $WHO"' >/dev/null
agent-browser press Enter >/dev/null
sleep 2
agent-browser get text .xterm-rows | grep -q 'got worker-shell' && pass "shell runs in worker" || fail "terminal: $(agent-browser get text .xterm-rows)"

echo "== other tabs pick no chip"
open "/apps/$SLUG"
[[ -z $(picked) ]] && pass "deploys tab: no chip picked" || fail "picked on deploys: $(picked)"
agent-browser click 'a[href*="service=worker"]' >/dev/null
sleep 3
[[ $(agent-browser get url) == *"/logs?service=worker" ]] && pass "chip on deploys opens its logs" || fail "url: $(agent-browser get url)"

echo "== migrate exits 3: logs open it"
for _ in $(seq 90); do [[ $(docker compose -p $SLUG ps -a --format '{{.Service}} {{.State}}' | grep migrate) == "migrate exited" ]] && break; sleep 1; done
open "/apps/$SLUG/logs"
[[ $(picked) == "migrateexit 3" ]] && pass "down service picked, shows exit 3" || fail "picked: $(picked)"
grep -q migrate-boom <<<"$(logtext)" && pass "migrate's log, stopped container" || fail "log: $(logtext)"
agent-browser screenshot "$ART.png" >/dev/null
agent-browser click 'nav a[href*="/terminal"]' >/dev/null
sleep 2
agent-browser get text body | grep -q 'Nenhum container rodando' && pass "terminal on a stopped service says so" || fail "terminal on stopped service"

echo "screenshot: $ART.png"
echo "ALL PASSED"
