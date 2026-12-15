#!/usr/bin/env bash
# End-to-end: Tatu works on a phone. On an emulated iPhone 12, every page:
# every visible control takes a tap 21 px from its centre (a 44 px target),
# nothing scrolls sideways, and fields are 16 px so iOS doesn't zoom on focus.
# Needs agent-browser. Writes e2e/artifacts/phone-<timestamp>/{run.log,*.png}.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
ART="$ROOT/e2e/artifacts/phone-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$ART"
exec > >(tee "$ART/run.log") 2>&1

export LOCO_ENV=development PORT=15168 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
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
fail() { echo "FAIL $*"; agent-browser screenshot "$ART/fail.png" >/dev/null 2>&1 || true; exit 1; }

echo "== build"
(cd "$ROOT" && cargo build -q && cd frontend && pnpm run build >/dev/null)

echo "== server"
cd "$ROOT"
"$BIN" db migrate >/dev/null
"$BIN" task app:create slug:demo repo:https://github.com/octocat/Hello-World.git branch:master >/dev/null
"$BIN" task user:create email:e2e@tatu.test name:e2e password:phone-pass-123 >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done

. "$ROOT/e2e/signin.sh"
agent-browser set device "iPhone 12" >/dev/null
browser_signin "$URL" e2e@tatu.test phone-pass-123
agent-browser eval "localStorage.setItem('lang', 'en')" >/dev/null

shot() { agent-browser screenshot "$ART/$1.png" >/dev/null; }
# Every visible control: a tap 21 px from its centre in each direction lands on it.
# Prints the ones that miss as "WxH label (where it landed)".
small='[...document.querySelectorAll("a[href],button,summary,input:not([type=checkbox]):not([type=radio]),textarea,select,label:has(> input)")]
  .filter(e => e.offsetParent && getComputedStyle(e).visibility != "hidden")
  .flatMap(e => { const r = e.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2
    if (y < 22 || y > innerHeight - 22 || x < 22 || x > screen.width - 22) return []
    const miss = [[0,-21],[0,21],[-21,0],[21,0]].map(([dx,dy]) => document.elementFromPoint(x+dx, y+dy)).find(h => !h || !(e.contains(h) || h.contains(e) || h.closest("label") == e.closest("label") && e.closest("label")))
    return miss === undefined ? [] : [`${Math.round(r.width)}x${Math.round(r.height)} ${(e.textContent || e.getAttribute("aria-label") || e.type).trim().slice(0, 20)} (hits ${miss?.tagName} ${(miss?.textContent||"").trim().slice(0,14)})`] })
  .join(" | ")'
# innerWidth grows to fit overflowing content under phone emulation; screen.width doesn't.
wide='document.documentElement.scrollWidth > screen.width ? document.documentElement.scrollWidth : 0'
# Controls past the screen edge must sit in something that scrolls sideways.
off='[...document.querySelectorAll("a[href],button")].filter(e => e.offsetParent && e.getBoundingClientRect().right > screen.width + 1 && !e.closest("[class*=overflow-x-auto]")).map(e => e.textContent.trim().slice(0, 16)).join(" | ")'
tiny='[...document.querySelectorAll("input,textarea,select")].filter(e => e.offsetParent && parseFloat(getComputedStyle(e).fontSize) < 16).length'

bad=0
for p in / /server /server/alerts /account /new /apps/demo /apps/demo/logs /apps/demo/variables /apps/demo/domain /apps/demo/cron /apps/demo/github; do
  agent-browser open "$URL$p" >/dev/null
  sleep 1.5
  n=$(echo "$p" | tr / _)
  for step in top bottom; do
    [[ $step == bottom ]] && agent-browser eval 'scrollTo(0, document.body.scrollHeight); 1' >/dev/null && sleep 0.3
    m=$(agent-browser eval "$small" | tr -d '"')
    [[ -z $m ]] && pass "$p ($step): every tap area >= 44 px" || { echo "FAIL $p ($step): $m"; bad=1; }
  done
  o=$(agent-browser eval "$off" | tr -d '"')
  [[ -z $o ]] && pass "$p: every control on screen or in a sideways scroller" || { echo "FAIL $p: off screen: $o"; bad=1; }
  w=$(agent-browser eval "$wide")
  [[ $w == 0 ]] && pass "$p: no sideways scroll" || { echo "FAIL $p: page is ${w}px wide"; bad=1; }
  f=$(agent-browser eval "$tiny")
  [[ $f == 0 ]] && pass "$p: fields are 16 px (no iOS zoom)" || { echo "FAIL $p: $f fields under 16 px"; bad=1; }
  shot "$n"
done

agent-browser open "$URL/apps/demo/github" >/dev/null
sleep 1.5
r=$(agent-browser eval 'Math.round(document.querySelector("nav [aria-current=page]").getBoundingClientRect().right)')
(( r <= $(agent-browser eval 'screen.width') )) && pass "deep link to the last tab scrolls it into view" || fail "github tab off screen (right=$r)"

echo "screenshots: $ART"
[[ $bad == 0 ]] && echo "ALL PASSED" || { echo "SOME FAILED"; exit 1; }
