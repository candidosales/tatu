#!/usr/bin/env bash
# End-to-end: a deploy that fails keeps (or brings back) the last working version.
# Covers a broken build that could not rebuild the old version either (the
# rollback starts its pinned image), a container that exits on start and a
# crash loop (their output lands in the deploy log), a one-shot service that
# exits 0 (old images get pruned), and Tatu dying mid-deploy.
# Needs git, docker, caddy, curl, jq, openssl, python3, sqlite3.
# Writes e2e/artifacts/rollback-<timestamp>.log.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
APP_PORT=18081
PORT=15170
SLUG=e2e-rollback
ART="$ROOT/e2e/artifacts/rollback-$(date +%Y%m%d-%H%M%S).log"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART") 2>&1

export LOCO_ENV=development
export PORT TATU_CADDY_GLOBAL="http_port 18883"
export DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile"
BIN="$ROOT/target/debug/tatu-cli"

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  [[ -n "${CADDY_PID:-}" ]] && kill "$CADDY_PID" 2>/dev/null || true
  docker compose -p "$SLUG" --project-directory "$WORK/apps/$SLUG" down --rmi local -v >/dev/null 2>&1 || true
  docker rmi $BASE $(pins) >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; for f in "$WORK"/logs/*.log "$WORK/server.log"; do [[ -f $f ]] && { echo "--- $f"; cat "$f"; }; done; exit 1; }

# release <name> <Dockerfile> <compose extra for web>: commit a version and push it
release() {
  printf '%s\n' "$2" > "$WORK/src/Dockerfile"
  cat > "$WORK/src/compose.yaml" <<COMPOSE
services:
  web:
    build: .
    ports: ["127.0.0.1:$APP_PORT:80"]
$3
COMPOSE
  echo "$1" > "$WORK/src/index.html"
  git -C "$WORK/src" add -A
  git -C "$WORK/src" -c user.name=e2e -c user.email=e2e@tatu.test commit -qm "$1"
  git -C "$WORK/src" push -q "$WORK/repo.git" main
}
deploy() { "$BIN" task deploy slug:$SLUG 2>/dev/null | grep '^deployment '; }
served() { curl -s "localhost:$APP_PORT" || true; }
last_log() { cat "$(ls -t "$WORK"/logs/*.log | head -1)"; }
head_of() { git -C "$WORK/$1" rev-parse HEAD; }
web_image() { docker inspect -f '{{.Image}}' "$(docker compose -p $SLUG ps -q web)"; }
pins() { docker images --format '{{.Repository}}:{{.Tag}}' "tatu-pin/$SLUG"; }

# A local-only base image: untagging it makes every version impossible to rebuild.
BASE=tatu-e2e-base:1
docker pull -q mirror.gcr.io/library/nginx:alpine >/dev/null
docker tag mirror.gcr.io/library/nginx:alpine $BASE
NGINX="FROM $BASE
COPY index.html /usr/share/nginx/html/index.html"

echo "== build"
(cd "$ROOT" && cargo build -q)

echo "== v1 works"
git init -q -b main "$WORK/src"
git init -q --bare -b main "$WORK/repo.git"
release v1 "$NGINX" ""
"$BIN" db migrate >/dev/null
"$BIN" task app:create slug:$SLUG repo:"$WORK/repo.git" branch:main >/dev/null
OUT=$(deploy)
echo "$OUT"
grep -q ' success ' <<<"$OUT" && pass "v1 deploy success" || fail "v1 deploy: $OUT"
[[ $(served) == v1 ]] && pass "v1 served" || fail "v1 not served"
V1=$(head_of src)
V1_IMAGE=$(web_image)
[[ $(pins) == "tatu-pin/$SLUG:web-${V1:0:12}" ]] && pass "v1 image pinned" || fail "v1 pins: $(pins)"

echo "== broken build keeps v1, though v1 cannot build any more"
docker rmi -f $BASE >/dev/null
release v2-build "$NGINX
RUN exit 1" ""
OUT=$(deploy)
echo "$OUT"
grep -q ' failed ' <<<"$OUT" && pass "broken build -> failed" || fail "broken build: $OUT"
[[ $(served) == v1 ]] && pass "v1 still served" || fail "v1 gone after broken build"
[[ $(head_of apps/$SLUG) == "$V1" ]] && pass "app dir back on v1" || fail "app dir not on v1"
last_log | grep -q "rollback to ${V1:0:7}: ok" && pass "rollback logged" || fail "rollback not logged"
last_log | grep -q "rolling back to ${V1:0:7}, from its pinned images" && pass "rollback used the pin" || fail "rollback did not use the pin"
[[ $(web_image) == "$V1_IMAGE" ]] && pass "v1 runs its original image" || fail "v1 image changed"
docker tag mirror.gcr.io/library/nginx:alpine $BASE

echo "== container that exits on start brings v1 back"
release v3-exit "$NGINX" '    command: ["sh", "-c", "echo boom-v3; exit 1"]'
OUT=$(deploy)
echo "$OUT"
grep -q ' failed ' <<<"$OUT" && pass "exiting container -> failed" || fail "exiting container: $OUT"
[[ $(served) == v1 ]] && pass "v1 back after exit" || fail "v1 not back after exit: $(served)"
last_log | grep -q "web-1  | .*boom-v3" && pass "exit output in deploy log" || fail "exit output missing"

echo "== crash loop under a restart policy brings v1 back"
release v4-loop "$NGINX" '    restart: unless-stopped
    command: ["sh", "-c", "echo loop-v4; sleep 1; exit 1"]'
OUT=$(deploy)
echo "$OUT"
grep -q ' failed ' <<<"$OUT" && pass "crash loop -> failed" || fail "crash loop: $OUT"
[[ $(served) == v1 ]] && pass "v1 back after crash loop" || fail "v1 not back after crash loop: $(served)"
last_log | grep -q "web-1  | .*loop-v4" && pass "crash loop output in deploy log" || fail "crash loop output missing"
last_log | grep -q "rollback to ${V1:0:7}: ok" && pass "rollback survived crash check" || fail "rollback after crash loop"

echo "== one-shot service that exits 0 still deploys"
release v5 "$NGINX" '    depends_on:
      migrate: {condition: service_completed_successfully}
  migrate:
    image: mirror.gcr.io/library/alpine
    command: ["true"]'
OUT=$(deploy)
echo "$OUT"
grep -q ' success ' <<<"$OUT" && pass "one-shot -> success" || fail "one-shot: $OUT"
[[ $(served) == v5 ]] && pass "v5 served" || fail "v5 not served"
V5=$(head_of src)
[[ $(pins | sort | tr '\n' ' ') == "tatu-pin/$SLUG:migrate-${V5:0:12} tatu-pin/$SLUG:web-${V5:0:12} " ]] \
  && pass "only v5 pinned" || fail "pins after v5: $(pins)"
docker image inspect "$V1_IMAGE" >/dev/null 2>&1 && fail "v1 image not pruned" || pass "v1 image pruned"

echo "== Tatu dies mid-deploy: restart marks it failed, delete still works"
release v6-slow "$NGINX
RUN sleep 120" ""
"$BIN" task deploy slug:$SLUG >/dev/null 2>&1 &
DEPLOY_PID=$!
status() { sqlite3 "$WORK/tatu.sqlite" "select status from deployments order by id desc limit 1"; }
for _ in $(seq 60); do last_log | grep -q 'sleep 120' && break; sleep 1; done
[[ $(status) == running ]] && pass "deploy running" || fail "deploy not running: $(status)"
kill -9 "$DEPLOY_PID"; wait "$DEPLOY_PID" 2>/dev/null || true
pkill -f "compose .*-p $SLUG " || true
caddy run >"$WORK/caddy.log" 2>&1 &
CADDY_PID=$!
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "localhost:$PORT/_ping" >/dev/null && break; sleep 1; done
[[ $(status) == failed ]] && pass "interrupted deploy -> failed" || fail "after restart: $(status)"
last_log | grep -q 'interrupted: Tatu restarted' && pass "interruption logged" || fail "interruption not logged"
PW=$(openssl rand -hex 16)
"$BIN" task user:create email:e2e@tatu.test name:e2e password:"$PW" >/dev/null
. "$ROOT/e2e/signin.sh"
JAR="$WORK/cookies"
[[ $(signin "$JAR" "localhost:$PORT" e2e@tatu.test "$PW") == 204 ]] || fail "sign in"
[[ $(curl -s -o /dev/null -w '%{http_code}' -b "$JAR" -X DELETE "localhost:$PORT/api/apps/$SLUG" \
  -H 'Content-Type: application/json' -d '{"volumes":true}') == 204 ]] && pass "app deleted" || fail "delete"
[[ -z $(docker compose -p "$SLUG" ps -aq) ]] && pass "containers gone" || fail "containers left"
[[ -z $(pins) ]] && pass "pins gone" || fail "pins left: $(pins)"

echo "ALL PASSED"
