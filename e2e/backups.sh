#!/usr/bin/env bash
# End-to-end: backups to an S3-compatible bucket (SeaweedFS stands in for R2,
# B2 or S3). Bad settings are refused with a code; "Test upload" fails on a
# missing bucket and passes on a real one; "Back up now" puts a sealed copy of
# a Postgres app and of the panel in the bucket; the downloaded key opens the
# copy with the stock `age` CLI and `pg_restore` reads it (the new-server
# path); `backup:restore` brings a deleted row back; `keep` deletes old
# copies; a stopped database fails its backup and fires the "backup" alert.
# The browser shows the page and the Server row.
# Needs git, docker, curl, jq, sqlite3, python3, agent-browser.
# Writes e2e/artifacts/backups-<timestamp>/ with run.log, objects.txt,
# backups.json, backups.png and server-row.png.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
PORT=15171
S3=18333
S3_CTR=tatu-e2e-s3
BUCKET=tatu-e2e
PG=e2e-bk-pg
ART="$ROOT/e2e/artifacts/backups-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$ART"
exec > >(tee "$ART/run.log") 2>&1

export LOCO_ENV=development
export PORT DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
export TATU_ALERT_EVERY=1
BIN="$ROOT/target/debug/tatu-cli"
URL="http://localhost:$PORT"
JAR="$WORK/cookies"

cleanup() {
  [[ -n ${SERVER_PID:-} ]] && kill "$SERVER_PID" 2>/dev/null
  agent-browser close >/dev/null 2>&1 || true
  docker rm -f "$S3_CTR" >/dev/null 2>&1 || true
  docker compose -p "$PG" down -v >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; tail -30 "$WORK/server.log" 2>/dev/null; exit 1; }
until_ok() { local n=$1; shift; for _ in $(seq "$n"); do "$@" >/dev/null 2>&1 && return 0; sleep 1; done; return 1; }
api() { curl -s -b "$JAR" -H 'Content-Type: application/json' "$@"; }
code() { curl -s -o "$WORK/body" -w '%{http_code}' -b "$JAR" -H 'Content-Type: application/json' "$@"; }
db_ctr() { docker ps -aq --filter "label=com.docker.compose.project=$PG" --filter label=com.docker.compose.service=db; }
psql_() { docker exec "$(db_ctr)" psql -U "${PG//-/_}" -d "${PG//-/_}" -tAc "$1"; }
objects() { curl -s "127.0.0.1:$S3/$BUCKET?list-type=2&prefix=$1" | grep -o '<Key>[^<]*</Key>' | sed 's/<[^>]*>//g'; }
# run_now: starts a run and waits until it ends.
run_now() {
  [[ $(code -X POST "$URL/api/backups/run") == 202 ]] || fail "run not accepted"
  sleep 1
  until_ok 120 sh -c "curl -s -b '$JAR' $URL/api/backups | jq -e '.running == false'" || fail "run never ended"
}

echo "== build"
cd "$ROOT" && cargo build -q && (cd frontend && pnpm run build >/dev/null)

echo "== S3 bucket"
docker rm -f "$S3_CTR" >/dev/null 2>&1 || true
docker run -d --name "$S3_CTR" -p "127.0.0.1:$S3:8333" chrislusf/seaweedfs server -s3 -dir=/data >/dev/null
until_ok 60 curl -sf -X PUT "127.0.0.1:$S3/$BUCKET" || fail "bucket not created"

echo "== server + Postgres app"
"$BIN" db migrate >/dev/null
"$BIN" start >>"$WORK/server.log" 2>&1 &
SERVER_PID=$!
until_ok 30 curl -sf "$URL/_ping" || fail "server did not start"
PW=e2e-backups-pass-123
"$BIN" task user:create email:e2e@tatu.test name:e2e password:"$PW" >/dev/null
. "$ROOT/e2e/signin.sh"
[[ $(signin "$JAR" "$URL" e2e@tatu.test "$PW") == 204 ]] || fail "sign-in"
[[ $(code -X POST "$URL/api/apps" -d "{\"slug\":\"$PG\",\"source\":{\"kind\":\"template\",\"name\":\"postgres\"}}") == 201 ]] || fail "create $PG: $(cat "$WORK/body")"
until_ok 180 psql_ "select 1" || { docker ps -a; fail "$PG not ready"; }
psql_ "create table notes (body text); insert into notes values ('keep me'), ('and me')" >/dev/null
pass "Postgres app has 2 rows"

