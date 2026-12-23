#!/usr/bin/env bash
# End-to-end: the restore test against large databases, one engine at a time.
# Fills a database with GB (default 5) gigabytes of 1 KB rows and an index in
# random order, backs it up, and lets Tatu load the copy in its 512 MB test
# container. Reports how long that took, the most memory the engine held there
# and whether the kernel killed anything.
# Usage: [GB=5] e2e/backups-big.sh [postgres mysql mariadb mongodb]
# Slow, and needs about 4x GB of free disk. Needs docker, curl, jq, sqlite3,
# python3. Writes e2e/artifacts/backups-big-<timestamp>/ with run.log and
# results.tsv.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
GB=${GB:-5}
ROWS=$((GB * 1000000))
PORT=15172
S3=18334
S3_CTR=tatu-e2e-big-s3
BUCKET=tatu-e2e
ART="$ROOT/e2e/artifacts/backups-big-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$ART"
exec > >(tee "$ART/run.log") 2>&1

export LOCO_ENV=development
export PORT DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
BIN="$WORK/tatu-cli"
URL="http://localhost:$PORT"
JAR="$WORK/cookies"
ENGINES=${*:-postgres mysql mariadb mongodb}

cleanup() {
  [[ -n ${SERVER_PID:-} ]] && kill "$SERVER_PID" 2>/dev/null
  docker rm -f "$S3_CTR" >/dev/null 2>&1 || true
  for e in $ENGINES; do docker compose -p "e2e-big-$e" down -v >/dev/null 2>&1 || true; done
  rm -rf "$WORK"
}
trap cleanup EXIT

fail() { echo "FAIL $*"; tail -30 "$WORK/server.log" 2>/dev/null; exit 1; }
until_ok() { local n=$1; shift; for _ in $(seq "$n"); do "$@" >/dev/null 2>&1 && return 0; sleep 1; done; return 1; }
api() { curl -s -b "$JAR" -H 'Content-Type: application/json' "$@"; }
code() { curl -s -o "$WORK/body" -w '%{http_code}' -b "$JAR" -H 'Content-Type: application/json' "$@"; }
sql() { sqlite3 -cmd '.timeout 5000' "$WORK/tatu.sqlite" "$1"; }
db() { docker exec "$(docker ps -q --filter "label=com.docker.compose.project=$APP" --filter label=com.docker.compose.service=db)" sh -c "$1"; }
running() { [[ $(api "$URL/api/backups" | jq .running) == true ]]; }
run() { [[ $(code -X POST "$URL/api/backups/run") == 202 ]] || fail "run not accepted"; sleep 1; }

fill() {
  case $1 in
    postgres) db "psql -qU \"\$POSTGRES_USER\" -d \"\$POSTGRES_DB\" -v ON_ERROR_STOP=1 -c \"create table big (id bigint primary key, k text, body text)\" \
      -c \"insert into big select g, md5(random()::text), repeat(md5(random()::text), 30) from generate_series(1, $ROWS) g\" -c 'create index on big (k)'" ;;
    mysql | mariadb)
      local env=MYSQL; [[ $1 == mariadb ]] && env=MARIADB
      db "MYSQL_PWD=\"\$${env}_ROOT_PASSWORD\" $1 -uroot \"\$${env}_DATABASE\" -e 'create table big (id bigint primary key, k char(32), body text, key (k))'"
      for ((i = 0; i < ROWS; i += 250000)); do
        db "MYSQL_PWD=\"\$${env}_ROOT_PASSWORD\" $1 -uroot \"\$${env}_DATABASE\" -e 'set cte_max_recursion_depth = 1000000; insert into big with recursive s as (select 1 n union all select n + 1 from s where n < 250000) select n + $i, md5(rand()), repeat(md5(rand()), 30) from s'" 2>"$WORK/fill.log" \
          || db "MYSQL_PWD=\"\$${env}_ROOT_PASSWORD\" $1 -uroot \"\$${env}_DATABASE\" -e 'insert into big select seq, md5(rand()), repeat(md5(rand()), 30) from seq_$((i + 1))_to_$((i + 250000))'"
      done ;;
    mongodb) db "mongosh --quiet -u \"\$MONGO_INITDB_ROOT_USERNAME\" -p \"\$MONGO_INITDB_ROOT_PASSWORD\" --eval '
      const c = db.getSiblingDB(\"shop\").big, hex = () => (Math.random().toString(16) + \"0\".repeat(16)).slice(2, 18);
      for (let i = 0; i < $ROWS; i += 20000) c.insertMany(Array.from({ length: 20000 }, (_, n) => ({ n: i + n, k: hex() + hex(), body: hex().repeat(60) })), { ordered: false });
      c.createIndex({ k: 1 })'" >/dev/null ;;
  esac
}

