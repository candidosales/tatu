#!/usr/bin/env bash
# README and docs-site screenshots in docs/: sign-in, apps and one per feature. The panel
# runs for real; its API, log streams and terminal are faked in the browser by
# mock.js, so the apps are fictional and no Docker is needed.
# The alert mail comes from the last e2e/alerts.sh run, renamed to match.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
WORK=$(mktemp -d)
export LOCO_ENV=development PORT=15162 DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_HOOKS_SITE=http://hooks.localhost
BIN="$ROOT/target/debug/tatu-cli"; URL="http://localhost:$PORT"; DOCS="$ROOT/docs"
trap '[[ -n "${PID:-}" ]] && kill $PID; agent-browser close >/dev/null 2>&1 || true; rm -rf "$WORK"' EXIT
cd "$ROOT"
"$BIN" db migrate >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 & PID=$!
for _ in $(seq 60); do curl -sf "$URL/_ping" >/dev/null && break; sleep 0.5; done

# Shots are taken at 2x (deviceScaleFactor 2) so they stay sharp on retina
# screens and in the docs site. The page's content with a 40px (CSS) margin of
# background, as webp.
save() {
  agent-browser screenshot --full "$WORK/shot.png" >/dev/null
  python3 - "$WORK/shot.png" "$DOCS/$1.webp" <<'EOF'
import sys, subprocess
from PIL import Image, ImageChops
src, out = sys.argv[1], sys.argv[2]
im = Image.open(src).convert("RGB")
bg = Image.new("RGB", im.size, im.getpixel((2, 2)))
x0, y0, x1, y1 = ImageChops.difference(im, bg).getbbox()
im.crop((max(0, x0 - 80), max(0, y0 - 80), min(im.width, x1 + 80), min(im.height, y1 + 80))).save(src)
subprocess.run(["cwebp", "-quiet", "-q", "85", src, "-o", out], check=True)
EOF
}
# Drops the "Delete app" footer, which only adds empty space to a shot.
shot() {
  agent-browser open "$URL$1" >/dev/null; sleep 2
  agent-browser eval "document.querySelector('a[href\$=\"/delete\"]')?.parentElement.remove()" >/dev/null
  save "${@:2}"
}

agent-browser close >/dev/null 2>&1 || true
agent-browser --init-script "$ROOT/design/readme/mock.js" set viewport 1280 1000 2 >/dev/null
agent-browser open "$URL/login" >/dev/null
sleep 2
agent-browser screenshot "$WORK/login.png" >/dev/null
cwebp -quiet -q 85 "$WORK/login.png" -o "$DOCS/login.webp"
agent-browser fill 'input[name=email]' dev@acme.dev >/dev/null
agent-browser fill 'input[name=password]' correct-horse-battery >/dev/null
agent-browser press Enter >/dev/null
sleep 1
agent-browser screenshot "$WORK/totp.png" >/dev/null
BOX=$(agent-browser eval "(r => [r.left - 80, r.top - 80, r.right + 80, r.bottom + 80].map(v => Math.round(v * 2)).join(','))(document.querySelector('form').getBoundingClientRect())" | tr -d '"')
python3 -c "from PIL import Image; Image.open('$WORK/totp.png').crop(($BOX)).save('$WORK/totp.png')"
cwebp -quiet -q 85 "$WORK/totp.png" -o "$DOCS/sign-in-code.webp"

agent-browser set viewport 1280 820 2 >/dev/null
shot / apps
shot /apps/storefront rollback
shot /apps/storefront/logs logs
shot /apps/storefront/terminal terminal
shot /apps/storefront/variables variables
shot /apps/storefront/domain domain
shot /server server
shot /server/alerts alerts
# The new-database picker under the apps list.
agent-browser open "$URL/" >/dev/null; sleep 2
agent-browser eval "[...document.querySelectorAll('button')].find(b => b.textContent.includes('new database')).click()" >/dev/null; sleep 1
agent-browser fill 'input[placeholder=postgres-db]' orders-db >/dev/null; sleep 0.5
agent-browser screenshot --full "$WORK/db.png" >/dev/null
BOX=$(agent-browser eval "(g => { const a = g.getBoundingClientRect(), b = g.nextElementSibling.getBoundingClientRect(); return [a.left - 40, a.top + scrollY - 8, a.right + 40, b.bottom + scrollY + 16].map(v => Math.round(v * 2)).join(',') })([...document.querySelectorAll('button')].find(b => b.textContent.includes('new database')).parentElement)" | tr -d '"')
python3 -c "from PIL import Image; Image.open('$WORK/db.png').crop(($BOX)).save('$WORK/db.png')"
cwebp -quiet -q 85 "$WORK/db.png" -o "$DOCS/new-database.webp"
# Cron with its first job open.
agent-browser open "$URL/apps/storefront/cron" >/dev/null; sleep 2
agent-browser click '[aria-expanded]' >/dev/null; sleep 1
agent-browser eval "document.querySelector('a[href\$=\"/delete\"]')?.parentElement.remove()" >/dev/null
save cron
# The command palette over the app page.
agent-browser open "$URL/apps/storefront" >/dev/null; sleep 2
agent-browser eval "window.dispatchEvent(new Event('palette'))" >/dev/null; sleep 1
agent-browser screenshot "$WORK/palette.png" >/dev/null
BOX=$(agent-browser eval "(r => [r.left - 120, r.top - 60, r.right + 120, r.bottom + 60].map(v => Math.round(Math.max(0, v) * 2)).join(','))((document.querySelector('dialog[open] > *') ?? document.querySelector('dialog[open]')).getBoundingClientRect())" | tr -d '"')
python3 -c "from PIL import Image; Image.open('$WORK/palette.png').crop(($BOX)).save('$WORK/palette.png')"
cwebp -quiet -q 85 "$WORK/palette.png" -o "$DOCS/palette.webp"
agent-browser keyboard press Escape >/dev/null 2>&1 || agent-browser press Escape >/dev/null
agent-browser open "$URL/apps/storefront" >/dev/null; sleep 2
agent-browser screenshot "$WORK/head.png" >/dev/null
python3 -c "from PIL import Image; Image.open('$WORK/head.png').crop((480,40,2080,360)).save('$WORK/head.png')"
cwebp -quiet -q 85 "$WORK/head.png" -o "$DOCS/services.webp"
agent-browser eval "localStorage.setItem('lang','pt')" >/dev/null
shot / apps-pt
agent-browser eval "localStorage.removeItem('lang')" >/dev/null

MAIL=$(ls -t e2e/artifacts/alerts-*/e2e-alerts_is_down.html | head -1)
sed -e "s/e2e-alerts/storefront/g" -e "s/$(hostname)/vps-1/g" -e "s#http://localhost#https://panel.acme.dev#g" "$MAIL" >"$WORK/mail.html"
python3 - "$WORK/mail.html" <<'EOF'
import re, sys
p = sys.argv[1]
s = open(p).read().replace("web · exited", "web · exited (code 1)")
log = "\n".join([
    "&gt; storefront@2.4.0 start", "&gt; node dist/server.js",
    "Error: PIX_KEY is not set", "    at loadConfig (dist/config.js:18:11)",
    "    at main (dist/server.js:7:3)", "Node.js v22.11.0",
])
s = re.sub(r'(background:#1f1b16[^>]*>)[^<]*', lambda m: m.group(1) + log, s)
open(p, "w").write(s)
EOF
agent-browser set viewport 560 900 2 >/dev/null
agent-browser open "file://$WORK/mail.html" >/dev/null; sleep 1
save alert-mail
