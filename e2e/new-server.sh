#!/usr/bin/env bash
# End-to-end: "Restore on a new server" from site/src/content/docs/backups.md.
# Two fresh Ubuntu servers, each with systemd, its own Docker and Tatu installed
# from the release tarball by deploy/install.sh. The first one gets a database
# app per engine and backs them up to a bucket (SeaweedFS). It is then destroyed:
# only the bucket and the downloaded key are left. The second one follows the
# page's steps in order and must end with the rows, the users and the settings.
# usage: e2e/new-server.sh [tatu-<arch>.tar.gz]
#        default tarball: bench/work/tatu-<arch>.tar.gz. KEEP=1 keeps the servers.
# Needs docker. Writes e2e/artifacts/<timestamp>-new-server.log.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
case $(docker info -f '{{.Architecture}}') in x86_64|amd64) TARCH=x86_64 ;; *) TARCH=aarch64 ;; esac
TARBALL=${1:-$ROOT/bench/work/tatu-$TARCH.tar.gz}
ART="$ROOT/e2e/artifacts/$(date +%Y%m%d-%H%M%S)-new-server.log"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART") 2>&1
WORK=$(mktemp -d)
NET=tatu-e2e-net
IMAGES="postgres:17 mysql:8.4 mariadb:11.4 mongo:8"
trap '[[ -n ${KEEP:-} ]] || { docker rm -fv tatu-e2e-old tatu-e2e-new tatu-e2e-bucket; docker network rm $NET; } >/dev/null 2>&1; rm -rf "$WORK"' EXIT

S=old
pass() { echo "PASS [$S] $*"; }
fail() { echo "FAIL [$S] $*"; on 'journalctl -u tatu --no-pager | tail -20' || true; exit 1; }
on() { docker exec -i "tatu-e2e-$S" bash -c "$1"; }
wait_on() { on "for i in \$(seq $1); do ( $2 ) >/dev/null 2>&1 && exit 0; sleep 1; done; exit 1"; }
# api <method> <path> [json]: signed in, run on the server like the SSH tunnel is.
api() { on "curl -sf -b /root/jar -X $1 -H 'Content-Type: application/json' http://localhost:5150/api/$2 ${3:+-d '$3'}"; }
signin() { on ". /e2e/signin.sh; [[ \$(signin /root/jar http://localhost:5150 $1 $2) == 204 ]]"; }
run_now() { api POST backups/run && sleep 2 && wait_on 300 "curl -s -b /root/jar http://localhost:5150/api/backups | jq -e '.running == false'"; }
db() { on "docker exec \$(docker ps -q --filter label=com.docker.compose.project=$1 --filter label=com.docker.compose.service=db) sh -c '$2'"; }
rows() {
  case $1 in
    shop-pg) db $1 'psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -tAc "select count(*) from notes"' ;;
    shop-my) db $1 'MYSQL_PWD=$MYSQL_ROOT_PASSWORD mysql -uroot -N $MYSQL_DATABASE -e "select count(*) from notes"' ;;
    shop-ma) db $1 'MYSQL_PWD=$MARIADB_ROOT_PASSWORD mariadb -uroot -N $MARIADB_DATABASE -e "select count(*) from notes"' ;;
    shop-mo) db $1 'mongosh --quiet -u $MONGO_INITDB_ROOT_USERNAME -p $MONGO_INITDB_ROOT_PASSWORD --eval "db.getSiblingDB(\"shop\").notes.countDocuments()"' ;;
  esac
}
APPS="shop-pg:postgres shop-my:mysql shop-ma:mariadb shop-mo:mongodb"

