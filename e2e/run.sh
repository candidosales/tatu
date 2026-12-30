#!/usr/bin/env bash
# End-to-end: signed GitHub webhook -> git clone/fetch -> docker compose up,
# then the web API: session sign-in, CSRF, .env editing, manual deploy, live log,
# domains through a real Caddy, deploy keys, secret rotation and server checks. Needs git, docker, caddy, curl, openssl. Writes e2e/artifacts/<timestamp>.log.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
PORT=15150
APP_PORT=18080
CADDY_PORT=18880
SLUG=e2e-whoami
ART="$ROOT/e2e/artifacts/$(date +%Y%m%d-%H%M%S).log"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART") 2>&1

export LOCO_ENV=development
export PORT DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
export TATU_CADDY_GLOBAL="http_port $CADDY_PORT"
BIN="$ROOT/target/debug/tatu-cli"

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  [[ -n "${CADDY_PID:-}" ]] && kill "$CADDY_PID" 2>/dev/null || true
  docker rm -f tatu-e2e-open >/dev/null 2>&1 || true
  docker compose -p "$SLUG" --project-directory "$WORK/apps/$SLUG" down --rmi local -v >/dev/null 2>&1 || true
  docker volume rm "${SLUG}_data" >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; for f in "$WORK"/logs/*.log; do [[ -f $f ]] && { echo "--- $f"; cat "$f"; }; done; exit 1; }

echo "== build"
(cd "$ROOT" && cargo build -q)

echo "== fixture repo"
git init -q -b main "$WORK/src"
cat > "$WORK/src/Dockerfile" <<'DOCKER'
FROM mirror.gcr.io/library/nginx:alpine
COPY index.html /usr/share/nginx/html/index.html
DOCKER
cat > "$WORK/src/compose.yaml" <<COMPOSE
services:
  web:
    build: .
    ports: ["127.0.0.1:$APP_PORT:80"]
    environment:
      GREETING: \${GREETING:-none}
    command: ["sh", "-c", "echo \$\$GREETING > /usr/share/nginx/html/env.txt && exec nginx -g 'daemon off;'"]
    volumes: ["data:/data"]
volumes:
  data:
COMPOSE
echo v1 > "$WORK/src/index.html"
git -C "$WORK/src" add -A && git -C "$WORK/src" -c user.name=e2e -c user.email=e2e@tatu.test commit -qm v1
git clone -q --bare "$WORK/src" "$WORK/repo.git"

echo "== migrate + create app"
"$BIN" db migrate >/dev/null
OUT=$("$BIN" task app:create slug:$SLUG repo:"$WORK/repo.git" branch:main)
SECRET=$(echo "$OUT" | sed -n 's/^secret: //p')
grep -q '^deploy key: ssh-ed25519 ' <<<"$OUT" && pass "cli prints deploy key" || fail "no deploy key in: $OUT"
[[ ${#SECRET} -eq 40 ]] && pass "secret generated" || fail "no secret in: $OUT"
"$BIN" task app:create slug:'../evil' repo:"$WORK/repo.git" branch:main >/dev/null 2>&1 \
  && fail "bad slug accepted" || pass "bad slug rejected"
"$BIN" task app:create slug:evil repo:'ext::sh -c touch% /tmp/pwned' branch:main >/dev/null 2>&1 \
  && fail "ext:: repo accepted" || pass "ext:: repo rejected"
"$BIN" task app:create slug:evil2 repo:"$WORK/repo.git" branch:'--upload-pack=x' >/dev/null 2>&1 \
  && fail "option-like branch accepted" || pass "option-like branch rejected"

echo "== start caddy (admin API only, Tatu loads the config)"
caddy run >"$WORK/caddy.log" 2>&1 &
CADDY_PID=$!
for _ in $(seq 20); do curl -sf localhost:2019/config/ >/dev/null && break; sleep 0.5; done
curl -sf localhost:2019/config/ >/dev/null || { cat "$WORK/caddy.log"; fail "caddy did not start"; }

echo "== start server"
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "localhost:$PORT/_ping" >/dev/null && break; sleep 0.5; done
curl -sf "localhost:$PORT/_ping" >/dev/null || { cat "$WORK/server.log"; fail "server did not start"; }

hook() { # hook <event> <body> [secret]
  local sig
  sig=$(printf '%s' "$2" | openssl dgst -sha256 -hmac "${3:-$SECRET}" | awk '{print $NF}')
  curl -s -o /dev/stderr -w '%{http_code}' -X POST "localhost:$PORT/hooks/$SLUG" \
    -H "X-GitHub-Event: $1" -H "X-Hub-Signature-256: sha256=$sig" \
    -H 'Content-Type: application/json' --data-binary "$2" 2>/dev/null
}
hook_form() { # GitHub's default content type: the JSON goes in a `payload` field
  local body sig
  body="payload=$(jq -rn --arg p "$1" '$p|@uri')"
  sig=$(printf '%s' "$body" | openssl dgst -sha256 -hmac "$SECRET" | awk '{print $NF}')
  curl -s -o /dev/stderr -w '%{http_code}' -X POST "localhost:$PORT/hooks/$SLUG" \
    -H "X-GitHub-Event: push" -H "X-Hub-Signature-256: sha256=$sig" \
    -H 'Content-Type: application/x-www-form-urlencoded' --data-binary "$body" 2>/dev/null
}
wait_for() { # wait_for <text>
  for _ in $(seq 120); do [[ $(curl -s "localhost:$APP_PORT" || true) == "$1" ]] && return 0; sleep 1; done
  return 1
}

echo "== webhook auth"
[[ $(hook push '{"ref":"refs/heads/main"}' wrong-secret) == 401 ]] && pass "wrong secret -> 401" || fail "wrong secret not 401"
[[ $(curl -s -o /dev/null -w '%{http_code}' -X POST "localhost:$PORT/hooks/$SLUG" -d '{}') == 401 ]] \
  && pass "unsigned -> 401" || fail "unsigned not 401"
[[ $(curl -s -o /dev/null -w '%{http_code}' -X POST "localhost:$PORT/hooks/nope" -d '{}') == 401 ]] \
  && pass "unknown slug -> 401" || fail "unknown slug not 401"
[[ $(hook ping '{"zen":"hi"}') == 200 ]] && pass "ping -> 200" || fail "ping not 200"
[[ $(hook push '{"ref":"refs/heads/other"}') == 200 ]] && pass "other branch ignored" || fail "other branch not ignored"

echo "== first deploy"
[[ $(hook push '{"ref":"refs/heads/main"}') == 202 ]] && pass "push -> 202" || fail "push not 202"
wait_for v1 && pass "v1 served" || fail "v1 not served"

echo "== redeploy after push"
echo v2 > "$WORK/src/index.html"
git -C "$WORK/src" -c user.name=e2e -c user.email=e2e@tatu.test commit -qam v2
git -C "$WORK/src" push -q "$WORK/repo.git" main
[[ $(hook_form '{"ref":"refs/heads/main"}') == 202 ]] && pass "form-encoded push -> 202" || fail "form-encoded push not 202"
wait_for v2 && pass "v2 served" || fail "v2 not served"

echo "== web API"
PW=$(openssl rand -hex 16)
"$BIN" task user:create email:e2e@tatu.test name:e2e password:"$PW" >/dev/null
JAR="$WORK/cookies"
api() { # api <method> <path> [curl args...] -> status code, body on stderr
  local m=$1 p=$2; shift 2
  curl -s -o /dev/stderr -w '%{http_code}' -b "$JAR" -c "$JAR" -X "$m" "localhost:$PORT$p" "$@" 2>/dev/null
}
[[ $(api GET /api/apps) == 401 ]] && pass "signed out -> 401" || fail "signed out not 401"
[[ $(api POST /api/session -H 'Content-Type: application/json' -d '{"email":"e2e@tatu.test","password":"wrong"}') == 401 ]] \
  && pass "wrong password -> 401" || fail "wrong password not 401"
. "$ROOT/e2e/signin.sh"
[[ $(signin "$JAR" "localhost:$PORT" e2e@tatu.test "$PW") == 204 ]] \
  && pass "sign in with code -> 204" || fail "sign in failed"
grep -q HttpOnly "$JAR" && pass "session cookie is HttpOnly" || fail "session cookie not HttpOnly"
[[ $(api POST /api/apps/$SLUG/deploy -H 'Origin: https://evil.example' -H 'Sec-Fetch-Site: cross-site') == 403 ]] \
  && pass "cross-site POST -> 403" || fail "cross-site POST not 403"
curl -s -b "$JAR" "localhost:$PORT/api/apps" | grep -q "\"slug\":\"$SLUG\"" && pass "apps listed" || fail "apps not listed"
curl -s -b "$JAR" "localhost:$PORT/api/apps" | grep -q "$SECRET" && fail "webhook secret listed" || pass "webhook secret not listed"
[[ $(curl -s -b "$JAR" "localhost:$PORT/api/apps/$SLUG/secret") == "{\"webhook_secret\":\"$SECRET\"}" ]] \
  && pass "secret revealed on request" || fail "secret not revealed"
LOGS=$(curl -sN -b "$JAR" --max-time 5 "localhost:$PORT/api/apps/$SLUG/logs" || true)
grep -q 'web-1' <<<"$LOGS" && pass "app logs streamed" || fail "app logs not streamed: $LOGS"
[[ $(api PUT /api/apps/$SLUG/env -H 'Content-Type: text/plain' --data-binary 'GREETING=v3') == 204 ]] \
  && pass "env saved" || fail "env not saved"
[[ $(curl -s -b "$JAR" "localhost:$PORT/api/apps/$SLUG/env") == GREETING=v3 ]] && pass "env read back" || fail "env read back"
[[ $(stat -c %a "$WORK/env/$SLUG.env" 2>/dev/null || stat -f %Lp "$WORK/env/$SLUG.env") == 600 ]] \
  && pass "env file is 0600" || fail "env file mode"
ID=$(curl -s -b "$JAR" -X POST "localhost:$PORT/api/apps/$SLUG/deploy" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
[[ -n $ID ]] && pass "manual deploy #$ID queued" || fail "manual deploy not queued"
STREAM=$(curl -sN -b "$JAR" --max-time 300 "localhost:$PORT/api/deployments/$ID/log")
grep -q 'docker compose' <<<"$STREAM" && pass "log streamed" || fail "log not streamed: $STREAM"
grep -A1 '^event: end' <<<"$STREAM" | grep -q 'data: success' && pass "stream ends with success" || fail "no end event: $STREAM"
for _ in $(seq 30); do [[ $(curl -s "localhost:$APP_PORT/env.txt" || true) == v3 ]] && break; sleep 1; done
[[ $(curl -s "localhost:$APP_PORT/env.txt") == v3 ]] && pass ".env reached the app" || fail ".env not applied"
echo "== domains via caddy"
domain() { api PUT /api/apps/$SLUG/domain -H 'Content-Type: application/json' -d "$1"; }
via_caddy() { curl -s -H "Host: $1" "localhost:$CADDY_PORT$2"; }
[[ $(domain "{\"domain\":\"e2e.localhost\",\"port\":$PORT,\"https\":false}") == 400 ]] \
  && pass "tatu's own port refused" || fail "tatu's own port accepted"
[[ $(domain '{"domain":"e2e.localhost","port":2019,"https":false}') == 400 ]] \
  && pass "caddy admin port refused" || fail "caddy admin port accepted"
[[ $(domain '{"domain":"x.localhost {\n}\n:80 {","port":8080,"https":false}') == 400 ]] \
  && pass "caddyfile injection refused" || fail "caddyfile injection accepted"
[[ $(domain '{"domain":"e2e.localhost","port":null,"https":false}') == 400 ]] \
  && pass "domain without port refused" || fail "domain without port accepted"
[[ $(domain "{\"domain\":\"e2e.localhost\",\"port\":$APP_PORT,\"https\":false}") == 204 ]] \
  && pass "domain saved" || fail "domain not saved"
[[ $(via_caddy e2e.localhost /) == v2 ]] && pass "app served through caddy" || fail "app not served through caddy"
[[ $(curl -s -o /dev/null -w '%{http_code}' -H 'Host: hooks.localhost' -X POST "localhost:$CADDY_PORT/hooks/$SLUG" -d '{}') == 401 ]] \
  && pass "hooks proxied" || fail "hooks not proxied"
[[ $(curl -s -o /dev/null -w '%{http_code}' -H 'Host: hooks.localhost' "localhost:$CADDY_PORT/api/apps") == 404 ]] \
  && pass "panel not exposed on hooks site" || fail "panel exposed on hooks site"
health() { curl -s -o /dev/null -w '%{http_code}' -H 'Host: hooks.localhost' "localhost:$CADDY_PORT/health"; }
[[ $(health) == 200 ]] && pass "public /health -> 200" || fail "public /health: $(health)"
[[ $(domain "{\"domain\":\"hooks.localhost\",\"port\":$APP_PORT,\"https\":false}") == 400 ]] \
  && pass "caddy rejection -> 400" || fail "caddy rejection not 400"
grep -q e2e.localhost "$TATU_CADDYFILE" && [[ ! -e $WORK/Caddyfile.next ]] \
  && pass "live caddyfile kept after rejection" || fail "caddyfile changed after rejection"
curl -s -b "$JAR" "localhost:$PORT/api/apps" | grep -q '"domain":"e2e.localhost"' \
  && pass "db kept after rejection" || fail "db changed after rejection"
[[ $(via_caddy e2e.localhost /) == v2 ]] && pass "still served after rejection" || fail "not served after rejection"
rm "$TATU_CADDYFILE"
"$BIN" task caddy:sync >/dev/null && grep -q e2e.localhost "$TATU_CADDYFILE" \
  && pass "caddy:sync rewrites caddyfile" || fail "caddy:sync"
[[ $(domain '{"domain":null,"port":null,"https":true}') == 204 ]] && pass "domain removed" || fail "domain not removed"
[[ $(via_caddy e2e.localhost /) != v2 ]] && pass "app no longer served" || fail "app still served"
cat "$TATU_CADDYFILE"

echo "== github: deploy keys, clone check, secret rotation"
create() { api POST /api/apps -H 'Content-Type: application/json' -d "{\"slug\":\"$1\",\"repo_url\":\"$2\",\"branch\":\"$3\"}"; }
[[ $(create e2e-key "$WORK/repo.git" main) == 201 ]] && pass "app created over API" || fail "app not created"
[[ $(create e2e-key "$WORK/repo.git" main) == 400 ]] && pass "duplicate app -> 400" || fail "duplicate app not 400"
KEY=$(curl -s -b "$JAR" "localhost:$PORT/api/apps/e2e-key/key")
grep -q '"public_key":"ssh-ed25519 ' <<<"$KEY" && pass "public key served" || fail "no public key: $KEY"
[[ $(stat -c %a "$WORK/keys/e2e-key" 2>/dev/null || stat -f %Lp "$WORK/keys/e2e-key") == 600 ]] \
  && pass "private key is 0600" || fail "private key mode"
[[ $(stat -c %a "$WORK/keys" 2>/dev/null || stat -f %Lp "$WORK/keys") == 700 ]] && pass "keys dir is 0700" || fail "keys dir mode"
CHECK=$(curl -s -b "$JAR" -X POST "localhost:$PORT/api/apps/e2e-key/check")
grep -q "\"ok\":true,\"message\":\"$(git -C "$WORK/repo.git" rev-parse main)\"" <<<"$CHECK" \
  && pass "clone check returns branch commit" || fail "clone check: $CHECK"
create e2e-nobranch "$WORK/repo.git" nope >/dev/null
grep -q '"ok":false' <<<"$(curl -s -b "$JAR" -X POST "localhost:$PORT/api/apps/e2e-nobranch/check")" \
  && pass "missing branch reported" || fail "missing branch not reported"
create e2e-private git@github.com:candidosales/tatu.git main >/dev/null
T0=$SECONDS
grep -q "key_refused" <<<"$(curl -s -b "$JAR" --max-time 30 -X POST "localhost:$PORT/api/apps/e2e-private/check")" \
  && (( SECONDS - T0 < 25 )) && pass "unauthorized ssh repo fails without hanging" || fail "ssh check hung or passed"
NEWKEY=$(curl -s -b "$JAR" -X POST "localhost:$PORT/api/apps/e2e-key/key")
[[ $NEWKEY != "$KEY" ]] && grep -q ssh-ed25519 <<<"$NEWKEY" && pass "key rotated" || fail "key not rotated"
cat "$WORK"/keys/*.pub >/dev/null
grep -q "PRIVATE KEY" <<<"$KEY$NEWKEY$(curl -s -b "$JAR" "localhost:$PORT/api/apps")" \
  && fail "private key leaked" || pass "private key never served"
curl -s -b "$JAR" "localhost:$PORT/api/apps" | grep -q "\"webhook_url\":\"http://hooks.localhost/hooks/$SLUG\"" \
  && pass "webhook url listed" || fail "webhook url missing"
OLD=$SECRET
SECRET=$(curl -s -b "$JAR" -X POST "localhost:$PORT/api/apps/$SLUG/secret" | sed -n 's/.*"webhook_secret":"\([^"]*\)".*/\1/p')
[[ ${#SECRET} -eq 40 && $SECRET != "$OLD" ]] && pass "secret rotated" || fail "secret not rotated"
[[ $(hook ping '{"zen":"hi"}' "$OLD") == 401 ]] && pass "old secret -> 401" || fail "old secret still works"
[[ $(hook ping '{"zen":"hi"}') == 200 ]] && pass "new secret -> 200" || fail "new secret refused"

echo "== server checks"
docker run -d --rm --name tatu-e2e-open -p 18081:80 nginx:alpine >/dev/null
SERVER=$(curl -s -b "$JAR" "localhost:$PORT/api/server")
echo "$SERVER"
grep -q '"level":"ok","code":"docker"' <<<"$SERVER" && pass "docker check" || fail "docker check"
grep -q '"level":"ok","code":"caddy"' <<<"$SERVER" && pass "caddy check" || fail "caddy check"
grep -q '"code":"disk' <<<"$SERVER" && pass "disk check" || fail "disk check"
grep -q '"code":"port_open","args":\["tatu-e2e-open","18081"\]' <<<"$SERVER" \
  && grep -q '127.0.0.1:18081:80' <<<"$SERVER" && pass "public container port flagged with fix" || fail "public port not flagged"
grep -q "port_open[^}]*$SLUG" <<<"$SERVER" && fail "loopback port flagged" || pass "loopback port not flagged"
docker rm -f tatu-e2e-open >/dev/null

echo "== deployment log"
cat "$WORK"/logs/*.log | grep '^\$ '

echo "== terminal"
COOKIE=$(awk 'NF >= 7 {printf "%s=%s; ", $6, $7}' "$JAR")
term() { node "$ROOT/e2e/terminal.mjs" "ws://localhost:$PORT/api/apps/$SLUG/terminal?service=$1" "$2" "$3" "${4:-}"; }
[[ $(curl -s -b "$JAR" "localhost:$PORT/api/apps/$SLUG/services" | jq -c 'map([.name, .state])') == '[["web","running"]]' ]] && pass "running services listed" || fail "services"
OUT=$(term web "$COOKIE" 'stty size; echo TATU_$((6*7)); exit')
grep -q '31 97' <<<"$OUT" && pass "terminal takes the browser's size" || fail "size: $OUT"
grep -q 'TATU_42' <<<"$OUT" && pass "shell runs inside the container" || fail "shell: $OUT"
[[ $(term nope "$COOKIE" true) == ERROR ]] && pass "unknown service refused" || fail "unknown service opened"
[[ $(term web "" true) == ERROR ]] && pass "terminal needs sign-in" || fail "terminal open without sign-in"
[[ $(term web "$COOKIE" true http://localhost:9999) == ERROR ]] && pass "terminal refuses another origin" || fail "cross-site terminal opened"

echo "== delete apps"
[[ $(domain "{\"domain\":\"e2e.localhost\",\"port\":$APP_PORT,\"https\":false}") == 204 ]] \
  && [[ $(via_caddy e2e.localhost /) == v2 ]] && pass "served before delete" || fail "domain not restored"
remove() { api DELETE "/api/apps/$1" -H 'Content-Type: application/json' -d "{\"volumes\":$2}"; }
[[ $(remove nope false) == 404 ]] && pass "unknown app -> 404" || fail "unknown app delete not 404"
[[ $(remove e2e-key false) == 204 ]] && [[ ! -e "$WORK/keys/e2e-key" && ! -e "$WORK/keys/e2e-key.pub" ]] \
  && pass "never-deployed app deleted with its key" || fail "never-deployed app delete"
[[ $(remove "$SLUG" false) == 204 ]] && pass "deployed app deleted" || fail "deployed app delete"
[[ -z $(docker ps -aq --filter "label=com.docker.compose.project=$SLUG") ]] && pass "containers gone" || fail "containers left"
docker volume inspect "${SLUG}_data" >/dev/null 2>&1 && pass "volume kept" || fail "volume deleted without asking"
[[ $(via_caddy e2e.localhost /) != v2 ]] && ! grep -q e2e.localhost "$TATU_CADDYFILE" \
  && pass "caddy site gone" || fail "caddy still serves deleted app"
[[ ! -e "$WORK/apps/$SLUG" && ! -e "$WORK/env/$SLUG.env" && -z $(command ls "$WORK/logs") ]] \
  && pass "code, env and logs gone" || fail "files left: $(command ls -R "$WORK/apps" "$WORK/env" "$WORK/logs")"
curl -s -b "$JAR" "localhost:$PORT/api/apps" | grep -q "\"slug\":\"$SLUG\"" && fail "app still listed" || pass "app not listed"
[[ $(hook push '{"ref":"refs/heads/main"}') == 401 ]] && pass "deleted app's hook -> 401" || fail "deleted app's hook still works"

[[ $(api DELETE /api/session) == 204 && $(api GET /api/apps) == 401 ]] && pass "sign out ends session" || fail "sign out"

echo "== /health with Tatu dead"
kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null || true
SERVER_PID=
[[ $(health) == 502 ]] && pass "Tatu dead -> 502" || fail "Tatu dead: $(health)"

echo "ALL PASSED"
