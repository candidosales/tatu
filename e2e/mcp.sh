#!/usr/bin/env bash
# End-to-end: a coding agent drives Tatu over MCP. curl speaks streamable HTTP to
# /mcp with the token from /account: lists tools, deploys a local test repo, follows
# the build log until the container answers, reads its output, and checks that a
# missing or rotated token gets 401. No tool touches .env.
# Needs git, docker, agent-browser, jq, sqlite3, python3.
# Writes e2e/artifacts/mcp-<timestamp>/{run.log,mcp.jsonl,conta.png}: every MCP request and response.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
ART="$ROOT/e2e/artifacts/mcp-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$ART"
exec > >(tee "$ART/run.log") 2>&1

export LOCO_ENV=development PORT=15163 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
BIN="$ROOT/target/debug/tatu-cli"
URL="http://localhost:$PORT"
SLUG=mcpdemo

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  agent-browser close >/dev/null 2>&1 || true
  docker compose -p $SLUG down --rmi local >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT
pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; grep -E "ERROR|panicked" "$WORK/server.log" | tail -5; exit 1; }

N=0
rpc() { # rpc <key> <method> [params] -> status; response in $WORK/res, both appended to mcp.jsonl
  N=$((N + 1))
  local req status
  req=$(jq -cn --argjson id $N --arg m "$2" --argjson p "${3:-null}" '{jsonrpc: "2.0", id: $id, method: $m, params: ($p // {})}')
  status=$(curl -s -o "$WORK/res" -w '%{http_code}' -X POST "$URL/mcp" \
    -H "Authorization: Bearer $1" -H 'Content-Type: application/json' \
    -H 'Accept: application/json, text/event-stream' -H 'MCP-Protocol-Version: 2025-06-18' -d "$req")
  jq -cn --argjson req "$req" --arg status "$status" --rawfile res "$WORK/res" \
    '{request: $req, status: ($status | tonumber), response: ($res | fromjson? // $res)}' >>"$ART/mcp.jsonl"
  echo "$status"
}
call() { # call <tool> [args] -> tool text; isError in $WORK/err
  [[ $(rpc "$KEY" tools/call "$(jq -cn --arg n "$1" --argjson a "${2:-null}" '{name: $n, arguments: ($a // {})}')") == 200 ]] \
    || fail "$1: $(cat "$WORK/res")"
  jq -r '.result.isError // false' "$WORK/res" >"$WORK/err"
  jq -r '.result.content[0].text' "$WORK/res"
}

echo "== build"
(cd "$ROOT" && cargo build -q && cd frontend && pnpm run build >/dev/null)

echo "== fixture app"
git init -q -b main "$WORK/src"
printf 'FROM mirror.gcr.io/library/alpine\nCMD ["sh", "-c", "while true; do echo hello from mcp; sleep 2; done"]\n' >"$WORK/src/Dockerfile"
printf 'services:\n  web:\n    build: .\n' >"$WORK/src/compose.yaml"
git -C "$WORK/src" add -A && git -C "$WORK/src" -c user.name=e2e -c user.email=e2e@t.test commit -qm v1
git clone -q --bare "$WORK/src" "$WORK/repo.git"

echo "== server"
cd "$ROOT"
"$BIN" db migrate >/dev/null
"$BIN" task app:create slug:$SLUG repo:"$WORK/repo.git" branch:main >/dev/null
"$BIN" task user:create email:e2e@tatu.test name:e2e password:mcp-pass-123 >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done

echo "== token from /account"
agent-browser open "$URL/login" >/dev/null
agent-browser set viewport 1280 1000 >/dev/null
agent-browser eval "localStorage.setItem('lang', 'pt')" >/dev/null
. "$ROOT/e2e/signin.sh"
browser_signin "$URL" e2e@tatu.test mcp-pass-123
agent-browser open "$URL/account" >/dev/null
agent-browser wait --text 'mcpServers' >/dev/null
agent-browser screenshot "$ART/account.png" >/dev/null
KEY=$(agent-browser eval "fetch('/api/session').then((r) => r.json()).then((s) => s.api_key)" | tr -d '"')
[[ $KEY == lo-* ]] && pass "token shown on /account" || fail "token: $KEY"
agent-browser get text body | grep -q "$KEY" && fail "full token on screen" || pass "token masked on screen"