server() {
  S=$1
  docker run -d --name "tatu-e2e-$S" --hostname "$S" --network $NET --privileged --cgroupns private \
    --tmpfs /run --tmpfs /run/lock -v /var/lib/docker -v /var/lib/containerd -v "$ROOT/e2e:/e2e:ro" tatu-e2e-server >/dev/null
  wait_on 60 'docker info' || fail "docker"
  # Docker Hub caps anonymous pulls: hand over the images this machine has.
  docker save $IMAGES | docker exec -i "tatu-e2e-$S" docker load -q >/dev/null
  docker cp -q "$TARBALL" "tatu-e2e-$S:/root/tatu.tar.gz"
  on 'cd /root && tar xzf tatu.tar.gz && cd tatu && ./deploy/install.sh --domain hooks.example.com --email ops@example.com >/var/log/install.log 2>&1' \
    || { on 'tail -20 /var/log/install.log'; fail "install.sh"; }
  wait_on 60 'curl -sf http://127.0.0.1:5150/' && pass "Tatu installed, systemd unit $(on 'systemctl is-active tatu')" || fail "panel"
}
create_apps() {
  for a in $APPS; do
    api POST apps "{\"slug\":\"${a%:*}\",\"source\":{\"kind\":\"template\",\"name\":\"${a#*:}\"}}" >/dev/null || fail "create ${a%:*}"
  done
  healthy
}
healthy() {
  # Healthy means past the image's setup, which restarts the engine once.
  for a in $APPS; do
    wait_on 180 "docker ps --filter label=com.docker.compose.project=${a%:*} --filter health=healthy -q | grep ." || { on 'docker ps -a'; fail "${a%:*} not ready"; }
  done
}

echo "== images"
docker rm -fv tatu-e2e-old tatu-e2e-new tatu-e2e-bucket >/dev/null 2>&1 || true
docker network create $NET >/dev/null 2>&1 || true
for i in $IMAGES; do docker image inspect "$i" >/dev/null 2>&1 || docker pull -q "$i"; done
docker build -q -t tatu-e2e-server - >/dev/null <<'IMG'
FROM mirror.gcr.io/library/ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update -q && apt-get install -y -q systemd systemd-sysv dbus docker.io docker-compose-v2 \
      curl git openssh-client openssl jq python3 sqlite3 >/dev/null
RUN systemctl mask systemd-resolved systemd-networkd systemd-logind getty.target console-getty.service
STOPSIGNAL SIGRTMIN+3
# A real boot makes / shared, and systemd skips that in a container: without it
# LoadCredential= hands over nothing.
CMD ["sh", "-c", "mount --make-rshared / && exec /sbin/init"]
IMG
docker run -d --name tatu-e2e-bucket --hostname s3 --network $NET --network-alias s3 chrislusf/seaweedfs server -s3 -dir=/data >/dev/null

echo "== the old server"
server old
on 'tatu task user:create email:owner@tatu.test name:Owner <<<old-server-pass-1 >/dev/null'
signin owner@tatu.test old-server-pass-1 || fail "sign-in"
wait_on 60 'curl -sf -X PUT http://s3:8333/tatu-e2e' || fail "bucket"
on 'cat /root/jar.secret' >"$WORK/owner.secret"
create_apps
db shop-pg 'psql -qU "$POSTGRES_USER" -d "$POSTGRES_DB" -c "create table notes (id int); insert into notes select generate_series(1, 1000); create role web; grant select on notes to web"'
db shop-my 'MYSQL_PWD=$MYSQL_ROOT_PASSWORD mysql -uroot $MYSQL_DATABASE -e "create table notes (id int); insert into notes values (1), (2), (3)"'
db shop-ma 'MYSQL_PWD=$MARIADB_ROOT_PASSWORD mariadb -uroot $MARIADB_DATABASE -e "create table notes (id int); insert into notes values (1), (2), (3), (4)"'
db shop-mo 'mongosh --quiet -u $MONGO_INITDB_ROOT_USERNAME -p $MONGO_INITDB_ROOT_PASSWORD --eval "db.getSiblingDB(\"shop\").notes.insertMany([{}, {}, {}, {}, {}])"' >/dev/null
SETTINGS='{"endpoint":"http://s3:8333","bucket":"tatu-e2e","access_key":"e2e","secret_key":"e2e-secret-1234","at":"03:00","tz":"UTC","keep":7}'
api PUT backups "$SETTINGS" >/dev/null || fail "save settings"
on 'curl -sf -b /root/jar http://localhost:5150/api/backups/key' >"$WORK/tatu-backup.key"
# A deploy key and a known host, as a git app leaves them.
on 'cd /srv/tatu && runuser -u tatu -- sh -c "ssh-keygen -qt ed25519 -N \"\" -f keys/shop-key && echo git.example.com ssh-ed25519 AAAA >>.ssh/known_hosts"'
run_now || fail "run"
# As if each had failed its last restore test: the next run tests all five.
on "sqlite3 /srv/tatu/tatu.sqlite 'update backup_runs set tested = 0'"
run_now || fail "run with restore tests"
[[ $(api GET backups | jq '[.targets[] | select(.last.ok and .tested)] | length') == 5 ]] \
  && pass "five copies in the bucket, each one loaded by the restore test under the real unit" || fail "$(api GET backups | jq -c .targets)"
