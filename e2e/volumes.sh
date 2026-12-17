#!/usr/bin/env bash
# End-to-end: the volumes tab lists each volume and server folder of a Compose
# app once, with every service that mounts it, then fills in volume sizes.
# Needs git, docker, sqlite3, agent-browser.
# Writes e2e/artifacts/volumes-<timestamp>.{log,png}.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
SLUG=e2e-volumes
ART="$ROOT/e2e/artifacts/volumes-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART.log") 2>&1

export LOCO_ENV=development PORT=15162 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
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

echo "== build"
(cd "$ROOT" && cargo build -q && cd frontend && pnpm run build >/dev/null)

echo "== fixture: data shared by web and worker, ./uploads read-only in web, proxy with nothing"
git init -q -b main "$WORK/src"
mkdir "$WORK/src/uploads" && echo hi > "$WORK/src/uploads/a.txt"
cat > "$WORK/src/compose.yaml" <<EOF
services:
  web:
    image: mirror.gcr.io/library/busybox
    command: ["sh", "-c", "head -c 3000000 /dev/zero > /data/blob; sleep 3600"]
    volumes: ["data:/data", "./uploads:/srv/uploads:ro"]
  worker:
    image: mirror.gcr.io/library/busybox
    command: ["sleep", "3600"]
    volumes: ["data:/var/lib/worker"]
  proxy:
    image: mirror.gcr.io/library/busybox
    command: ["sleep", "3600"]
volumes:
  data:
EOF
git -C "$WORK/src" add -A && git -C "$WORK/src" -c user.name=e2e -c user.email=e2e@tatu.test commit -qm v1
git clone -q --bare "$WORK/src" "$WORK/repo.git"

cd "$ROOT"
"$BIN" db migrate >/dev/null
"$BIN" task app:create slug:$SLUG repo:"$WORK/repo.git" branch:main >/dev/null
"$BIN" task user:create email:e2e@tatu.test name:e2e password:volumes-pass-123 >/dev/null
OUT=$("$BIN" task deploy slug:$SLUG 2>/dev/null | grep '^deployment ')
grep -q ' success ' <<<"$OUT" && pass "deploy success" || fail "deploy: $OUT"

"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done
agent-browser open "$URL/" >/dev/null
agent-browser set viewport 1280 800 >/dev/null
agent-browser eval "localStorage.setItem('lang', 'pt')" >/dev/null
. "$ROOT/e2e/signin.sh"
browser_signin "$URL" e2e@tatu.test volumes-pass-123

echo "== api groups mounts by volume"
J=$(agent-browser eval "fetch('/api/apps/$SLUG/volumes').then((r) => r.text())" | python3 -c 'import json,sys; print(json.loads(sys.stdin.read()))')
echo "volumes: $J"
python3 - "$J" <<'PY' && pass "data: web + worker; ./uploads: web ro; proxy absent" || fail "grouping: $J"
import json, sys
v = {x["name"]: x for x in json.loads(sys.argv[1])}
assert set(v) == {"data", "./uploads"}, v.keys()
assert not v["data"]["bind"] and v["./uploads"]["bind"]
assert sorted((m["service"], m["path"]) for m in v["data"]["mounts"]) == [("web", "/data"), ("worker", "/var/lib/worker")]
assert [(m["service"], m["path"], m["read_only"]) for m in v["./uploads"]["mounts"]] == [("web", "/srv/uploads", True)]
assert v["data"]["size"] is None
PY

echo "== tab shows them, then the size"
agent-browser open "$URL/apps/$SLUG" >/dev/null
sleep 2
agent-browser click 'nav a[href$="/volumes"]' >/dev/null
for _ in $(seq 30); do agent-browser get text main 2>/dev/null | grep -q 'MB' && break; sleep 1; done
T=$(agent-browser get text body)
grep -q '/var/lib/worker' <<<"$T" && grep -q '/srv/uploads ro' <<<"$T" && pass "mount paths shown" || fail "text: $T"
grep -Eq '3(\.[0-9]+)?MB' <<<"$T" && pass "data size shown" || fail "no size: $T"
grep -q proxy <<<"$(agent-browser get text ul)" && fail "proxy listed" || pass "proxy not in the list"
agent-browser screenshot "$ART.png" >/dev/null

echo "== a service chip opens its logs"
agent-browser click 'ul a[href*="service=worker"]' >/dev/null
sleep 2
[[ $(agent-browser get url) == *"/logs?service=worker" ]] && pass "worker chip opens its logs" || fail "url: $(agent-browser get url)"

echo "screenshot: $ART.png"
echo "ALL PASSED"
