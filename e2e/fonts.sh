#!/usr/bin/env bash
# Font bytes per page. A headless browser signs in, visits every screen (and the ⌘K palette) in a
# Latin, Cyrillic, Arabic and CJK language, waits for document.fonts.ready and
# records each font file the page loaded with its size. Screenshots go next to
# it so two runs can be pixel-diffed with e2e/fonts_diff.py.
# Usage: e2e/fonts.sh [label]. Needs agent-browser.
# Writes e2e/artifacts/fonts-<label>-<timestamp>/{run.log,fonts.tsv,<lang>-<page>.png}.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
ART="$ROOT/e2e/artifacts/fonts-${1:-run}-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$ART"
exec > >(tee "$ART/run.log") 2>&1

export LOCO_ENV=development PORT=15163 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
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

echo "== build"
(cd "$ROOT" && cargo build -q && cd frontend && pnpm run build >/dev/null)

echo "== server"
cd "$ROOT"
"$BIN" db migrate >/dev/null
"$BIN" task app:create slug:demo repo:https://github.com/octocat/Hello-World.git branch:master >/dev/null
"$BIN" task user:create email:e2e@tatu.test name:e2e password:fonts-pass-123 >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done

. "$ROOT/e2e/signin.sh"
agent-browser open "$URL/login" >/dev/null
agent-browser set viewport 1280 1000 >/dev/null
agent-browser wait 'input[type=email]' >/dev/null
agent-browser wait --fn 'document.fonts.status === "loaded"' >/dev/null
agent-browser screenshot "$ART/en-login.png" >/dev/null
browser_signin "$URL" e2e@tatu.test fonts-pass-123

PAGES=(/ /account /new /server /server/alerts /apps/demo /apps/demo/logs /apps/demo/variables
  /apps/demo/terminal /apps/demo/domain /apps/demo/cron /apps/demo/connection /apps/demo/github /apps/demo/delete)
# Every font file the page fetched, deduplicated by name: "<file>\t<bytes>".
FONTS='[...new Map(performance.getEntriesByType("resource").filter(e => /\.woff2/.test(e.name)).map(e => [e.name.split("/").pop(), e.encodedBodySize])).entries()].map(([n, b]) => n + "\t" + b).join("\n")'

printf 'lang\tpage\tfont\tbytes\n' >"$ART/fonts.tsv"
for l in en pt ru ar ja; do
  echo "== $l"
  agent-browser eval "localStorage.setItem('lang', '$l')" >/dev/null
  for page in "${PAGES[@]}"; do
    agent-browser open "$URL$page" >/dev/null
    agent-browser wait --fn 'document.fonts.status === "loaded"' >/dev/null
    sleep 1
    name=$(tr '/' '_' <<<"${page#/}"); name=${name:-apps}
    agent-browser screenshot "$ART/$l-$name.png" >/dev/null
    agent-browser eval "$FONTS" | tr -d '"' | sed 's/\\t/\t/g; s/\\n/\n/g' |
      while IFS=$'\t' read -r font bytes; do
        [[ -n "$font" ]] && printf '%s\t%s\t%s\t%s\n' "$l" "$page" "$font" "$bytes"
      done >>"$ART/fonts.tsv"
    echo "$l $page $(awk -F'\t' -v l="$l" -v p="$page" '$1==l && $2==p {s+=$4} END {print s+0}' "$ART/fonts.tsv") bytes"
  done
  agent-browser open "$URL/" >/dev/null
  agent-browser wait --fn 'document.fonts.status === "loaded"' >/dev/null
  agent-browser press Meta+k >/dev/null
  sleep 1
  agent-browser screenshot "$ART/$l-palette.png" >/dev/null
done

echo "== bytes per page (average)"
awk -F'\t' 'NR>1 {s[$1]+=$4; n[$1 FS $2]=1} END {for (k in n) {split(k, a, FS); c[a[1]]++} for (l in s) printf "%s\t%d\n", l, s[l]/c[l]}' "$ART/fonts.tsv" | sort
echo "artifact: $ART"