for a in $APPS; do rows "${a%:*}"; done >"$WORK/rows"
on 'cd /srv/tatu && sha256sum env/* keys/shop-key .ssh/known_hosts' >"$WORK/files"
on 'cat /srv/tatu/tatu.env' >"$WORK/old.env"
docker rm -fv tatu-e2e-old >/dev/null
echo "the old server is gone"

echo "== 1. install Tatu, put the saved key in place"
server new
docker cp -q "$WORK/tatu-backup.key" tatu-e2e-new:/root/tatu-backup.key
docker cp -q "$WORK/old.env" tatu-e2e-new:/root/old.env
on 'cd /root
  install -d -o tatu -g tatu -m 0700 /srv/tatu/keys
  install -o tatu -g tatu -m 0600 tatu-backup.key /srv/tatu/keys/_backup.age' && pass "key in place" || fail "key"
on 'tatu task user:create email:new@tatu.test name:New <<<new-server-pass-1 >/dev/null'
signin new@tatu.test new-server-pass-1 || fail "sign-in"

echo "== 2. the same bucket"
api PUT backups "$SETTINGS" >/dev/null && pass "saved" || fail "save settings"

echo "== 3. the old panel"
on 'tatu task backup:restore app:_panel' >"$WORK/panel.log" 2>&1 || { tail -5 "$WORK/panel.log"; fail "panel restore"; }
DIR=$(grep -o '/srv/tatu/20[^ ]*' "$WORK/panel.log" | tail -1)
on "cmp $DIR/tatu.env /root/old.env" && pass "the copy holds the old tatu.env" || fail "tatu.env"
on "set -e; cd /srv/tatu
  systemctl stop tatu
  rm -f tatu.sqlite-wal tatu.sqlite-shm
  cp -a $DIR/tatu.sqlite $DIR/env $DIR/keys $DIR/.ssh .
  systemctl start tatu"
wait_on 30 'curl -sf http://127.0.0.1:5150/' && pass "Tatu starts on the restored files" || fail "start after the swap"
on 'cat >/root/jar.secret' <"$WORK/owner.secret"
signin owner@tatu.test old-server-pass-1 && pass "the old server's user, password and authenticator work" || fail "old user"
[[ $(api GET backups | jq '[.targets[]] | length') == 5 ]] && pass "its apps and backup settings are listed" || fail "old apps"
on 'cd /srv/tatu && sha256sum env/* keys/shop-key .ssh/known_hosts' >"$WORK/files.new"
cmp "$WORK/files" "$WORK/files.new" && pass "variables, deploy keys and known hosts as on the old server" || fail "$(diff "$WORK/files" "$WORK/files.new")"

echo "== 4. deploy the databases, then backup:restore"
for a in $APPS; do
  on "tatu task deploy slug:${a%:*}" >"$WORK/deploy.log" 2>&1 && grep -q ' success' "$WORK/deploy.log" || { tail -5 "$WORK/deploy.log"; fail "deploy ${a%:*}"; }
done
healthy
db shop-pg 'psql -qU "$POSTGRES_USER" -d "$POSTGRES_DB" -c "create role web"'
for a in $APPS; do
  on "tatu task backup:restore app:${a%:*} <<<yes" >"$WORK/restore.log" 2>&1 || { tail -5 "$WORK/restore.log"; fail "restore ${a%:*}"; }
done
for a in $APPS; do rows "${a%:*}"; done >"$WORK/rows.new"
cmp "$WORK/rows" "$WORK/rows.new" && pass "rows as on the old server: $(xargs <"$WORK/rows.new")" || fail "rows: $(xargs <"$WORK/rows.new")"
run_now
[[ $(api GET backups | jq '[.targets[] | select(.last.ok)] | length') == 5 ]] && pass "and the next backup of all five works" || fail "$(api GET backups | jq -c .targets)"
echo "ALL PASS — $ART"
