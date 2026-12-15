#!/usr/bin/env bash
# End-to-end: databases from a template. From the empty home, then from the
# "+ new database" button, creates one of each template and waits until each
# is healthy. Then an app on the `tatu` network writes to Postgres by slug,
# the row survives a redeploy of the database, the tunnel port listens only on
# 127.0.0.1, and deleting with volumes removes the data.
# Needs git, docker, caddy, agent-browser, jq, nc.
# Writes e2e/artifacts/templates-<timestamp>.{log,png}.
set -Eeuo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
ART="$ROOT/e2e/artifacts/templates-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART.log") 2>&1

export LOCO_ENV=development PORT=15162 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost:15163
BIN="$ROOT/target/debug/tatu-cli"
URL="http://localhost:$PORT"
DBS="e2e-pg:postgres e2e-my:mysql e2e-ma:mariadb e2e-mo:mongodb e2e-rd:redis"
APP=e2e-writer

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  [[ -n "${CADDY_PID:-}" ]] && kill "$CADDY_PID" 2>/dev/null || true
  agent-browser close >/dev/null 2>&1 || true
  for p in $APP $DBS; do docker compose -p "${p%%:*}" down -v >/dev/null 2>&1 || true; done
  rm -rf "$WORK"
}
trap cleanup EXIT
trap 'agent-browser screenshot "$ART-fail.png" >/dev/null 2>&1' ERR
pass() { echo "PASS $*"; }
fail() {
  echo "FAIL $*"
  agent-browser screenshot "$ART-fail.png" >/dev/null 2>&1 || true
  docker compose -p $APP logs 2>&1 | tail -10
  tail -15 "$WORK/server.log"
  exit 1
}
apps() { agent-browser eval "fetch('/api/apps').then((r) => r.text())" | jq -r 'fromjson'; }
# wait_ok <slug>: until the newest deploy of <slug> is success (fails on failed).
wait_ok() {
  local s
  for _ in $(seq 120); do
    s=$(apps | jq -r --arg s "$1" '.[] | select(.slug == $s) | .deployments[0].status // "none"')
    [[ $s == success ]] && return 0
    [[ $s == failed ]] && fail "$1 deploy failed"
    sleep 2
  done
  fail "$1 deploy timed out ($s)"
}
# create <slug> <template>: fill the open database form and submit.
create() {
  echo "creating $1"
  agent-browser wait 'form button[type=button]' >/dev/null
  agent-browser click "form button[value=$2]" >/dev/null
  agent-browser fill 'form input' "$1" >/dev/null
  [[ $1 == e2e-rd ]] && agent-browser screenshot "$ART-new.png" >/dev/null
  agent-browser press Enter >/dev/null
  agent-browser wait --fn "location.pathname === '/apps/$1/connection'" >/dev/null ||
    fail "$1: not on its connection tab"
}

echo "== build"
(cd "$ROOT" && cargo build -q && cd frontend && pnpm run build >/dev/null)

cd "$ROOT"
"$BIN" db migrate >/dev/null
"$BIN" task user:create email:e2e@tatu.test name:e2e password:templates-pass-123 >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done
agent-browser open "$URL/login" >/dev/null
agent-browser set viewport 1280 900 >/dev/null
agent-browser eval "localStorage.setItem('lang', 'en')" >/dev/null
. "$ROOT/e2e/signin.sh"
browser_signin "$URL" e2e@tatu.test templates-pass-123
TEMPLATES=$(agent-browser eval "fetch('/api/templates').then((r) => r.text())" | jq -r 'fromjson')
[[ $(jq length <<<"$TEMPLATES") == 5 ]] && pass "five templates listed" || fail "templates: $TEMPLATES"

echo "== empty home: database tile creates Postgres"
agent-browser find text 'new database' click >/dev/null
create e2e-pg postgres

