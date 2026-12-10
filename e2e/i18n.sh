for f in favicon.ico apple-touch-icon.png; do
  curl -sf "$URL/$f" -o "$ART/$f" && [[ $(file -b --mime-type "$ART/$f") == image/* ]] \
    && pass "$f" || fail "$f missing"
done
#!/usr/bin/env bash
# End-to-end: the panel speaks English and Portuguese. A headless browser signs
# in, switches the language on /conta, visits every screen and fails if one
# Portuguese word shows in English (or the reverse). A duplicate app name checks
# that backend error codes reach the screen translated.
# Needs agent-browser. Writes e2e/artifacts/i18n-<timestamp>/{run.log,<lang>-<page>.png}.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
ART="$ROOT/e2e/artifacts/i18n-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$ART"
exec > >(tee "$ART/run.log") 2>&1

export LOCO_ENV=development PORT=15161 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
BIN="$ROOT/target/debug/tatu-cli"
URL="http://localhost:$PORT"

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  agent-browser close >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT
pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; exit 1; }

echo "== build"
(cd "$ROOT" && cargo build -q && cd frontend && pnpm run build >/dev/null)

echo "== server"
cd "$ROOT"
"$BIN" db migrate >/dev/null
"$BIN" task app:create slug:demo repo:https://github.com/octocat/Hello-World.git branch:master >/dev/null
"$BIN" task user:create email:e2e@tatu.test name:e2e password:i18n-pass-123 >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done

PAGES=(/ /conta /novo /novo?git=gitlab /servidor /apps/demo /apps/demo/logs /apps/demo/terminal
  /apps/demo/variaveis /apps/demo/dominio /apps/demo/github /apps/demo/apagar)
# Words only one language uses. The language picker names both languages, so it is cut first.
PT_WORDS='[ãõçáéíóúê]|\b(nenhum|apagar|salvar|servidor|sair|conta|idioma|novo|variáveis|domínio|trocar|chave|aguardando|deixe)\b'
EN_WORDS='\b(sign out|server|account|language|delete|save|variables|domain|replace|waiting|leave)\b'

tour() { # lang, words that must not appear
  for page in "${PAGES[@]}"; do
    agent-browser open "$URL$page" >/dev/null
    sleep 1.5
    name=$(tr '/?=' '___' <<<"${page#/}"); name=${name:-apps}
    agent-browser screenshot "$ART/$1-$name.png" >/dev/null
    text=$(agent-browser get text body | sed 's/português//; s/English//')
    hit=$(grep -oiE "$2" <<<"$text" | sort -u | tr '\n' ' ' || true)
    [[ -z "$hit" ]] && pass "$1 $page" || fail "$1 $page shows: $hit"
  done
}

echo "== sign in"
agent-browser open "$URL/login" >/dev/null
agent-browser set viewport 390 844 >/dev/null
sleep 1.5
agent-browser screenshot "$ART/login-mobile.png" >/dev/null
agent-browser set viewport 1280 1000 >/dev/null
sleep 1
agent-browser screenshot "$ART/login.png" >/dev/null
[[ $(agent-browser eval 'document.querySelector("img").naturalWidth') -gt 0 ]] \
  && pass "login art loaded" || fail "login art missing"
for f in favicon.ico apple-touch-icon.png; do
  curl -sf "$URL/$f" -o "$ART/$f" && [[ $(file -b --mime-type "$ART/$f") == image/* ]] \
    && pass "$f" || fail "$f missing"
done
. "$ROOT/e2e/signin.sh"
browser_signin "$URL" e2e@tatu.test i18n-pass-123

echo "== english"
agent-browser open "$URL/conta" >/dev/null
agent-browser find text English click >/dev/null
sleep 1.5
[[ $(agent-browser eval 'document.documentElement.lang') == *en-US* ]] && pass "html lang en-US" || fail "html lang not en-US"
tour en "$PT_WORDS"

agent-browser open "$URL/novo" >/dev/null
sleep 1
agent-browser find text 'use another git' click >/dev/null
agent-browser fill 'input[name=slug]' demo >/dev/null
agent-browser fill 'input[name=repo_url]' https://github.com/octocat/Hello-World.git >/dev/null
agent-browser press Enter >/dev/null
sleep 1
agent-browser screenshot "$ART/en-error.png" >/dev/null
agent-browser get text body | grep -q 'There is already an app named: demo' \
  && pass "en backend error translated" || fail "en backend error not translated"

echo "== português"
agent-browser open "$URL/conta" >/dev/null
agent-browser find text português click >/dev/null
sleep 1.5
[[ $(agent-browser eval 'document.documentElement.lang') == *pt-BR* ]] && pass "html lang pt-BR" || fail "html lang not pt-BR"
tour pt "$EN_WORDS"

echo "screenshots: $ART"
echo "ALL PASSED"
