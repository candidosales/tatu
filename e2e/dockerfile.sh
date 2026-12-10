#!/usr/bin/env bash
# End-to-end: a repo with a Dockerfile and no Compose file deploys as one
# service, "app", on the app's port, with its .env. A broken commit rolls back,
# and a repo with neither file fails with a clear line. Needs git, docker,
# curl, sqlite3. Writes e2e/artifacts/dockerfile-<timestamp>.log.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
APP_PORT=18082
SLUG=e2e-dockerfile
ART="$ROOT/e2e/artifacts/dockerfile-$(date +%Y%m%d-%H%M%S).log"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART") 2>&1

export LOCO_ENV=development
export DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile"
BIN="$ROOT/target/debug/tatu-cli"

cleanup() {
  docker compose -p "$SLUG" down --rmi local -v >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; for f in "$WORK"/logs/*.log; do [[ -f $f ]] && { echo "--- $f"; cat "$f"; }; done; exit 1; }

# release <name> <Dockerfile or empty to delete it>: commit a version and push it
release() {
  if [[ -n $2 ]]; then printf '%s\n' "$2" > "$WORK/src/Dockerfile"; else rm -f "$WORK/src/Dockerfile"; fi
  echo "$1" > "$WORK/src/index.html"
  git -C "$WORK/src" add -A
  git -C "$WORK/src" -c user.name=e2e -c user.email=e2e@tatu.test commit -qm "$1"
  git -C "$WORK/src" push -q "$WORK/repo.git" main
}
deploy() { "$BIN" task deploy slug:$SLUG 2>/dev/null | grep '^deployment '; }
served() { curl -s "localhost:$APP_PORT/${1:-}" || true; }
last_log() { cat "$(ls -t "$WORK"/logs/*.log | head -1)"; }

# Listens on $PORT, which Tatu sets to the app's port.
HTTPD='FROM mirror.gcr.io/library/busybox
COPY index.html /www/index.html
CMD sh -c '"'"'echo "$GREETING" > /www/env.txt; exec httpd -f -p "$PORT" -h /www'"'"

echo "== build"
(cd "$ROOT" && cargo build -q)

echo "== Dockerfile only: v1 deploys"
git init -q -b main "$WORK/src"
git init -q --bare -b main "$WORK/repo.git"
release v1 "$HTTPD"
"$BIN" db migrate >/dev/null
"$BIN" task app:create slug:$SLUG repo:"$WORK/repo.git" branch:main >/dev/null
sqlite3 "$WORK/tatu.sqlite" "update apps set port = $APP_PORT where slug = '$SLUG'"
mkdir -p "$WORK/env" && echo "GREETING=hello-from-env" > "$WORK/env/$SLUG.env"
OUT=$(deploy)
echo "$OUT"
grep -q ' success ' <<<"$OUT" && pass "v1 deploy success" || fail "v1 deploy: $OUT"
[[ $(served) == v1 ]] && pass "v1 served on 127.0.0.1:$APP_PORT" || fail "v1 not served"
[[ $(served env.txt) == hello-from-env ]] && pass ".env reaches the container" || fail ".env missing: $(served env.txt)"
[[ $(docker compose -p $SLUG ps --format '{{.Service}}') == app ]] && pass "one service named app" || fail "services: $(docker compose -p $SLUG ps --format '{{.Service}}')"
docker compose -p $SLUG logs --tail 5 >/dev/null && pass "logs by project name" || fail "logs by project name"
[[ -f $WORK/apps/$SLUG.compose.json ]] && pass "generated file outside the checkout" || fail "no generated compose file"

echo "== broken build keeps v1"
release v2-build "$HTTPD
RUN exit 1"
OUT=$(deploy)
echo "$OUT"
grep -q ' failed ' <<<"$OUT" && pass "broken build -> failed" || fail "broken build: $OUT"
[[ $(served) == v1 ]] && pass "v1 still served" || fail "v1 gone after broken build"
last_log | grep -q 'rollback to .*: ok' && pass "rollback logged" || fail "rollback not logged"

echo "== no Dockerfile and no Compose file fails clearly"
release v3-empty ""
OUT=$(deploy)
echo "$OUT"
grep -q ' failed ' <<<"$OUT" && pass "empty repo -> failed" || fail "empty repo: $OUT"
last_log | grep -q 'no compose file or Dockerfile in the repository' && pass "reason logged" || fail "reason not logged"
[[ $(served) == v1 ]] && pass "v1 back" || fail "v1 not back: $(served)"

echo "ALL PASSED"
