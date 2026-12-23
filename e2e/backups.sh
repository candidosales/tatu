#!/usr/bin/env bash
# End-to-end: backups to an S3-compatible bucket (SeaweedFS stands in for R2,
# B2 or S3). Bad settings are refused with a code; "Test upload" fails on a
# missing bucket and passes on a real one; "Back up now" puts a sealed copy of
# a Postgres app and of the panel in the bucket; the downloaded key opens the
# copy with the stock `age` CLI and `pg_restore` reads it (the new-server
# path); `backup:restore` brings a deleted row back; `keep` deletes old
# copies; a stopped database fails its backup and fires the "backup" alert.
# Every engine goes there and back: rows deleted since return, tables added
# since go. A cut copy leaves the live database alone. A missed night runs
# late, a run tatu died in reads as interrupted, and a missing key fails the
# run instead of being replaced. Manual copies never push out a nightly one,
# a copy that lost over half its size fires the alert, and the restore test
# loads each engine's copy into a throwaway container, fails on one that does
# not load, and keeps the older copies until one does. Out of memory, it is
# skipped. The panel's copy holds the apps' variables, not the backup key.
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
# Listed by name: these run after $PG.
MY=e2e-bk-t-mysql MA=e2e-bk-t-mariadb MO=e2e-bk-t-mongodb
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
  for a in $PG $MY $MA $MO; do docker compose -p "$a" down -v >/dev/null 2>&1 || true; done
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; tail -30 "$WORK/server.log" 2>/dev/null; exit 1; }
until_ok() { local n=$1; shift; for _ in $(seq "$n"); do "$@" >/dev/null 2>&1 && return 0; sleep 1; done; return 1; }
api() { curl -s -b "$JAR" -H 'Content-Type: application/json' "$@"; }
code() { curl -s -o "$WORK/body" -w '%{http_code}' -b "$JAR" -H 'Content-Type: application/json' "$@"; }
db_ctr() { docker ps -aq --filter "label=com.docker.compose.project=${1:-$PG}" --filter label=com.docker.compose.service=db; }
psql_() { docker exec "$(db_ctr)" psql -U "${PG//-/_}" -d "${PG//-/_}" -tAc "$1"; }
objects() { curl -s "127.0.0.1:$S3/$BUCKET?list-type=2&prefix=$1" | grep -o '<Key>[^<]*</Key>' | sed 's/<[^>]*>//g'; }
sql_() { local a=$1 cli=$2 env=$3; docker exec "$(db_ctr "$a")" sh -c "MYSQL_PWD=\"\$${env}_ROOT_PASSWORD\" $cli -uroot -N \"\$${env}_DATABASE\" -e \"\$0\"" "$4"; }
my_() { sql_ "$MY" mysql MYSQL "$1"; }
ma_() { sql_ "$MA" mariadb MARIADB "$1"; }
mo_() { docker exec "$(db_ctr "$MO")" sh -c 'mongosh --quiet -u "$MONGO_INITDB_ROOT_USERNAME" -p "$MONGO_INITDB_ROOT_PASSWORD" --eval "$0"' "$1"; }
last() { api "$URL/api/backups" | jq -r --arg k "$1" ".targets[] | select(.key == \$k) | .last.$2"; }
firing() { until_ok 15 sh -c "curl -s -b '$JAR' $URL/api/alerts | jq -e '.rules[] | select(.key == \"backup\") | .firing == $1'"; }
start_server() {
  "$BIN" start >>"$WORK/server.log" 2>&1 &
  SERVER_PID=$!
  until_ok 30 curl -sf "$URL/_ping" || fail "server did not start"
}
stop_server() { kill "$1" "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null || true; }
restore() { "$BIN" task backup:restore "app:$1" <<<"yes" >"$WORK/restore.log" 2>&1; }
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

echo "== server + a database app per engine"
"$BIN" db migrate >/dev/null
start_server
PW=e2e-backups-pass-123
"$BIN" task user:create email:e2e@tatu.test name:e2e password:"$PW" >/dev/null
. "$ROOT/e2e/signin.sh"
[[ $(signin "$JAR" "$URL" e2e@tatu.test "$PW") == 204 ]] || fail "sign-in"
[[ $(code -X POST "$URL/api/apps" -d "{\"slug\":\"$PG\",\"source\":{\"kind\":\"template\",\"name\":\"postgres\"}}") == 201 ]] || fail "create $PG: $(cat "$WORK/body")"
until_ok 180 psql_ "select 1" || { docker ps -a; fail "$PG not ready"; }
psql_ "create table notes (body text); insert into notes values ('keep me'), ('and me')" >/dev/null
for a in "$MY mysql" "$MA mariadb" "$MO mongodb"; do
  [[ $(code -X POST "$URL/api/apps" -d "{\"slug\":\"${a% *}\",\"source\":{\"kind\":\"template\",\"name\":\"${a#* }\"}}") == 201 ]] || fail "create $a: $(cat "$WORK/body")"
done
until_ok 180 my_ "select 1" || fail "$MY not ready"
until_ok 180 ma_ "select 1" || fail "$MA not ready"
until_ok 180 mo_ "db.adminCommand({ping: 1})" || fail "$MO not ready"
for q in my_ ma_; do $q "create table notes (id int primary key); insert into notes values (1), (2); create procedure p() select 1"; done
# mongodump logs two lines per collection; 700 fill its stderr pipe twice over.
mo_ 'const d = db.getSiblingDB("shop"); for (let i = 0; i < 700; i++) d["collection_with_a_long_name_" + i].insertOne({ i })' >/dev/null
pass "each database holds data"

echo "== settings"
[[ $(api "$URL/api/backups" | jq -r '[.targets[].key] | join(",")') == "_panel,$PG,$MA,$MO,$MY" ]] && pass "targets: panel and every database app" || fail "targets"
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
api "$URL/api/backups" | tee "$ART/backups.json" | jq -e '[.targets[].last.ok] == [true, true, true, true, true]' >/dev/null && pass "every copy ok, mongodump's long log included" || fail "run: $(cat "$ART/backups.json")"
objects "" | tee "$ART/objects.txt"
DIR="tatu-$(sed -n 's/^# public key: .*\(.\{8\}\)$/\1/p' "$WORK/keys/_backup.age")"
grep -qE "^$DIR/$PG/.*Z-manual\.dump\.age$" "$ART/objects.txt" && grep -qE "^$DIR/$MY/.*\.sql\.gz\.age$" "$ART/objects.txt" && grep -qE "^$DIR/_panel/.*\.tar\.gz\.age$" "$ART/objects.txt" && pass "copies in the bucket" || fail "objects"

echo "== new-server path: stock age CLI + pg_restore"
curl -s -b "$JAR" -o "$WORK/tatu-backup.key" "$URL/api/backups/key"
grep -q '^AGE-SECRET-KEY-' "$WORK/tatu-backup.key" && pass "key downloads" || fail "key download"
curl -s -o "$WORK/pg.age" "127.0.0.1:$S3/$BUCKET/$(grep "/$PG/" "$ART/objects.txt" | tail -1)"
head -c 21 "$WORK/pg.age" | grep -q 'age-encryption.org/v1' && pass "copy is age-sealed" || fail "copy not sealed"
docker run --rm -v "$WORK:/w" alpine sh -c 'apk add -q age >/dev/null && age -d -i /w/tatu-backup.key -o /w/pg.dump /w/pg.age' || fail "age CLI could not open the copy"
docker run --rm -v "$WORK:/w" postgres:17 pg_restore --list /w/pg.dump | grep -q 'TABLE public notes' && pass "age CLI opens it; pg_restore reads table notes" || fail "dump unreadable"

echo "== backup:restore"
# A table made since the copy, with a foreign key into a copied one.
psql_ "alter table notes add primary key (body); create table newer (body text references notes); delete from notes" >/dev/null
restore "$PG" || { cat "$WORK/restore.log"; fail "restore task"; }
[[ $(psql_ "select count(*) from notes") == 2 ]] && pass "restore brings the rows back" || fail "rows: $(psql_ 'select count(*) from notes')"
[[ -z $(psql_ "select to_regclass('newer')") ]] && pass "a table newer than the copy goes away" || fail "newer table stays"
for a in "$MY my_" "$MA ma_"; do
  q=${a#* }; $q "delete from notes; create table newer (id int)"
  restore "${a% *}" || { cat "$WORK/restore.log"; fail "restore ${a% *}"; }
  [[ $($q "select count(*) from notes") == 2 && $($q "show tables" | xargs) == notes && $($q "call p()") == 1 ]] && pass "${a% *}: rows and procedure back, newer table gone" || fail "${a% *} after restore"
done
# The database itself dropped by hand, not only its rows.
docker exec "$(db_ctr)" psql -qU "${PG//-/_}" -d template1 -c "drop database \"${PG//-/_}\" with (force)"
my_ 'drop database `'"$(my_ 'select database()')"'`'
for a in "$PG psql_" "$MY my_"; do
  restore "${a% *}" || { cat "$WORK/restore.log"; fail "restore dropped ${a% *}"; }
  [[ $(${a#* } "select count(*) from notes") == 2 ]] && pass "${a% *}: back after drop database" || fail "${a% *} after drop database"
done
mo_ 'db.getSiblingDB("shop").dropDatabase()' >/dev/null
restore "$MO" || { cat "$WORK/restore.log"; fail "restore $MO"; }
[[ $(mo_ 'db.getSiblingDB("shop").getCollectionNames().length') == 700 ]] && pass "$MO: 700 collections back" || fail "$MO after restore"
# The panel's files go into a folder in the working directory (/srv/tatu on a server).
"$BIN" task backup:restore app:_panel >"$WORK/panel.log" 2>&1 || { tail -5 "$WORK/panel.log"; fail "panel restore"; }
COPY=$(sed -n "s|^restored \($ROOT/20[^ ]*\)$|\1|p" "$WORK/panel.log")
[[ -n $COPY && $(sqlite3 "$COPY/tatu.sqlite" "select count(*) from users") == 1 ]] && pass "panel copy written with its user" || fail "panel copy: $(cat "$WORK/panel.log")"
diff -r "$WORK/env" "$COPY/env" && pass "and every app's variables" || fail "variables"
[[ ! -e "$COPY/keys/_backup.age" ]] && pass "without the key that opens the copies" || fail "backup key in the copy"
[[ $(stat -f %Lp "$COPY" 2>/dev/null || stat -c %a "$COPY") == 700 ]] && pass "in a 0700 folder" || fail "folder mode"
rm -rf "$COPY"

echo "== a cut copy"
for a in "$PG psql_" "$MY my_"; do
  q=${a#* }; k=$(objects "$DIR/${a% *}/" | tail -1)
  curl -s "127.0.0.1:$S3/$BUCKET/$k" -o "$WORK/whole.age"
  cut_="$DIR/${a% *}/2099-01-01T000000Z.${k#*.}"
  head -c $(( $(wc -c <"$WORK/whole.age") - 40 )) "$WORK/whole.age" | curl -sf -X PUT --data-binary @- "127.0.0.1:$S3/$BUCKET/$cut_" || fail "cut copy not stored"
  restore "${a% *}" && fail "${a% *}: cut copy accepted"
  [[ $($q "select count(*) from notes") == 2 ]] && pass "${a% *}: refused, live rows untouched" || fail "${a% *} changed by a cut copy"
  curl -s -X DELETE "127.0.0.1:$S3/$BUCKET/$cut_"
done

echo "== keep"
[[ $(code -X PUT "$URL/api/backups" -d '{"keep":1}') == 200 ]] || fail "keep 1"
sleep 1; run_now
[[ $(objects "$DIR/$PG/" | wc -l | tr -d ' ') == 1 && $(objects "$DIR/_panel/" | wc -l | tr -d ' ') == 1 ]] && pass "keep 1 leaves one copy each" || fail "retention: $(objects '')"

echo "== tatu dies during a run"
docker exec -d "$(db_ctr)" psql -U "${PG//-/_}" -d "${PG//-/_}" -c "begin; lock table notes; select pg_sleep(300)"
sleep 1
[[ $(code -X POST "$URL/api/backups/run") == 202 ]] || fail "run not accepted"
sleep 4
[[ $(api "$URL/api/backups" | jq .running) == true && $(last "$PG" ok) == true ]] && pass "a run still going does not read as failed" || fail "during the run: $(last "$PG" body)"
stop_server -9
psql_ "select pg_terminate_backend(pid) from pg_stat_activity where query like '%pg_sleep(300)' and pid <> pg_backend_pid()" >/dev/null
start_server
[[ $(last "$PG" body) == interrupted* && $(last "$MO" body) == interrupted* ]] && pass "its database and the ones after read as interrupted" || fail "after the crash: $(last "$PG" body)"

echo "== a missed night"
run_now
stop_server -15
sqlite3 "$WORK/tatu.sqlite" "update backup_runs set created_at = datetime(created_at, '-2 days'); update backups set updated_at = datetime('now', '-3 days')"
start_server
until_ok 90 sh -c "sqlite3 '$WORK/tatu.sqlite' \"select count(*) from backup_runs where trigger = 'schedule' and ok\" | grep -qx 5" && pass "runs once tatu is back" || fail "missed night skipped"
until_ok 60 sh -c "curl -s -b '$JAR' $URL/api/backups | jq -e '.running == false'" || fail "missed night never ended"
[[ $(sqlite3 "$WORK/tatu.sqlite" "select group_concat(target) from backup_runs where tested = 1") == _panel ]] && pass "one copy is restore-tested a night" || fail "tested: $(sqlite3 "$WORK/tatu.sqlite" "select target, tested, body from backup_runs where tested is not null")"
sleep 62
[[ $(sqlite3 "$WORK/tatu.sqlite" "select count(*) from backup_runs where trigger = 'schedule'") == 5 ]] && pass "and only once" || fail "ran again"

echo "== manual copies and nights are kept apart"
night=$(objects "$DIR/$PG/" | grep -v -- -manual.)
run_now; run_now
[[ $(objects "$DIR/$PG/" | grep -v -- -manual.) == "$night" && $(objects "$DIR/$PG/" | wc -l | tr -d ' ') == 2 ]] && pass "keep 1: two manual runs leave the nightly copy and one manual" || fail "copies: $(objects "$DIR/$PG/")"

echo "== restore test"
# As if each had failed its last test: the next run then tests them all.
sqlite3 "$WORK/tatu.sqlite" "update backup_runs set tested = 0 where id in (select max(id) from backup_runs group by target)"
# The copy's grants name a role that only the live server has.
psql_ "create role reader; grant select on notes to reader" >/dev/null
run_now
T=$(sqlite3 "$WORK/tatu.sqlite" "select target, tested, ok, body from backup_runs where id in (select max(id) from backup_runs group by target)")
[[ $(grep -c '|1|1|' <<<"$T") == 5 ]] && pass "every engine's copy and the panel's load" || fail "restore tests: $T"
[[ -z $(docker ps -aq --filter name=tatu-restore-test) ]] && pass "no test container left" || fail "test container left"
# pg_dump accepts this check; loading it fails, since notes is not in the path yet.
psql_ "create function f() returns bool language sql as 'select count(*) >= 0 from notes'; alter table notes add constraint c check (f())" >/dev/null
sqlite3 "$WORK/tatu.sqlite" "update backup_runs set tested = 0 where id = (select max(id) from backup_runs where target = '$PG')"
run_now
[[ $(last "$PG" ok) == false && $(last "$PG" body) == "restore test: "*notes* ]] && pass "a copy that does not load fails: $(last "$PG" body | tail -1)" || fail "bad copy: $(last "$PG" body)"
firing "[\"$PG\"]" && pass "and fires the backup alert" || fail "alert for a bad copy"
n=$(objects "$DIR/$PG/" | wc -l)
run_now
(( $(objects "$DIR/$PG/" | wc -l) == n + 1 )) && pass "older copies stay while none loads" || fail "copies: $(objects "$DIR/$PG/")"
psql_ "alter table notes drop constraint c" >/dev/null
run_now
[[ $(last "$PG" ok) == true ]] && firing "[]" && pass "fixed: the next run tests it again and clears the alert" || fail "after the fix: $(last "$PG" body)"

echo "== a restore test that runs out of memory"
# Loading the copy fills this view again, which takes 1.8 GB.
psql_ "create materialized view hog as select length(repeat('x', 900000000)) + length(repeat('y', 900000000)) as n" >/dev/null
sqlite3 "$WORK/tatu.sqlite" "update backup_runs set tested = 0 where id = (select max(id) from backup_runs where target = '$PG')"
run_now
[[ $(last "$PG" ok) == true && $(sqlite3 "$WORK/tatu.sqlite" "select tested is null from backup_runs where target = '$PG' order by id desc limit 1") == 1 ]] && grep -q "restore test skipped" "$WORK/server.log" && firing "[]" && pass "is skipped: the backup stays good and no alert fires" || fail "out of memory: $(last "$PG" body)"
psql_ "drop materialized view hog" >/dev/null
run_now

echo "== a copy that shrank"
psql_ "create table big as select md5(random()::text) from generate_series(1, 20000)" >/dev/null
run_now
psql_ "drop table big" >/dev/null
run_now
[[ $(last "$PG" ok) == true ]] && (( $(last "$PG" shrunk_from) > 2 * $(last "$PG" bytes) )) && firing "[\"$PG\"]" && pass "alert fires: $(last "$PG" shrunk_from) → $(last "$PG" bytes) bytes" || fail "shrank: $(last "$PG" shrunk_from) → $(last "$PG" bytes)"
run_now
firing "[]" && pass "the next copy of the same size clears it" || fail "size alert stuck"

echo "== missing key"
mv "$WORK/keys/_backup.age" "$WORK/key.away"
run_now
[[ $(last "$PG" ok) == false && $(last "$PG" body) == *_backup.age* && ! -e "$WORK/keys/_backup.age" ]] && pass "the run fails and names the file: $(last "$PG" body | sed "s|$WORK||")" || fail "missing key: $(last "$PG" body)"
mv "$WORK/key.away" "$WORK/keys/_backup.age"
run_now
[[ $(last "$PG" ok) == true ]] && pass "works again with the key back" || fail "key back: $(last "$PG" body)"

echo "== tatu.env not handed over"
stop_server -15
CREDENTIALS_DIRECTORY="$WORK/none" start_server
run_now
[[ $(last _panel ok) == false && $(last _panel body) == tatu.env:* && $(last "$PG" ok) == true ]] && pass "only the panel's copy fails: $(last _panel body)" || fail "without tatu.env: $(last _panel body)"
until_ok 15 sh -c "curl -s -b '$JAR' $URL/api/alerts | jq -e '.rules[] | select(.key == \"backup\") | .firing | length == 1'" && pass "and fires the backup alert" || fail "alert not firing"
stop_server -15
start_server
run_now
[[ $(last _panel ok) == true ]] && pass "works again without the missing credential" || fail "panel: $(last _panel body)"

echo "== failure alerts"
docker stop "$(db_ctr)" >/dev/null
run_now
api "$URL/api/backups" | jq -e --arg pg "$PG" '.targets[] | select(.key == $pg) | .last.ok == false and (.last.body | test("not running"))' >/dev/null && pass "stopped db fails its backup" || fail "no failure recorded"
firing "[\"$PG\"]" && pass "backup alert fires for $PG" || fail "alert not firing"
[[ $(code -X PUT "$URL/api/backups" -d "{\"off\":[\"$PG\"]}") == 200 ]] || fail "toggle off"
firing "[]" && pass "turning the target off clears the alert" || fail "alert stuck"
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
agent-browser get text body | grep -q 'restore tested' && pass "and when a restore was tested" || fail "restore test not shown"
agent-browser get text p.whitespace-pre-wrap | grep -qxF "$(last "$PG" body)" && pass "and the whole error" || fail "whole error not shown"
agent-browser wait 400 >/dev/null; agent-browser screenshot "$ART/backups.png" >/dev/null
agent-browser open "$URL/server" >/dev/null
agent-browser wait 'a[href="/server/backups"]' >/dev/null
agent-browser get text 'a[href="/server/backups"]' | grep -q "$PG" && pass "Server row names the failing database" || fail "server row"
agent-browser wait --load networkidle >/dev/null; agent-browser screenshot "$ART/server-row.png" >/dev/null

echo "ALL PASS — $ART"
