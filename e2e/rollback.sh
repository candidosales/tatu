#!/usr/bin/env bash
# End-to-end: a deploy that fails keeps (or brings back) the last working version.
# Covers a broken build, a container that exits on start, a crash loop under a
# restart policy, and a one-shot service that exits 0. Needs git, docker, curl.
# Writes e2e/artifacts/rollback-<timestamp>.log.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
APP_PORT=18081
SLUG=e2e-rollback
ART="$ROOT/e2e/artifacts/rollback-$(date +%Y%m%d-%H%M%S).log"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART") 2>&1

export LOCO_ENV=development
export DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile"
BIN="$ROOT/target/debug/tatu-cli"

cleanup() {
  docker compose -p "$SLUG" --project-directory "$WORK/apps/$SLUG" down --rmi local -v >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; for f in "$WORK"/logs/*.log; do [[ -f $f ]] && { echo "--- $f"; cat "$f"; }; done; exit 1; }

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

NGINX='FROM mirror.gcr.io/library/nginx:alpine
COPY index.html /usr/share/nginx/html/index.html'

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

echo "== broken build keeps v1"
release v2-build "$NGINX
RUN exit 1" ""
OUT=$(deploy)
echo "$OUT"
grep -q ' failed ' <<<"$OUT" && pass "broken build -> failed" || fail "broken build: $OUT"
[[ $(served) == v1 ]] && pass "v1 still served" || fail "v1 gone after broken build"
[[ $(head_of apps/$SLUG) == "$V1" ]] && pass "app dir back on v1" || fail "app dir not on v1"
last_log | grep -q "rollback to ${V1:0:7}: ok" && pass "rollback logged" || fail "rollback not logged"

echo "== container that exits on start brings v1 back"
release v3-exit "$NGINX" '    command: ["sh", "-c", "exit 1"]'
OUT=$(deploy)
echo "$OUT"
grep -q ' failed ' <<<"$OUT" && pass "exiting container -> failed" || fail "exiting container: $OUT"
[[ $(served) == v1 ]] && pass "v1 back after exit" || fail "v1 not back after exit: $(served)"

echo "== crash loop under a restart policy brings v1 back"
release v4-loop "$NGINX" '    restart: unless-stopped
    command: ["sh", "-c", "sleep 1; exit 1"]'
OUT=$(deploy)
echo "$OUT"
grep -q ' failed ' <<<"$OUT" && pass "crash loop -> failed" || fail "crash loop: $OUT"
[[ $(served) == v1 ]] && pass "v1 back after crash loop" || fail "v1 not back after crash loop: $(served)"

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

echo "ALL PASSED"