echo "== settings"
[[ $(api "$URL/api/backups" | jq -r '[.targets[].key] | join(",")') == "_panel,$PG" ]] && pass "targets: panel and $PG" || fail "targets"
[[ $(code -X PUT "$URL/api/backups" -d '{"at":"25:00"}') == 400 ]] && grep -q backups.bad_time "$WORK/body" && pass "bad time refused" || fail "bad time"
[[ $(code -X PUT "$URL/api/backups" -d '{"keep":0}') == 400 ]] && grep -q backups.bad_keep "$WORK/body" && pass "bad keep refused" || fail "bad keep"
[[ $(code -X POST "$URL/api/backups/test" -d '{}') == 400 ]] && grep -q backups.not_set "$WORK/body" && pass "test without a bucket refused" || fail "test unset"
SET="{\"endpoint\":\"http://127.0.0.1:$S3\",\"access_key\":\"e2e\",\"secret_key\":\"e2e-secret-1234\",\"at\":\"03:00\",\"tz\":\"UTC\",\"keep\":14"
[[ $(code -X POST "$URL/api/backups/test" -d "$SET,\"bucket\":\"no-such-bucket\"}") == 400 ]] && (( $(wc -c <"$WORK/body") < 200 )) && pass "test upload fails on a missing bucket, in one short line: $(jq -r .description "$WORK/body")" || fail "missing bucket passed"
[[ $(code -X POST "$URL/api/backups/test" -d "$SET,\"bucket\":\"$BUCKET\"}") == 204 ]] && pass "test upload works" || fail "test upload: $(cat "$WORK/body")"
[[ -z $(objects _tatu-test) ]] && pass "test object deleted" || fail "test object left behind"
[[ $(code -X PUT "$URL/api/backups" -d "$SET,\"bucket\":\"$BUCKET\"}") == 200 ]] || fail "save: $(cat "$WORK/body")"
jq -e '.secret_hint == "1234"  and .next != null' "$WORK/body" >/dev/null && pass "saved; secret shown as its last 4" || fail "save view"
api "$URL/api/backups" | grep -q e2e-secret && fail "secret leaked" || pass "secret never sent back"
[[ $(stat -f %Lp "$WORK/keys/_backup.age" 2>/dev/null || stat -c %a "$WORK/keys/_backup.age") == 600 ]] && pass "key file is 0600" || fail "key mode"

echo "== back up now"
run_now
api "$URL/api/backups" | tee "$ART/backups.json" | jq -e '[.targets[].last.ok] == [true, true]' >/dev/null && pass "both copies ok" || fail "run: $(cat "$ART/backups.json")"
objects "" | tee "$ART/objects.txt"
grep -qE "^$PG/.*\.dump\.age$" "$ART/objects.txt" && grep -qE '^_panel/.*\.sqlite\.age$' "$ART/objects.txt" && pass "copies in the bucket" || fail "objects"

echo "== new-server path: stock age CLI + pg_restore"
curl -s -b "$JAR" -o "$WORK/tatu-backup.key" "$URL/api/backups/key"
grep -q '^AGE-SECRET-KEY-' "$WORK/tatu-backup.key" && pass "key downloads" || fail "key download"
curl -s -o "$WORK/pg.age" "127.0.0.1:$S3/$BUCKET/$(grep "^$PG/" "$ART/objects.txt" | tail -1)"
head -c 21 "$WORK/pg.age" | grep -q 'age-encryption.org/v1' && pass "copy is age-sealed" || fail "copy not sealed"
docker run --rm -v "$WORK:/w" alpine sh -c 'apk add -q age >/dev/null && age -d -i /w/tatu-backup.key -o /w/pg.dump /w/pg.age' || fail "age CLI could not open the copy"
docker run --rm -v "$WORK:/w" postgres:17 pg_restore --list /w/pg.dump | grep -q 'TABLE public notes' && pass "age CLI opens it; pg_restore reads table notes" || fail "dump unreadable"

