#!/usr/bin/env bash
# End-to-end: the panel speaks 10 languages. A headless browser signs in,
# switches the language from the top-bar menu, visits every screen and fails if
# an English word leaks into another language (or Portuguese into English).
# Arabic must render right to left. A duplicate app name checks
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

PAGES=(/ /account /new /new?git=gitlab /server /apps/demo /apps/demo/logs /apps/demo/terminal
  /apps/demo/variables /apps/demo/domain /apps/demo/github /apps/demo/delete)
# Words only one language uses.
PT_WORDS='[ãõçáéíóúê]|\b(nenhum|apagar|salvar|servidor|sair|conta|idioma|novo|variáveis|domínio|trocar|chave|aguardando|deixe)\b'
EN_WORDS='\b(sign out|server|account|language|delete|save|variables|domain|replace|waiting|leave)\b'

switch() { # lang: pick it from the top-bar menu
  agent-browser open "$URL/" >/dev/null
  sleep 1
  agent-browser click '[popovertarget=lang-menu]' >/dev/null
  sleep 0.5
  agent-browser screenshot "$ART/menu-before-$1.png" >/dev/null
  agent-browser click "#lang-menu button[lang=$1]" >/dev/null
  sleep 1.5
}

tour() { # lang, words that must not appear
  for page in "${PAGES[@]}"; do
    agent-browser open "$URL$page" >/dev/null
    sleep 1.5
    name=$(tr '/?=' '___' <<<"${page#/}"); name=${name:-apps}
    agent-browser screenshot "$ART/$1-$name.png" >/dev/null
    text=$(agent-browser get text body)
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

msg() { # lang, key: a string from the locale file
  grep -m1 -E "^ +$2: '" "$ROOT/frontend/src/locales/$1.ts" | cut -d"'" -f2
}

for l in en ar es fr de pt ja zh tr ru; do
  echo "== $l"
  switch "$l"
  locale=$(msg "$l" locale)
  [[ $(agent-browser eval 'document.documentElement.lang') == *"$locale"* ]] && pass "$l html lang $locale" || fail "$l html lang not $locale"
  want=ltr; [[ $l == ar ]] && want=rtl
  [[ $(agent-browser eval 'document.documentElement.dir') == *$want* ]] && pass "$l dir $want" || fail "$l dir not $want"
  case $l in
    en) tour en "$PT_WORDS" ;;
    pt) tour pt "$EN_WORDS" ;;
    # Narrower list: "server", "domain" and "variables" are also German, French or Spanish.
    *) tour "$l" '\b(sign out|account|language|delete|save|replace|waiting|leave|new app)\b' ;;
  esac

  agent-browser open "$URL/new" >/dev/null
  sleep 1
  agent-browser find text "$(msg "$l" otherGit)" click >/dev/null
  agent-browser fill 'input[name=slug]' demo >/dev/null
  agent-browser fill 'input[name=repo_url]' https://github.com/octocat/Hello-World.git >/dev/null
  agent-browser press Enter >/dev/null
  sleep 1
  agent-browser screenshot "$ART/$l-error.png" >/dev/null
  agent-browser get text body | grep -qF "$(msg "$l" app_exists): demo" \
    && pass "$l backend error translated" || fail "$l backend error not translated"
done

echo "screenshots: $ART"
echo "ALL PASSED"