echo "== list button creates the other four"
for pair in ${DBS#e2e-pg:postgres }; do
  agent-browser open "$URL/" >/dev/null
  # deploying cards above stream logs and push the button down, so click it in the DOM
  B="[...document.querySelectorAll('button')].find((b) => b.textContent === '+ new database')"
  agent-browser wait --fn "!!$B" >/dev/null
  agent-browser eval "$B.click()" >/dev/null
  create "${pair%%:*}" "${pair##*:}"
done
for pair in $DBS; do wait_ok "${pair%%:*}" && pass "${pair##*:} healthy"; done

echo "== redis password stays out of argv"
rd() { docker compose -p e2e-rd exec -T "$@"; }
RD_PW=$(rd db printenv REDISCLI_AUTH)
docker inspect -f '{{json .Config.Cmd}}' "$(docker compose -p e2e-rd ps -q db)" | grep -qF "$RD_PW" \
  && fail "redis password in argv" || pass "redis password not in argv"
[[ $(rd -e REDISCLI_AUTH= db redis-cli ping 2>&1) == *NOAUTH* ]] && pass "redis needs its password" || fail "redis open without password"
[[ $(rd db redis-cli config get appendonly | tail -1) == yes ]] && pass "redis appendonly on" || fail "redis appendonly off"

echo "== connection tab"
agent-browser open "$URL/apps/e2e-pg/connection" >/dev/null
agent-browser wait 'pre' >/dev/null
PG_URL=$(apps | jq -r '.[] | select(.slug == "e2e-pg") | .database.url')
TUNNEL=$(apps | jq -r '.[] | select(.slug == "e2e-pg") | .database.tunnel_port')
[[ $PG_URL == postgres://e2e_pg:*@e2e-pg:5432/e2e_pg ]] && pass "url: $(sed 's/:[^:@]*@/:***@/' <<<"$PG_URL")" || fail "url: $PG_URL"
agent-browser get text body | grep -q '••••••••@e2e-pg' && pass "password masked on screen" || fail "password not masked"
agent-browser get text body | grep -q "127.0.0.1:$TUNNEL" && pass "tunnel command shown" || fail "no tunnel command"
agent-browser screenshot "$ART.png" >/dev/null

echo "== palette on a database"
agent-browser press Control+k >/dev/null
sleep 0.4
P=$(agent-browser get text dialog)
grep -q Connection <<<"$P" && ! grep -q Domain <<<"$P" && pass "palette offers connection, not domain" || fail "palette: $P"
agent-browser press Escape >/dev/null

echo "== crafted slug link"
[[ $(curl -s -o /dev/null -w '%{http_code}' "$URL/apps/x%2F..%2F..%2Fsession%2Fkey%3F") == 404 ]] \
  && pass "server refuses a slug with ../" || fail "server served a slug with ../"
agent-browser open "$URL/apps/x%3Fy" >/dev/null
agent-browser wait --text 'Not Found' >/dev/null && pass "slug with ? shows not found" || fail "crafted slug rendered the app page"
agent-browser press Control+Shift+d >/dev/null
sleep 0.4
[[ $(agent-browser eval "document.querySelector('dialog').open") == true ]] \
  && pass "deploy shortcut asks for an app instead of using the crafted slug" || fail "deploy shortcut used the crafted slug"
agent-browser press Escape >/dev/null

echo "== tunnel port: 127.0.0.1 only"
nc -z 127.0.0.1 "$TUNNEL" && pass "127.0.0.1:$TUNNEL listens" || fail "tunnel port closed"
BOUND=$(docker compose -p e2e-pg port db 5432)
[[ $BOUND == 127.0.0.1:* ]] && pass "published on $BOUND" || fail "published on $BOUND"

echo "== app on the tatu network writes by slug"
git init -q -b main "$WORK/src"
cat >"$WORK/src/compose.yaml" <<'EOF'
services:
  web:
    image: postgres:17
    command: ["sh", "-c", "psql \"$$DATABASE_URL\" -c 'create table if not exists t (x int); insert into t values (1)' && exec sleep infinity"]
    environment:
      DATABASE_URL: ${DATABASE_URL:?}
    networks: [tatu, default]
networks:
  tatu:
    external: true
EOF
git -C "$WORK/src" add -A && git -C "$WORK/src" -c user.name=e2e -c user.email=e2e@tatu.test commit -qm v1
git clone -q --bare "$WORK/src" "$WORK/repo.git"
"$BIN" task app:create slug:$APP repo:"$WORK/repo.git" branch:main >/dev/null
mkdir -p "$WORK/env"
echo "DATABASE_URL=$PG_URL" >"$WORK/env/$APP.env"
OUT=$("$BIN" task deploy slug:$APP 2>/dev/null | grep '^deployment ')
grep -q ' success ' <<<"$OUT" && pass "app deployed" || fail "app deploy: $OUT"
rows() { docker compose -p e2e-pg exec -T db psql -U e2e_pg -d e2e_pg -tAc 'select count(*) from t'; }
[[ $(rows) == 1 ]] && pass "row written through the tatu network" || fail "rows: $(rows)"

echo "== redeploy keeps the data"
agent-browser eval "fetch('/api/apps/e2e-pg/deploy', { method: 'POST' }).then((r) => r.status)" >/dev/null
sleep 3
wait_ok e2e-pg
[[ $(rows) == 1 ]] && pass "row still there after redeploy" || fail "rows after redeploy: $(rows)"

echo "== delete with volumes"
# Deleting reloads Caddy without the app's site.
caddy run >"$WORK/caddy.log" 2>&1 &
CADDY_PID=$!
for _ in $(seq 20); do curl -sf localhost:2019/config/ >/dev/null && break; sleep 0.5; done
VOL=$(docker volume ls -q --filter label=com.docker.compose.project=e2e-pg)
[[ -n $VOL ]] && pass "volume $VOL exists" || fail "no volume"
S=$(agent-browser eval "fetch('/api/apps/e2e-pg', { method: 'DELETE', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ volumes: true }) }).then((r) => r.status)")
[[ $S == 204 ]] && pass "deleted" || fail "delete: $S"
[[ -z $(docker volume ls -q --filter label=com.docker.compose.project=e2e-pg) ]] && pass "volume gone" || fail "volume left"
[[ ! -e $WORK/env/e2e-pg.env ]] && pass ".env gone" || fail ".env left"

echo "screenshots: $ART.png $ART-new.png"
echo "ALL PASSED"