echo "== auth"
[[ $(rpc "" initialize '{}') == 401 ]] && pass "no token -> 401" || fail "no token: $(cat "$WORK/res")"
[[ $(rpc lo-wrong initialize '{}') == 401 ]] && pass "wrong token -> 401" || fail "wrong token accepted"

echo "== handshake"
[[ $(rpc "$KEY" initialize '{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"e2e","version":"1"}}') == 200 ]] \
  && jq -e '.result.capabilities.tools' "$WORK/res" >/dev/null && pass "initialize" || fail "initialize: $(cat "$WORK/res")"
rpc "$KEY" tools/list >/dev/null
TOOLS=$(jq -r '[.result.tools[].name] | sort | join(" ")' "$WORK/res")
[[ $TOOLS == "app_status container_logs deploy deployment_log list_apps list_cron_jobs run_cron_job" ]] && pass "tools: $TOOLS" || fail "tools: $TOOLS"
grep -qi '\.env\|env_' "$WORK/res" && fail "a tool mentions .env" || pass "no .env tool"

echo "== deploy over MCP"
call list_apps | jq -e --arg s $SLUG '.[] | select(.slug == $s)' >/dev/null && pass "list_apps has $SLUG" || fail "list_apps"
D=$(call deploy "{\"slug\":\"$SLUG\"}")
ID=$(jq -r .id <<<"$D")
[[ $(jq -r .trigger <<<"$D") == mcp ]] && pass "deploy $ID queued, trigger mcp" || fail "deploy: $D"
for _ in $(seq 120); do
  STATUS=$(call deployment_log "{\"id\":$ID}" | jq -r .status 2>/dev/null || true)
  [[ $STATUS == success || $STATUS == failed ]] && break
  sleep 2
done
[[ $STATUS == success ]] && pass "deployment_log reaches success" || fail "deployment ended $STATUS"
call deployment_log "{\"id\":$ID}" | grep -q 'docker compose' && pass "build log returned" || fail "no build log"
for _ in $(seq 10); do call container_logs "{\"slug\":\"$SLUG\",\"tail\":5}" | grep -q 'hello from mcp' && break; sleep 1; done
call container_logs "{\"slug\":\"$SLUG\",\"tail\":5}" | grep -q 'hello from mcp' && pass "container_logs shows the app" || fail "container_logs"
call app_status "{\"slug\":\"$SLUG\"}" | grep -qi 'running\|Up ' && pass "app_status shows it running" || fail "app_status"
call deploy '{"slug":"nope"}' >/dev/null
[[ $(cat "$WORK/err") == true ]] && pass "unknown app is a tool error" || fail "unknown app not an error"

echo "== cron over MCP"
sqlite3 "$WORK/tatu.sqlite" "insert into cron_jobs (created_at, updated_at, title, path, schedule, timezone, enabled, app_id) select datetime(), datetime(), 'ping', '/', '0 3 * * *', 'UTC', 1, id from apps where slug = '$SLUG'"
CRON=$(call list_cron_jobs "{\"slug\":\"$SLUG\"}" | jq -r '.[0].id')
[[ $CRON =~ ^[0-9]+$ ]] && pass "list_cron_jobs has the job" || fail "list_cron_jobs"
call run_cron_job "{\"id\":$CRON}" | jq -e '.trigger == "manual" and (.ms | type == "number")' >/dev/null \
  && pass "run_cron_job returns the run" || fail "run_cron_job"

echo "== rotate"
OLD=$KEY
KEY=$(agent-browser eval "fetch('/api/session/key', { method: 'POST' }).then((r) => r.json()).then((s) => s.api_key)" | tr -d '"')
[[ $KEY == lo-* && $KEY != "$OLD" ]] && pass "new token" || fail "rotate: $KEY"
[[ $(rpc "$OLD" tools/list) == 401 ]] && pass "old token -> 401" || fail "old token still works"
[[ $(rpc "$KEY" tools/list) == 200 ]] && pass "new token works" || fail "new token refused"

echo "artifacts: $ART"
echo "ALL PASSED"
