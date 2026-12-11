#!/usr/bin/env bash
# End-to-end: the GitLab OAuth connection against a fake GitLab
# (e2e/gitlab_stub.py). Connect -> authorize -> project list -> create app
# (webhook added on GitLab) -> deploy clones with the access token, which
# refreshes and rotates -> X-Gitlab-Token push deploys -> delete removes the
# webhook -> disconnect.
# Needs git, docker, caddy, curl, jq, openssl, python3.
# Writes e2e/artifacts/gitlab-<timestamp>.log.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
PORT=15161
GL_PORT=15162
APP_PORT=18082
GLB="http://127.0.0.1:$GL_PORT"
ART="$ROOT/e2e/artifacts/gitlab-$(date +%Y%m%d-%H%M%S).log"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART") 2>&1

export LOCO_ENV=development
export PORT DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
export TATU_CADDY_GLOBAL="http_port 18881"
BIN="$ROOT/target/debug/tatu-cli"
GL="$WORK/gl"

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  [[ -n "${STUB_PID:-}" ]] && kill "$STUB_PID" 2>/dev/null || true
  [[ -n "${CADDY_PID:-}" ]] && kill "$CADDY_PID" 2>/dev/null || true
  docker compose -p site --project-directory "$WORK/apps/site" down --rmi local -v >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; for f in "$WORK"/logs/*.log "$WORK/stub.log" "$WORK/server.log"; do [[ -f $f ]] && { echo "--- $f"; cat "$f"; }; done; exit 1; }
commit() { git -C "$1" -c user.name=e2e -c user.email=e2e@tatu.test commit -qam "$2"; }
publish() {
  git -C "$WORK/site" push -q "$GL/e2e/site.git" main
  git -C "$GL/e2e/site.git" update-server-info
}
stub() { curl -s "$GLB/_state"; }

echo "== build"
(cd "$ROOT" && cargo build -q)

echo "== fake GitLab"
mkdir -p "$GL/e2e"
git init -q -b main "$WORK/site"
git init -q --bare "$GL/e2e/site.git"
printf 'FROM mirror.gcr.io/library/nginx:alpine\nCOPY index.html /usr/share/nginx/html/index.html\n' > "$WORK/site/Dockerfile"
printf 'services:\n  web:\n    build: .\n    ports: ["127.0.0.1:%s:80"]\n' "$APP_PORT" > "$WORK/site/compose.yaml"
echo v1 > "$WORK/site/index.html"
git -C "$WORK/site" add -A && commit "$WORK/site" v1 && publish
python3 "$ROOT/e2e/gitlab_stub.py" "$GL_PORT" "$GL" "http://localhost:$PORT/api/gitlab/callback" >"$WORK/stub.log" 2>&1 &
STUB_PID=$!
for _ in $(seq 20); do curl -s "$GLB/_state" >/dev/null && break; sleep 0.25; done
[[ $(curl -s -o /dev/null -w '%{http_code}' "$GLB/e2e/site.git/HEAD") == 401 ]] \
  && pass "fake GitLab repo needs the token" || fail "fake GitLab repo is open"

echo "== start server"
"$BIN" db migrate >/dev/null
PW=$(openssl rand -hex 16)
"$BIN" task user:create email:e2e@tatu.test name:e2e password:"$PW" >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "localhost:$PORT/_ping" >/dev/null && break; sleep 0.5; done
curl -sf "localhost:$PORT/_ping" >/dev/null || fail "server did not start"

JAR="$WORK/cookies"
api() { local m=$1 p=$2; shift 2; curl -s -b "$JAR" -c "$JAR" -X "$m" "localhost:$PORT$p" "$@"; }
code() { local m=$1 p=$2; shift 2; curl -s -o /dev/null -w '%{http_code}' -b "$JAR" -c "$JAR" -X "$m" "localhost:$PORT$p" "$@"; }
post() { api POST "$1" -H 'Content-Type: application/json' -d "$2"; }
hook() { # hook <token> <event> <body>
  curl -s -o "$WORK/hook" -w '%{http_code}' -X POST "localhost:$PORT/hooks/site" -H "X-Gitlab-Token: $1" \
    -H "X-Gitlab-Event: $2" -H 'Content-Type: application/json' --data-binary "$3"
}
wait_deploy() {
  local s
  for _ in $(seq 180); do
    s=$(api GET /api/apps | jq -r --arg s "$1" '.[] | select(.slug == $s) | .deployments[0].status')
    [[ $s == success || $s == failed ]] && { echo "$s"; return; }
    sleep 1
  done
  echo timeout
}

[[ $(code GET /api/gitlab) == 401 ]] && pass "signed out -> 401" || fail "gitlab status open signed out"
. "$ROOT/e2e/signin.sh"
[[ $(signin "$JAR" "localhost:$PORT" e2e@tatu.test "$PW") == 204 ]] && pass "sign in" || fail "sign in failed"

echo "== connect"
[[ $(api GET /api/gitlab | jq -c .) == '{"connected":false,"username":null,"base_url":null}' ]] && pass "not connected" || fail "connected before setup"
CONNECT="{\"base_url\":\"$GLB/\",\"client_id\":\"cid-e2e\",\"secret\":\"csec-e2e\",\"origin\":\"http://localhost:$PORT\"}"
[[ $(code POST /api/gitlab -H 'Content-Type: application/json' -d "$(jq -c '.base_url="http://evil.test"' <<<"$CONNECT")") == 400 ]] \
  && pass "plain http GitLab -> 400" || fail "plain http GitLab accepted"
[[ $(code POST /api/gitlab -H 'Content-Type: application/json' -d "$(jq -c '.origin="javascript:alert(1)"' <<<"$CONNECT")") == 400 ]] \
  && pass "bad origin -> 400" || fail "bad origin accepted"
AUTH=$(post /api/gitlab "$CONNECT" | jq -r .authorize_url)
STATE=$(sed -E 's/.*[?&]state=([^&]+).*/\1/' <<<"$AUTH")
[[ $AUTH == "$GLB/oauth/authorize?client_id=cid-e2e&redirect_uri=http%3A%2F%2Flocalhost%3A$PORT%2Fapi%2Fgitlab%2Fcallback&response_type=code&state=$STATE&scope=api+read_repository" && ${#STATE} -ge 32 ]] \
  && pass "authorize url" || fail "authorize url: $AUTH"
[[ $(code GET "/api/gitlab/callback?code=good-code&state=forged") == 400 ]] && pass "wrong state -> 400" || fail "wrong state accepted"
[[ $(code GET "/api/gitlab/callback?code=bad-code&state=$STATE") == 400 ]] && pass "refused code -> 400" || fail "refused code accepted"
[[ $(curl -s -o /dev/null -w '%{redirect_url}' -b "$JAR" "localhost:$PORT/api/gitlab/callback?code=good-code&state=$STATE") == "http://localhost:$PORT/new?git=gitlab" ]] \
  && pass "callback -> /new?git=gitlab" || fail "callback did not redirect"
[[ $(api GET /api/gitlab | jq -c .) == "{\"connected\":true,\"username\":\"e2e\",\"base_url\":\"$GLB\"}" ]] && pass "connected as @e2e" || fail "not connected: $(api GET /api/gitlab)"
[[ $(code GET "/api/gitlab/callback?code=good-code&state=$STATE") == 400 ]] && pass "state used once" || fail "state replayed"
grep -q "csec-e2e\|glrt_" <<<"$(api GET /api/gitlab)$(api GET /api/apps)" && fail "secret leaked" || pass "secret and tokens not served"

echo "== projects"
[[ $(api GET /api/gitlab/repos | jq -r '[.[].full_name] | join(",")') == e2e/site,e2e/sub/old ]] && pass "projects, subgroups too" || fail "repos: $(api GET /api/gitlab/repos)"
[[ $(api GET '/api/gitlab/branches?repo=e2e/site' | jq -c .) == '["main","dev"]' ]] && pass "branches" || fail "branches"
[[ $(code GET '/api/gitlab/branches?repo=../../x') == 400 ]] && pass "bad repo name -> 400" || fail "bad repo name accepted"
[[ $(stub | jq .refreshes) -ge 2 ]] && pass "expired token refreshed, refresh token rotated" || fail "no refresh: $(stub)"

echo "== new app"
[[ $(code POST /api/apps -H 'Content-Type: application/json' -d '{"slug":"bad","branch":"main","source":{"kind":"gitlab","repo":"e2e/site;rm"}}') != 200 ]] \
  && pass "bad GitLab repo refused" || fail "bad GitLab repo accepted"
[[ $(code POST /api/apps -H 'Content-Type: application/json' -d '{"slug":"locked","branch":"main","source":{"kind":"gitlab","repo":"other/locked"}}') == 400 ]] \
  && [[ $(api GET /api/apps | jq '[.[] | select(.slug == "locked")] | length') == 0 ]] \
  && pass "webhook refused -> app not kept" || fail "app kept without its webhook"
post /api/apps '{"slug":"site","branch":"main","source":{"kind":"gitlab","repo":"e2e/site"}}' >/dev/null
SECRET=$(api GET /api/apps/site/secret | jq -r .webhook_secret)
[[ $(stub | jq -c '.hooks[-1] | [.project, .url, .token == $s, .push_events]' --arg s "$SECRET") == '["e2e/site","http://hooks.localhost/hooks/site",true,true]' ]] \
  && pass "push webhook added on GitLab with the app secret" || fail "hook: $(stub | jq -c .hooks)"
[[ $(wait_deploy site) == success ]] && pass "first deploy cloned with the token" || fail "first deploy"
[[ $(curl -s "localhost:$APP_PORT") == v1 ]] && pass "v1 served" || fail "v1 not served"
[[ $(api GET /api/apps | jq -r '.[] | select(.slug == "site") | .repo_url') == "$GLB/e2e/site.git" ]] && pass "repo_url" || fail "repo_url"
[[ $(api GET /api/apps/site/key | jq -r .public_key) == null ]] && pass "no deploy key made" || fail "deploy key made"
grep -rq "glat_\|glrt_" "$WORK/logs" "$WORK/apps/site/.git/config" && fail "token leaked to log or .git/config" || pass "token not in logs or .git/config"

echo "== push"
echo v2 > "$WORK/site/index.html" && commit "$WORK/site" v2 && publish
PUSH='{"ref":"refs/heads/main"}'
[[ $(hook wrong "Push Hook" "$PUSH") == 401 ]] && pass "wrong token -> 401" || fail "wrong token accepted"
[[ $(hook "$SECRET" "Tag Push Hook" "$PUSH") == 200 && $(jq -r .ignored "$WORK/hook") == event ]] && pass "other event ignored" || fail "other event deployed"
[[ $(hook "$SECRET" "Push Hook" '{"ref":"refs/heads/dev"}') == 200 && $(jq -r .ignored "$WORK/hook") == branch ]] && pass "other branch ignored" || fail "other branch deployed"
[[ $(hook "$SECRET" "Push Hook" "$PUSH") == 202 ]] && pass "push -> deploy" || fail "push did not enqueue"
[[ $(wait_deploy site) == success && $(curl -s "localhost:$APP_PORT") == v2 ]] && pass "v2 served" || fail "v2 not served"

echo "== delete"
# Deleting reloads Caddy without the app's site.
caddy run >"$WORK/caddy.log" 2>&1 &
CADDY_PID=$!
for _ in $(seq 20); do curl -sf localhost:2019/config/ >/dev/null && break; sleep 0.5; done
[[ $(code DELETE /api/apps/site -H 'Content-Type: application/json' -d '{}') == 204 ]] && pass "app deleted" || fail "delete"
[[ $(stub | jq '[.hooks[] | select(.project == "e2e/site")] | length') == 0 ]] \
  && pass "push webhook removed from GitLab" || fail "hook left: $(stub | jq -c .hooks)"

echo "== disconnect"
[[ $(code DELETE /api/gitlab) == 200 ]] && pass "disconnect" || fail "disconnect"
[[ $(api GET /api/gitlab | jq .connected) == false ]] && pass "not connected" || fail "still connected"
[[ $(api GET /api/gitlab/repos | jq -r .description) == gitlab_not_connected ]] && pass "repos -> gitlab_not_connected" || fail "repos: $(api GET /api/gitlab/repos)"

echo "== all GitLab checks passed"
