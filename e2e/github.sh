#!/usr/bin/env bash
# End-to-end: the GitHub App against a fake GitHub (e2e/github_stub.py).
# Manifest -> created -> installed -> repo list -> create app -> deploy clones
# with the installation token -> one webhook deploys every app on the repo ->
# a deploy-key app moves to the GitHub App. Needs git, docker, curl, openssl,
# python3. Writes e2e/artifacts/github-<timestamp>.log.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
PORT=15151
GH_PORT=15152
APP_PORT=18081
ART="$ROOT/e2e/artifacts/github-$(date +%Y%m%d-%H%M%S).log"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART") 2>&1

export LOCO_ENV=development
export PORT DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
export TATU_GITHUB_API="http://127.0.0.1:$GH_PORT/api" TATU_GITHUB_WEB="http://127.0.0.1:$GH_PORT"
BIN="$ROOT/target/debug/tatu-cli"
GH="$WORK/gh"

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  [[ -n "${STUB_PID:-}" ]] && kill "$STUB_PID" 2>/dev/null || true
  for s in site old; do
    docker compose -p "$s" --project-directory "$WORK/apps/$s" down --rmi local -v >/dev/null 2>&1 || true
  done
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; for f in "$WORK"/logs/*.log "$WORK/stub.log" "$WORK/server.log"; do [[ -f $f ]] && { echo "--- $f"; cat "$f"; }; done; exit 1; }
commit() { git -C "$1" -c user.name=e2e -c user.email=e2e@tatu.test commit -qam "$2"; }
publish() { # publish <src> <owner/name>: push to the fake GitHub's bare repo
  git -C "$1" push -q "$GH/$2.git" main
  git -C "$GH/$2.git" update-server-info
}

echo "== build"
(cd "$ROOT" && cargo build -q)

echo "== fake GitHub"
mkdir -p "$GH/e2e"
openssl genrsa -traditional -out "$GH/key.pem" 2048 2>/dev/null
openssl rsa -in "$GH/key.pem" -pubout -out "$GH/pub.pem" 2>/dev/null
grep -q "BEGIN RSA PRIVATE KEY" "$GH/key.pem" || fail "key is not PKCS#1 like GitHub's"
for s in site old; do
  git init -q -b main "$WORK/$s"
  git init -q --bare "$GH/e2e/$s.git"
done
printf 'FROM mirror.gcr.io/library/nginx:alpine\nCOPY index.html /usr/share/nginx/html/index.html\n' > "$WORK/site/Dockerfile"
printf 'services:\n  web:\n    build: .\n    ports: ["127.0.0.1:%s:80"]\n' "$APP_PORT" > "$WORK/site/compose.yaml"
echo v1 > "$WORK/site/index.html"
printf 'services:\n  web:\n    image: mirror.gcr.io/library/nginx:alpine\n' > "$WORK/old/compose.yaml"
for s in site old; do
  git -C "$WORK/$s" add -A && commit "$WORK/$s" v1
  publish "$WORK/$s" "e2e/$s"
done
python3 "$ROOT/e2e/github_stub.py" "$GH_PORT" "$GH" >"$WORK/stub.log" 2>&1 &
STUB_PID=$!
for _ in $(seq 20); do curl -s "127.0.0.1:$GH_PORT/" >/dev/null && break; sleep 0.25; done
[[ $(curl -s -o /dev/null -w '%{http_code}' "127.0.0.1:$GH_PORT/e2e/site.git/HEAD") == 401 ]] \
  && pass "fake GitHub repo needs the token" || fail "fake GitHub repo is open"

echo "== start server"
"$BIN" db migrate >/dev/null
PW=$(openssl rand -hex 16)
"$BIN" task user:create email:e2e@tatu.test name:e2e password:"$PW" >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "localhost:$PORT/_ping" >/dev/null && break; sleep 0.5; done
curl -sf "localhost:$PORT/_ping" >/dev/null || { cat "$WORK/server.log"; fail "server did not start"; }

JAR="$WORK/cookies"
api() { # api <method> <path> [curl args...] -> body
  local m=$1 p=$2; shift 2
  curl -s -b "$JAR" -c "$JAR" -X "$m" "localhost:$PORT$p" "$@"
}
code() { # code <method> <path> [curl args...] -> status code
  local m=$1 p=$2; shift 2
  curl -s -o /dev/null -w '%{http_code}' -b "$JAR" -c "$JAR" -X "$m" "localhost:$PORT$p" "$@"
}
location() { curl -s -o /dev/null -w '%{redirect_url}' -b "$JAR" "localhost:$PORT$1"; }
hook() { # hook <path> <event> <secret> <body>
  local sig
  sig=$(printf '%s' "$4" | openssl dgst -sha256 -hmac "$3" | awk '{print $NF}')
  curl -s -X POST "localhost:$PORT$1" -H "X-GitHub-Event: $2" \
    -H "X-Hub-Signature-256: sha256=$sig" -H 'Content-Type: application/json' --data-binary "$4"
}
wait_deploy() { # wait_deploy <slug> -> final status of the newest deployment
  local s
  for _ in $(seq 180); do
    s=$(api GET /api/apps | jq -r --arg s "$1" '.[] | select(.slug == $s) | .deployments[0].status')
    [[ $s == success || $s == failed ]] && { echo "$s"; return; }
    sleep 1
  done
  echo timeout
}

[[ $(code GET /api/github) == 401 ]] && pass "signed out -> 401" || fail "github status open signed out"
. "$ROOT/e2e/signin.sh"
[[ $(signin "$JAR" "localhost:$PORT" e2e@tatu.test "$PW") == 204 ]] \
  && pass "sign in" || fail "sign in failed"

echo "== create the GitHub App (manifest flow)"
[[ $(api GET /api/github | jq -c .) == '{"connected":false,"manage_url":null,"account":null,"repos":null}' ]] && pass "not connected" || fail "connected before setup: $(api GET /api/github)"
[[ $(code GET '/api/github/manifest?origin=javascript:alert(1)') == 400 ]] && pass "bad origin -> 400" || fail "bad origin accepted"
M=$(api GET "/api/github/manifest?origin=http://localhost:$PORT")
ST=$(jq -r .action <<<"$M" | sed -n 's/.*?state=//p')
[[ $(jq -r .action <<<"$M") == "http://127.0.0.1:$GH_PORT/settings/apps/new?state=$ST" && ${#ST} == 32 ]] && pass "form posts to GitHub with a state" || fail "manifest action: $M"
MAN=$(jq -r .manifest <<<"$M")
[[ $(jq -r .hook_attributes.url <<<"$MAN") == http://hooks.localhost/hooks/_github ]] && pass "manifest webhook is /hooks/_github" || fail "manifest hook: $MAN"
[[ $(jq -r .redirect_url <<<"$MAN") == "http://localhost:$PORT/api/github/created" ]] && pass "manifest returns to Tatu" || fail "manifest redirect: $MAN"
[[ $(jq -c .default_permissions <<<"$MAN") == '{"contents":"read","metadata":"read"}' ]] && pass "manifest asks read-only" || fail "manifest permissions: $MAN"
[[ $(jq -c .default_events <<<"$MAN") == '["push"]' ]] && pass "manifest wants push events" || fail "manifest events: $MAN"
[[ $(code GET '/api/github/created?code=good-code&state=forged') == 400 ]] && pass "forged state -> 400" || fail "forged state accepted"
[[ $(code GET "/api/github/created?code=../x&state=$ST") == 400 ]] && pass "bad code -> 400" || fail "bad code accepted"
[[ $(code GET "/api/github/created?code=wrong&state=$ST") == 400 ]] && pass "refused code -> 400" || fail "refused code accepted"
[[ $(location "/api/github/created?code=good-code&state=$ST") == "http://127.0.0.1:$GH_PORT/apps/tatu-e2e/installations/new" ]] \
  && pass "created -> install page" || fail "created did not redirect to install"
grep -q "BEGIN RSA PRIVATE KEY" <<<"$(api GET /api/github)$(api GET /api/apps)" && fail "app key leaked" || pass "app key not served"

echo "== install it"
[[ $(code GET '/api/github/installed?installation_id=8') == 400 ]] && pass "foreign installation -> 400" || fail "foreign installation accepted"
[[ $(location '/api/github/installed?installation_id=7') == "http://localhost:$PORT/new" ]] && pass "installed -> /new" || fail "installed did not redirect"
[[ $(api GET /api/github | jq -c .) == "{\"connected\":true,\"manage_url\":\"http://127.0.0.1:$GH_PORT/apps/tatu-e2e/installations/new\",\"account\":\"e2e\",\"repos\":2}" ]] \
  && pass "connected, account e2e with 2 repos" || fail "not connected: $(api GET /api/github)"
[[ $(api GET /api/github/repos | jq -r '[.[].full_name] | join(",")') == e2e/old,e2e/site ]] \
  && pass "repos, last pushed first" || fail "repos: $(api GET /api/github/repos)"
[[ $(api GET '/api/github/branches?repo=e2e/site' | jq -c .) == '["main","dev"]' ]] && pass "branches" || fail "branches"
[[ $(code GET '/api/github/branches?repo=../../x') == 400 ]] && pass "bad repo name -> 400" || fail "bad repo name accepted"

echo "== new app from a repo deploys right away"
[[ $(code POST /api/apps -H 'Content-Type: application/json' -d '{"slug":"bad","branch":"main","source":{"kind":"github","repo":"e2e/site;rm"}}') != 200 ]] \
  && pass "bad GitHub repo refused" || fail "bad GitHub repo accepted"
api POST /api/apps -H 'Content-Type: application/json' -d '{"slug":"site","branch":"main","source":{"kind":"github","repo":"e2e/site"}}' >/dev/null
[[ $(wait_deploy site) == success ]] && pass "first deploy cloned with the token" || fail "first deploy"
[[ $(curl -s "localhost:$APP_PORT") == v1 ]] && pass "v1 served" || fail "v1 not served"
[[ $(api GET /api/apps/site/key | jq -r .public_key) == null ]] && pass "no deploy key made" || fail "deploy key made for GitHub App app"
grep -rq ghs_e2e "$WORK/logs" "$WORK/apps/site/.git/config" && fail "token leaked to log or .git/config" || pass "token not in logs or .git/config"

echo "== one webhook for every app"
echo v2 > "$WORK/site/index.html" && commit "$WORK/site" v2 && publish "$WORK/site" e2e/site
PUSH='{"ref":"refs/heads/main","repository":{"full_name":"E2E/Site"}}'
[[ $(hook /hooks/_github push wrong "$PUSH" | jq -r .deployment_ids) == null ]] && pass "wrong secret refused" || fail "wrong secret accepted"
[[ $(hook /hooks/_github push whsec-e2e '{"ref":"refs/heads/dev","repository":{"full_name":"e2e/site"}}' | jq -c .deployment_ids) == '[]' ]] \
  && pass "other branch deploys nothing" || fail "other branch deployed"
[[ $(hook /hooks/_github push whsec-e2e "$PUSH" | jq '.deployment_ids | length') == 1 ]] && pass "push -> one deploy" || fail "push did not enqueue"
[[ $(wait_deploy site) == success ]] && [[ $(curl -s "localhost:$APP_PORT") == v2 ]] && pass "v2 served" || fail "v2 not served"

echo "== deploy-key app moves to the GitHub App"
api POST /api/apps -H 'Content-Type: application/json' -d '{"slug":"old","branch":"main","repo_url":"git@github.com:e2e/old.git"}' >/dev/null
[[ -f "$WORK/keys/old" ]] && pass "old app has a deploy key" || fail "old app has no key"
OLD_SECRET=$(api GET /api/apps/old/secret | jq -r .webhook_secret)
api POST /api/apps -H 'Content-Type: application/json' -d '{"slug":"gone","branch":"main","repo_url":"git@github.com:e2e/gone.git"}' >/dev/null
[[ $(code POST /api/apps/gone/github) == 400 ]] && pass "repo without access -> 400" || fail "migrated a repo the app cannot read"
MIG=$(api POST /api/apps/old/github)
[[ $(jq -c .source <<<"$MIG") == '{"kind":"github","repo":"e2e/old"}' && $(jq -r .repo_url <<<"$MIG") == "http://127.0.0.1:$GH_PORT/e2e/old.git" ]] \
  && pass "migrated" || fail "migrate: $MIG"
[[ ! -e "$WORK/keys/old" ]] && pass "deploy key deleted" || fail "deploy key kept"
[[ $(hook /hooks/old push "$OLD_SECRET" '{"ref":"refs/heads/main"}' | jq -r .ignored) == "github app" ]] \
  && pass "old per-app hook ignored" || fail "old hook still deploys"
[[ $(hook /hooks/_github push whsec-e2e '{"ref":"refs/heads/main","repository":{"full_name":"e2e/old"}}' | jq '.deployment_ids | length') == 1 ]] \
  && pass "app webhook deploys it" || fail "app webhook skipped migrated app"
[[ $(wait_deploy old) == success ]] && pass "migrated app cloned with the token" || fail "migrated deploy"

echo "== all GitHub App checks passed"
