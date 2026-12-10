#!/usr/bin/env bash
# End-to-end: the logs tab renders an app's ANSI-coloured output as clean rows.
# An app prints tracing (meilisearch-style), Strapi and error lines; a headless
# browser signs in, opens the logs tab and checks no escape codes leak.
# Needs git, docker, agent-browser. Writes e2e/artifacts/logs-<timestamp>.{log,png}.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
STAMP=$(date +%Y%m%d-%H%M%S)
ART="$ROOT/e2e/artifacts/logs-$STAMP"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART.log") 2>&1

export LOCO_ENV=development PORT=15160 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
BIN="$ROOT/target/debug/tatu-cli"
URL="http://localhost:$PORT"

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  agent-browser close >/dev/null 2>&1 || true
  docker compose -p logview down --rmi local >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT
pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; exit 1; }

echo "== build"
(cd "$ROOT" && cargo build -q && cd frontend && pnpm run build >/dev/null)

echo "== fixture app"
git init -q -b main "$WORK/src"
cat > "$WORK/src/emit.sh" <<'EMIT'
#!/bin/sh
E=$(printf '\033')
ts() { date -u +%Y-%m-%dT%H:%M:%S.000000Z; }
req() { echo "$E[2m$(ts)$E[0m $E[32m INFO$E[0m $E[1mHTTP request$E[0m$E[1m{$E[0m$E[3mmethod$E[0m$E[2m=$E[0m$1 $E[3mroute$E[0m$E[2m=$E[0m$2 $E[3muser_agent$E[0m$E[2m=$E[0mnode $E[3mstatus_code$E[0m$E[2m=$E[0m$3$E[1m}$E[0m$E[2m:$E[0m $E[2mmeilisearch$E[0m$E[2m:$E[0m close $E[3mtime.busy$E[0m$E[2m=$E[0m654µs"; }
while true; do
  req POST /multi-search 200
  req GET /health 200
  echo "$E[2m$(ts)$E[0m $E[33m WARN$E[0m $E[1mHTTP request$E[0m $E[3mroute$E[0m$E[2m=$E[0m/indexes $E[3mstatus_code$E[0m$E[2m=$E[0m403 $E[3merror$E[0m$E[2m=$E[0mThe provided API key is invalid."
  echo "$E[2m$(ts)$E[0m $E[31mERROR$E[0m $E[2mtracing_actix_web::middleware$E[0m$E[2m:$E[0m Error encountered while processing the incoming HTTP request: ResponseError { code: 403, message: \"The provided API key is invalid.\", error_code: \"invalid_api_key\", error_type: \"auth\", error_link: \"https://docs.meilisearch.com/errors#invalid_api_key\" }"
  echo "[$(date -u '+%Y-%m-%d %H:%M:%S').920] http: GET /api/posts?fields[0]=id&fields[1]=title&fields[2]=slug&fields[3]=excerpt&fields[4]=content&pagination[start]=0&pagination[limit]=3&sort[0]=publishedIn%3Adesc&populate[image][fields][0]=id&populate[image][fields][1]=url&populate[postAuthors][fields][0]=id&populate[postAuthors][populate][image][fields][0]=id (80 ms) 200"
  echo "listening on :3000"
  sleep 3
done
EMIT
chmod +x "$WORK/src/emit.sh"
printf 'FROM mirror.gcr.io/library/alpine\nCOPY emit.sh /emit.sh\nCMD ["/emit.sh"]\n' > "$WORK/src/Dockerfile"
printf 'services:\n  search:\n    build: .\n' > "$WORK/src/compose.yaml"
git -C "$WORK/src" add -A && git -C "$WORK/src" -c user.name=e2e -c user.email=e2e@t.test commit -qm v1
git clone -q --bare "$WORK/src" "$WORK/repo.git"

echo "== server + deploy"
cd "$ROOT"
"$BIN" db migrate >/dev/null
"$BIN" task app:create slug:logview repo:"$WORK/repo.git" branch:main >/dev/null
"$BIN" task user:create email:e2e@tatu.test name:e2e password:logview-pass-123 >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done
agent-browser open "$URL/" >/dev/null
agent-browser set viewport 1280 720 >/dev/null
agent-browser eval "localStorage.setItem('lang', 'pt')" >/dev/null
. "$ROOT/e2e/signin.sh"
browser_signin "$URL" e2e@tatu.test logview-pass-123
agent-browser eval "fetch('/api/apps/logview/deploy', { method: 'POST' }).then((r) => r.status)" >/dev/null
for _ in $(seq 120); do docker compose -p logview ps -q 2>/dev/null | grep -q . && break; sleep 1; done
sleep 5

echo "== browser"
agent-browser open "$URL/apps/logview/logs" >/dev/null
sleep 5
TEXT=$(agent-browser get text body)
agent-browser screenshot "$ART.png" >/dev/null
GAP=$(agent-browser eval "(() => { const b = document.querySelector('.bg-term'); return b.scrollHeight > b.clientHeight ? Math.round(b.scrollHeight - b.scrollTop - b.clientHeight) : 'short' })()")
echo "bottom gap: $GAP"
LEFT=$(agent-browser eval "Math.round(innerHeight - document.querySelector('.bg-term').getBoundingClientRect().bottom)")
(( LEFT >= 0 && LEFT <= 40 )) && pass "box ends at the window bottom ($LEFT px left)" || fail "box does not fill the window ($LEFT px left)"
[[ "$GAP" == 0 ]] && pass "opens at the newest line" || fail "not at the bottom (gap $GAP)"

grep -q '\[0m\|\[2m\|\[32m' <<<"$TEXT" && fail "ANSI codes leaked" || pass "no ANSI codes in page"
grep -q 'search-1  |' <<<"$TEXT" && fail "docker prefix shown" || pass "docker prefix stripped"
grep -Eq '[0-9]+ erros? ↓' <<<"$TEXT" && pass "error counter shown" || fail "no error counter"
grep -Eq '[0-9]+ avisos? ↓' <<<"$TEXT" && pass "warning counter shown" || fail "no warning counter"
grep -q 'ERROR' <<<"$TEXT" && grep -q 'WARN' <<<"$TEXT" && grep -q 'HTTP' <<<"$TEXT" \
  && pass "levels in their column" || fail "levels missing"
agent-browser fill 'input[placeholder=filtrar]' multi-search >/dev/null
sleep 0.5
FILTERED=$(agent-browser get text body)
grep -q 'invalid_api_key' <<<"$FILTERED" && fail "filter kept other lines" || pass "filter hides other lines"
BOX="document.querySelector('.bg-term').getBoundingClientRect()"
WIDE=$(agent-browser eval "Math.round($BOX.width)")
agent-browser fill 'input[placeholder=filtrar]' ' ' >/dev/null
agent-browser click '[aria-label=Expandir]' >/dev/null
sleep 0.5
agent-browser screenshot "$ART-full.png" >/dev/null
FULL=$(agent-browser eval "Math.round($BOX.width) + ' ' + Math.round($BOX.bottom) + ' ' + innerWidth + ' ' + innerHeight")
read -r FW FB VW VH <<<"${FULL//\"/}"
(( FW == VW && FB == VH )) && pass "expand fills the screen (${FW}x${FB})" || fail "expand did not fill ($FULL)"
agent-browser press Escape >/dev/null
sleep 0.3
BACK=$(agent-browser eval "Math.round($BOX.width)")
[[ "$BACK" == "$WIDE" ]] && pass "Esc shrinks back (${BACK}px)" || fail "Esc left it at ${BACK}px, was ${WIDE}px"
echo "screenshot: $ART.png $ART-full.png"
echo "ALL PASSED"