echo "== backup:restore"
psql_ "delete from notes" >/dev/null
"$BIN" task backup:restore app:$PG <<<"yes" >"$WORK/restore.log" 2>&1 || { cat "$WORK/restore.log"; fail "restore task"; }
[[ $(psql_ "select count(*) from notes") == 2 ]] && pass "restore brings the rows back" || fail "rows: $(psql_ 'select count(*) from notes')"
# The panel's copy is written to the working directory (/srv/tatu on a server).
"$BIN" task backup:restore app:_panel >"$WORK/panel.log" 2>&1 || { tail -5 "$WORK/panel.log"; fail "panel restore"; }
COPY=$(grep -o "$ROOT/[^ ]*\.sqlite" "$WORK/panel.log" | tail -1)
[[ $(sqlite3 "$COPY" "select count(*) from users") == 1 ]] && pass "panel copy written with its user" || fail "panel copy"
rm -f "$COPY"

echo "== keep"
[[ $(code -X PUT "$URL/api/backups" -d '{"keep":1}') == 200 ]] || fail "keep 1"
sleep 1; run_now
[[ $(objects "$PG/" | wc -l | tr -d ' ') == 1 && $(objects "_panel/" | wc -l | tr -d ' ') == 1 ]] && pass "keep 1 leaves one copy each" || fail "retention: $(objects '')"

echo "== failure alerts"
docker stop "$(db_ctr)" >/dev/null
run_now
api "$URL/api/backups" | jq -e --arg pg "$PG" '.targets[] | select(.key == $pg) | .last.ok == false and (.last.body | test("not running"))' >/dev/null && pass "stopped db fails its backup" || fail "no failure recorded"
until_ok 15 sh -c "curl -s -b '$JAR' $URL/api/alerts | jq -e --arg pg '$PG' '.rules[] | select(.key == \"backup\") | .firing == [\$pg]'" && pass "backup alert fires for $PG" || fail "alert not firing"
[[ $(code -X PUT "$URL/api/backups" -d "{\"off\":[\"$PG\"]}") == 200 ]] || fail "toggle off"
until_ok 15 sh -c "curl -s -b '$JAR' $URL/api/alerts | jq -e '.rules[] | select(.key == \"backup\") | .firing == []'" && pass "turning the target off clears the alert" || fail "alert stuck"
[[ $(code -X PUT "$URL/api/backups" -d '{"off":[]}') == 200 ]] || fail "toggle on"

echo "== browser"
agent-browser set viewport 1280 1000 >/dev/null
"$BIN" task user:create email:web@tatu.test name:web password:"$PW" >/dev/null
browser_signin "$URL" web@tatu.test "$PW"
agent-browser open "$URL/server/backups" >/dev/null
agent-browser wait --text "$PG" >/dev/null && pass "page lists $PG" || fail "page"
agent-browser get text body | grep -q 'not running' && pass "page shows the failure" || fail "failure not shown"
agent-browser find text "$PG" click >/dev/null
agent-browser wait --text "backup:restore app:$PG" >/dev/null && pass "row opens the restore command" || fail "restore command"
agent-browser wait 400 >/dev/null; agent-browser screenshot "$ART/backups.png" >/dev/null
agent-browser open "$URL/server" >/dev/null
agent-browser wait 'a[href="/server/backups"]' >/dev/null
agent-browser get text 'a[href="/server/backups"]' | grep -q "$PG" && pass "Server row names the failing database" || fail "server row"
agent-browser wait --load networkidle >/dev/null; agent-browser screenshot "$ART/server-row.png" >/dev/null

echo "ALL PASS — $ART"