echo "== build"
cd "$ROOT" && cargo build -q && cp target/debug/tatu-cli "$BIN"

echo "== server and bucket"
docker rm -f "$S3_CTR" >/dev/null 2>&1 || true
docker run -d --name "$S3_CTR" -p "127.0.0.1:$S3:8333" chrislusf/seaweedfs server -s3 -dir=/data >/dev/null
until_ok 60 curl -sf -X PUT "127.0.0.1:$S3/$BUCKET" || fail "bucket not created"
"$BIN" db migrate >/dev/null
"$BIN" start >>"$WORK/server.log" 2>&1 &
SERVER_PID=$!
until_ok 30 curl -sf "$URL/_ping" || fail "server did not start"
PW=e2e-backups-pass-123
"$BIN" task user:create email:e2e@tatu.test name:e2e password:"$PW" >/dev/null
. "$ROOT/e2e/signin.sh"
[[ $(signin "$JAR" "$URL" e2e@tatu.test "$PW") == 204 ]] || fail "sign-in"
[[ $(code -X PUT "$URL/api/backups" -d "{\"endpoint\":\"http://127.0.0.1:$S3\",\"bucket\":\"$BUCKET\",\"access_key\":\"e2e\",\"secret_key\":\"e2e-secret-1234\",\"at\":\"03:00\",\"tz\":\"UTC\",\"keep\":1}") == 200 ]] || fail "settings"

printf 'engine\tdata_mb\tcopy_mb\tseconds\tengine_mb\toom_kills\tresult\n' >"$ART/results.tsv"
off='"_panel"'
for e in $ENGINES; do
  APP=e2e-big-$e
  echo "== $e"
  [[ $(code -X POST "$URL/api/apps" -d "{\"slug\":\"$APP\",\"source\":{\"kind\":\"template\",\"name\":\"$e\"}}") == 201 ]] || fail "create: $(cat "$WORK/body")"
  until_ok 180 sh -c "docker ps -q --filter label=com.docker.compose.project=$APP --filter health=healthy | grep ." || fail "$APP not ready"
  [[ $(code -X PUT "$URL/api/backups" -d "{\"off\":[$off]}") == 200 ]] || fail "off"
  # A test that failed is tried again on every run: mark the empty copy so.
  run; until_ok 120 sh -c "curl -s -b '$JAR' $URL/api/backups | jq -e '.running == false'" || fail "first run"
  sql "update backup_runs set tested = 0 where target = '$APP'"
  t=$SECONDS; fill "$e"; data=$(db 'for d in /var/lib/postgresql /var/lib/mysql /data/db; do [ -d $d ] && du -sm $d | cut -f1; done | sort -n | tail -1')
  echo "filled: $data MB on disk in $((SECONDS - t)) s"
  run; kills=0; anon=0; t=0
  while running; do
    if s=$(docker exec tatu-restore-test sh -c 'grep "^anon " /sys/fs/cgroup/memory.stat; grep "^oom_kill " /sys/fs/cgroup/memory.events' 2>/dev/null); then
      ((t)) || t=$SECONDS
      a=$(awk '/^anon /{print int($2 / 1048576)}' <<<"$s"); k=$(awk '/^oom_kill /{print $2}' <<<"$s")
      ((a > anon)) && anon=$a
      ((k > kills)) && kills=$k
    fi
    sleep 2
  done
  secs=$((t ? SECONDS - t : 0))
  IFS='|' read -r ok tested bytes body < <(sql "select ok, ifnull(tested, 'skipped'), bytes, replace(body, char(10), ' ') from backup_runs where target = '$APP' order by id desc limit 1")
  case $tested in 1) r=loaded ;; skipped) r=skipped ;; *) r="failed: $body" ;; esac
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$e" "$data" "$((bytes / 1048576))" "$secs" "$anon" "$kills" "$r" | tee -a "$ART/results.tsv"
  docker compose -p "$APP" down -v >/dev/null 2>&1 || true
  off="$off,\"$APP\""
done
grep 'restore test' "$WORK/server.log" || true
column -t -s "$(printf '\t')" "$ART/results.tsv"
grep -q failed "$ART/results.tsv" && fail "a good copy was reported as bad"
echo "ALL PASS — $ART"
