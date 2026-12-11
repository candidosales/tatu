#!/usr/bin/env bash
# Motion E2E: signs in on a throwaway server, mocks /api/apps to run a deploy,
# checks every animation, and writes motion-e2e.txt and motion-e2e.mp4 here.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd); HERE="$ROOT/design/animacoes"
export WORK=$(mktemp -d) PORT=15163; export URL="http://localhost:$PORT"
export LOCO_ENV=development DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
# Playwright ships inside the playwright-cli install (npm i -g @playwright/cli).
CLI=$(command -v playwright-cli)
export PLAYWRIGHT=${PLAYWRIGHT:-$(cd "$(dirname "$CLI")" && cd "$(dirname "$(readlink "$CLI")")" && pwd)/node_modules/playwright}
BIN="$ROOT/target/debug/tatu-cli"
trap '[[ -n "${PID:-}" ]] && kill $PID; rm -rf "$WORK"' EXIT
(cd "$ROOT/frontend" && pnpm build >/dev/null) && (cd "$ROOT" && cargo build -q)
python3 "$ROOT/design/readme/apps-ficticios.py"
cp /tmp/readme-apps.json "$WORK/apps.json"; cp /tmp/readme-checks.json "$WORK/checks.json"
cd "$ROOT"
"$BIN" db migrate >/dev/null
"$BIN" task user:create email:motion@tatu.test name:motion password:motion-pass-123 >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 & PID=$!
mkdir -p "$WORK/frames"
status=0; node "$HERE/motion-e2e.cjs" || status=$?
[[ -f "$WORK/list.txt" ]] && ffmpeg -loglevel error -y -f concat -safe 0 -i "$WORK/list.txt" \
  -vf "scale=1280:-2,pad=ceil(iw/2)*2:ceil(ih/2)*2,format=yuv420p" -c:v libx264 -r 30 "$HERE/motion-e2e.mp4"
exit $status
