#!/usr/bin/env bash
# End-to-end for the server page: Tatu -> /api/server/security -> socket ->
# the real deploy/tatu-root running as root in an Ubuntu 24.04 container with
# a real sshd and fail2ban. systemd is the only stand-in (a stub systemctl).
# Needs docker, python3, curl, jq, ssh, pnpm, agent-browser.
# Writes e2e/artifacts/security-<timestamp>.{log,png}.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
PORT=15151
SSH_PORT=12222
OPEN_PORT=18000
BOX=tatu-e2e-box
ART="$ROOT/e2e/artifacts/security-$(date +%Y%m%d-%H%M%S).log"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART") 2>&1

export LOCO_ENV=development
export PORT DATABASE_URL="sqlite://$WORK/tatu.sqlite?mode=rwc"
export TATU_APPS_DIR="$WORK/apps" TATU_LOGS_DIR="$WORK/logs" TATU_ENV_DIR="$WORK/env"
export TATU_KEYS_DIR="$WORK/keys" TATU_CADDYFILE="$WORK/Caddyfile" TATU_ROOT_SOCKET="$WORK/root.sock"
BIN="$ROOT/target/debug/tatu-cli"

cleanup() {
  [[ -n "${SERVER_PID:-}" ]] && kill "$SERVER_PID" 2>/dev/null || true
  [[ -n "${BRIDGE_PID:-}" ]] && kill "$BRIDGE_PID" 2>/dev/null || true
  [[ -n "${HOLD_PID:-}" ]] && kill "$HOLD_PID" 2>/dev/null || true
  docker rm -f "$BOX" >/dev/null 2>&1 || true
  agent-browser close >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; echo "--- server.log"; tail -30 "$WORK/server.log" 2>/dev/null; exit 1; }

echo "== build"
(cd "$ROOT" && cargo build -q)
(cd "$ROOT/frontend" && pnpm build >/dev/null 2>&1)

echo "== server box"
mkdir -p "$WORK/box"
cat > "$WORK/box/systemctl" <<'STUB'
#!/bin/bash
# e2e stand-in for systemd: only the calls tatu-root makes.
case "$*" in
  "reload ssh") kill -HUP "$(cat /run/sshd.pid)" ;;
  "is-active -q fail2ban") fail2ban-client ping >/dev/null 2>&1 ;;
  "enable --now fail2ban" | "restart fail2ban")
    if fail2ban-client ping >/dev/null 2>&1; then fail2ban-client reload; else fail2ban-client -x start; fi ;;
  "disable --now fail2ban") fail2ban-client stop ;;
  reboot) touch /tmp/rebooted ;;
  *) echo "systemctl stub: $*" >&2; exit 1 ;;
esac
STUB
cat > "$WORK/box/Dockerfile" <<'DOCKER'
FROM mirror.gcr.io/library/ubuntu:24.04
RUN apt-get update -q && apt-get install -y -q --no-install-recommends openssh-server iproute2 procps netcat-openbsd nftables iptables \
 && printf '#!/bin/sh\nexit 101\n' > /usr/sbin/policy-rc.d && chmod +x /usr/sbin/policy-rc.d \
 && mkdir -p /run/sshd /root/.ssh /etc/fail2ban/jail.d \
 && printf '[sshd]\nbackend = auto\nlogpath = /var/log/auth.log\n' > /etc/fail2ban/jail.d/zz-e2e.local
COPY systemctl /usr/local/bin/systemctl
CMD ["sh", "-c", "touch /var/log/auth.log /run/utmp; /usr/sbin/sshd -E /var/log/auth.log; exec nc -lk 0.0.0.0 8000"]
DOCKER
chmod +x "$WORK/box/systemctl"
docker build -q -t tatu-e2e-box "$WORK/box" >/dev/null
ssh-keygen -q -t ed25519 -N '' -C e2e-main -f "$WORK/id_main"
ssh-keygen -q -t ed25519 -N '' -C e2e-spare -f "$WORK/id_spare"
docker run -d --name "$BOX" --privileged -p "127.0.0.1:$SSH_PORT:22" -p "127.0.0.1:$OPEN_PORT:8000" tatu-e2e-box >/dev/null
docker exec -i "$BOX" sh -c 'cat > /root/.ssh/authorized_keys' < <(cat "$WORK/id_main.pub" "$WORK/id_spare.pub")
docker exec "$BOX" mkdir -p /srv/tatu/bin
docker cp "$ROOT/deploy/tatu-root" "$BOX:/srv/tatu/bin/tatu-root" >/dev/null
SSH=(ssh -p "$SSH_PORT" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o BatchMode=yes -o ConnectTimeout=5)
for _ in $(seq 20); do "${SSH[@]}" -i "$WORK/id_main" root@127.0.0.1 true 2>/dev/null && break; sleep 0.5; done
"${SSH[@]}" -i "$WORK/id_main" root@127.0.0.1 true 2>/dev/null && pass "box sshd takes the key" || fail "box sshd not reachable"

echo "== socket bridge (systemd's Accept=yes: one tatu-root per connection)"
cat > "$WORK/bridge.py" <<'PY'
import socketserver, subprocess, sys
path, box = sys.argv[1:]
class One(socketserver.StreamRequestHandler):
    def handle(self):
        line = self.rfile.read()
        p = subprocess.Popen(["docker", "exec", "-i", box, "/srv/tatu/bin/tatu-root"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        p.stdin.write(line); p.stdin.close()
        while chunk := p.stdout.read1(4096):
            self.wfile.write(chunk); self.wfile.flush()
        p.wait()
socketserver.ThreadingUnixStreamServer(path, One).serve_forever()
PY
python3 "$WORK/bridge.py" "$TATU_ROOT_SOCKET" "$BOX" &
BRIDGE_PID=$!
for _ in $(seq 20); do [[ -S $TATU_ROOT_SOCKET ]] && break; sleep 0.2; done

echo "== start server"
"$BIN" db migrate >/dev/null
PW=$(openssl rand -hex 16)
"$BIN" task user:create email:e2e@tatu.test name:e2e password:"$PW" >/dev/null
"$BIN" start >"$WORK/server.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 60); do curl -sf "localhost:$PORT/_ping" >/dev/null && break; sleep 0.5; done
curl -sf "localhost:$PORT/_ping" >/dev/null || fail "server did not start"

JAR="$WORK/cookies"
api() { # api <method> <path> [json] -> status code, body in $WORK/body
  curl -s -o "$WORK/body" -w '%{http_code}' -b "$JAR" -c "$JAR" -X "$1" "localhost:$PORT$2" \
    ${3:+-H 'Content-Type: application/json' -d "$3"}
}
act() { api POST /api/server/security "$1"; }
status() { [[ $(api GET /api/server/security) == 200 ]] || fail "status: $(cat "$WORK/body")"; cat "$WORK/body"; }
q() { status | jq -r "$1"; }

[[ $(api GET /api/server/security) == 401 ]] && pass "signed out -> 401" || fail "signed out not 401"
. "$ROOT/e2e/signin.sh"
[[ $(signin "$JAR" "localhost:$PORT" e2e@tatu.test "$PW") == 204 ]] || fail "sign in failed"

echo "== status"
S=$(status)
[[ $(jq -r .os <<<"$S") == *'Ubuntu 24.04'* ]] && pass "os read" || fail "os: $S"
[[ $(jq '.ssh.keys | length' <<<"$S") == 2 ]] && pass "two root keys listed" || fail "keys: $(jq .ssh <<<"$S")"
[[ $(jq -r '.ssh.keys[0].comment' <<<"$S") == e2e-main ]] && pass "key comment parsed" || fail "key comment: $(jq .ssh.keys <<<"$S")"
[[ $(jq -r '.ports[] | select(.port==8000) | "\(.reach) \(.expected) \(.process)"' <<<"$S") == "open false nc" ]] \
  && pass "stray public port flagged" || fail "port 8000: $(jq .ports <<<"$S")"
[[ $(jq -r '.ports[] | select(.port==22) | .expected' <<<"$S") == true ]] && pass "ssh port expected" || fail "port 22: $(jq .ports <<<"$S")"
[[ $(jq -r .fail2ban <<<"$S") == null ]] && pass "fail2ban not installed" || fail "fail2ban: $(jq .fail2ban <<<"$S")"

echo "== bad input never reaches root"
[[ $(act '{"action":"ssh","password":false,"root":"yes; touch /pwned","max_tries":3}') == 400 ]] \
  && pass "bad root value -> 400" || fail "bad root value not 400"
[[ $(act '{"action":"ssh","password":false,"root":"no","max_tries":11}') == 400 ]] && pass "11 tries -> 400" || fail "11 tries not 400"
[[ $(act '{"action":"ban","ip":"1.2.3.4 && reboot"}') == 400 ]] && grep -q 'esperava 1' "$WORK/body" && pass "bad ip -> 400" || fail "bad ip not 400"
[[ $(act '{"action":"kick","tty":"../../x"}') == 400 ]] && pass "bad tty -> 400" || fail "bad tty not 400"
docker exec "$BOX" test -e /pwned && fail "injection ran" || pass "nothing injected"

echo "== ssh: apply, confirm"
[[ $(act '{"action":"ssh","password":false,"root":"prohibit-password","max_tries":3}') == 204 ]] || fail "ssh apply: $(cat "$WORK/body")"
S=$(status)
[[ $(jq -r '"\(.ssh.password) \(.ssh.root) \(.ssh.max_tries)"' <<<"$S") == "false prohibit-password 3" ]] \
  && pass "sshd runs the new settings" || fail "ssh: $(jq .ssh <<<"$S")"
(( $(jq .ssh.revert_in <<<"$S") > 50 )) && pass "revert countdown shown" || fail "revert_in: $(jq .ssh.revert_in <<<"$S")"
grep -q 'Permission denied (publickey)' < <("${SSH[@]}" -o PreferredAuthentications=password,keyboard-interactive root@127.0.0.1 true 2>&1) \
  && pass "password login refused by sshd" || fail "password still offered"
"${SSH[@]}" -i "$WORK/id_main" root@127.0.0.1 true && pass "key login still works" || fail "key login broke"
[[ $(act '{"action":"ssh","password":true,"root":"no","max_tries":4}') == 400 ]] && grep -q ssh_pending "$WORK/body" \
  && pass "second change waits for confirm" || fail "second change not blocked"
[[ $(act '{"action":"ssh-confirm"}') == 204 ]] || fail "confirm"
[[ $(q .ssh.revert_in) == null ]] && pass "confirmed" || fail "still pending"

echo "== ssh: unconfirmed change reverts by itself"
[[ $(act '{"action":"ssh","password":true,"root":"no","max_tries":4}') == 204 ]] || fail "ssh apply 2: $(cat "$WORK/body")"
[[ $(q '"\(.ssh.root) \(.ssh.max_tries)"') == "no 4" ]] || fail "second change not applied"
echo "waiting 65 s"
sleep 65
[[ $(q '"\(.ssh.password) \(.ssh.root) \(.ssh.max_tries) \(.ssh.revert_in)"') == "false prohibit-password 3 null" ]] \
  && pass "reverted to the confirmed settings" || fail "not reverted: $(q .ssh)"

echo "== keys"
SPARE=$(ssh-keygen -lf "$WORK/id_spare.pub" | awk '{print $2}')
MAIN=$(ssh-keygen -lf "$WORK/id_main.pub" | awk '{print $2}')
[[ $(act "{\"action\":\"key-remove\",\"fingerprint\":\"$SPARE\"}") == 204 ]] || fail "key-remove: $(cat "$WORK/body")"
"${SSH[@]}" -i "$WORK/id_spare" -o IdentitiesOnly=yes root@127.0.0.1 true 2>/dev/null && fail "removed key still enters" || pass "removed key refused"
[[ $(act "{\"action\":\"key-remove\",\"fingerprint\":\"$MAIN\"}") == 400 ]] && grep -q 'last_key' "$WORK/body" \
  && pass "last key kept" || fail "last key removable"

echo "== failed logins"
for u in admin oracle; do "${SSH[@]}" -o IdentitiesOnly=yes -i "$WORK/id_spare" "$u@127.0.0.1" true 2>/dev/null || true; done
S=$(status)
[[ $(jq '[.failed[] | select(.users | index("admin"))] | length' <<<"$S") == 1 ]] && pass "failed attempts grouped by ip" || fail "failed: $(jq .failed <<<"$S")"
IP=$(jq -r '.failed[0].ip' <<<"$S")

echo "== fail2ban"
[[ $(act '{"action":"f2b-install"}') == 204 ]] || fail "f2b-install: $(tail -5 "$WORK/body")"
[[ $(q .fail2ban.active) == true ]] && pass "fail2ban installed and on" || fail "fail2ban: $(q .fail2ban)"
[[ $(act '{"action":"f2b","max_retry":3,"find_min":10,"ban_min":60,"ignore":["10.0.0.0/8"]}') == 204 ]] || fail "f2b: $(cat "$WORK/body")"
S=$(status)
[[ $(jq -r '.fail2ban | "\(.max_retry) \(.find_min) \(.ban_min) \(.ignore | join(","))"' <<<"$S") == "3 10 60 10.0.0.0/8" ]] \
  && pass "jail settings applied" || fail "jail: $(jq .fail2ban <<<"$S")"
[[ $(act '{"action":"f2b","max_retry":3,"find_min":10,"ban_min":-1,"ignore":[]}') == 204 ]] || fail "f2b forever"
[[ $(q .fail2ban.ban_min) == -1 ]] && pass "ban forever" || fail "ban forever: $(q .fail2ban)"
[[ $(act '{"action":"ban","ip":"203.0.113.7"}') == 204 ]] || fail "ban: $(cat "$WORK/body")"
[[ $(q '.fail2ban.banned | map(.ip) | index("203.0.113.7")') != null ]] && pass "ip banned" || fail "not banned: $(q .fail2ban)"
[[ $(act '{"action":"unban","ip":"203.0.113.7"}') == 204 ]] || fail "unban"
[[ $(q '.fail2ban.banned | map(.ip) | index("203.0.113.7")') == null ]] && pass "ip unbanned" || fail "still banned"
[[ $(act '{"action":"f2b-enable","on":false}') == 204 ]] && [[ $(q .fail2ban.active) == false ]] \
  && pass "fail2ban off" || fail "fail2ban not off"
[[ $(act '{"action":"f2b-enable","on":true}') == 204 ]] && [[ $(q .fail2ban.active) == true ]] \
  && pass "fail2ban back on" || fail "fail2ban not back on"

echo "== sessions"
"${SSH[@]}" -tt -i "$WORK/id_main" root@127.0.0.1 'sleep 300' >/dev/null 2>&1 </dev/null &
HOLD_PID=$!
for _ in $(seq 20); do [[ $(q '.sessions | length') -gt 0 ]] && break; sleep 0.5; done
TTY=$(q '.sessions[0].tty')
[[ $TTY == pts/* ]] && pass "open session listed" || fail "sessions: $(q .sessions)"
[[ $(act "{\"action\":\"kick\",\"tty\":\"$TTY\"}") == 204 ]] || fail "kick: $(cat "$WORK/body")"
for _ in $(seq 20); do kill -0 "$HOLD_PID" 2>/dev/null || break; sleep 0.5; done
kill -0 "$HOLD_PID" 2>/dev/null && fail "session survived kick" || pass "session kicked"

echo "== automatic updates"
[[ $(act '{"action":"auto","on":true}') == 204 ]] || fail "auto: $(tail -5 "$WORK/body")"
[[ $(q .auto_updates) == true ]] && pass "auto updates on" || fail "auto: $(q .auto_updates)"
[[ $(act '{"action":"auto","on":false}') == 204 ]] && [[ $(q .auto_updates) == false ]] \
  && pass "auto updates off" || fail "auto not off"

echo "== update every package"
[[ -n $(q .host) ]] && pass "hostname listed: $(q .host)" || fail "no hostname"
BEFORE=$(q '.updates | length')
echo "pending updates: $BEFORE"
(( BEFORE > 0 )) || fail "box has no pending updates to test with"

echo "== server page: sections, Update all in the row"
URL="http://localhost:$PORT"
agent-browser open "$URL/" >/dev/null
agent-browser set viewport 1280 900 >/dev/null
agent-browser eval "localStorage.setItem('lang', 'en')" >/dev/null
agent-browser open "$URL/login" >/dev/null
agent-browser fill 'input[type=email]' e2e@tatu.test >/dev/null
agent-browser fill 'input[type=password]' "$PW" >/dev/null
agent-browser press Enter >/dev/null
agent-browser wait 'input[name=code]' >/dev/null || fail "no code step: $(agent-browser get url) $(agent-browser get text body)"
sleep $((31 - $(date +%s) % 30)) # the API sign-in spent this window's code
agent-browser fill 'input[name=code]' "$(python3 "$ROOT/e2e/totp.py" "$(cat "$JAR.secret")")" >/dev/null
agent-browser wait --fn "location.pathname === '/'" >/dev/null || fail "browser sign in: $(agent-browser get url) $(agent-browser get text body)"
agent-browser open "$URL/server" >/dev/null
agent-browser wait --fn "document.querySelectorAll('h2').length === 3" >/dev/null || fail "server page: $(agent-browser get text body)"
[[ $(agent-browser eval "[...document.querySelectorAll('h2')].map((h) => h.textContent).join(',')" | tr -d '"') == Security,Integrations,Tatu ]] \
  && pass "three sections: Security, Integrations, Tatu" || fail "sections: $(agent-browser get text body)"
ROW_BTN="[...document.querySelectorAll('section button')].filter((b) => b.textContent === 'Update all')"
[[ $(agent-browser eval "$ROW_BTN.length") == 1 ]] && pass "Update all sits in the Updates row" || fail "row buttons: $(agent-browser eval "$ROW_BTN.length")"
agent-browser screenshot "${ART%.log}.png" >/dev/null
agent-browser eval "$ROW_BTN[0].click()" >/dev/null
agent-browser wait --fn "document.querySelector('pre') !== null" >/dev/null && pass "row button opens the apt log" || fail "no log after click"
for _ in $(seq 240); do (( $(q '.updates | length') < BEFORE )) && break; sleep 0.5; done
AFTER=$(q '.updates | length')
(( AFTER < BEFORE )) && pass "row button ran apt: $BEFORE pending -> $AFTER" || fail "upgrade in page: $(agent-browser get text body | tail -20)"
agent-browser wait --fn "document.querySelector('pre:not(.ring-bad)') !== null" >/dev/null && pass "apt log ends without error" || fail "apt log failed"
TIMES=$(curl -s -o "$WORK/upgrade" -w '%{time_starttransfer} %{time_total}' -b "$JAR" -X POST "localhost:$PORT/api/server/security/upgrade")
[[ $(tail -1 "$WORK/upgrade") == 0 ]] && grep -q 'Reading package lists' "$WORK/upgrade" \
  && pass "apt upgrade ran" || fail "upgrade: $(tail -20 "$WORK/upgrade")"
awk '{exit !($2 - $1 > 1)}' <<<"$TIMES" && pass "output streamed while apt ran ($TIMES)" || fail "output not streamed: $TIMES"
curl -s -b "$JAR" "localhost:$PORT/api/server/security/upgrade" -o "$WORK/replay"
cmp -s "$WORK/upgrade" "$WORK/replay" && pass "last run replays after the page closes" || fail "replay differs: $(tail -5 "$WORK/replay")"
curl -s -m 1 -b "$JAR" -X POST "localhost:$PORT/api/server/security/upgrade" >/dev/null || true
curl -s -b "$JAR" "localhost:$PORT/api/server/security/upgrade" -o "$WORK/again"
[[ $(tail -1 "$WORK/again") == 0 ]] && grep -q 'Reading package lists' "$WORK/again" \
  && pass "apt finishes after the page closes mid-run, log followed to the end" || fail "cut run: $(tail -5 "$WORK/again")"
(( $(q '.updates | length') <= AFTER )) && pass "nothing new left to update ($BEFORE before, apt holds back phased ones)" || fail "still pending: $(q .updates)"
[[ $(curl -s -o /dev/null -w '%{http_code}' -X POST "localhost:$PORT/api/server/security/upgrade") == 401 ]] \
  && pass "upgrade needs sign-in" || fail "upgrade open without sign-in"

echo "== reboot"
[[ $(act '{"action":"reboot"}') == 204 ]] || fail "reboot: $(cat "$WORK/body")"
for _ in $(seq 10); do docker exec "$BOX" test -e /tmp/rebooted && break; sleep 0.5; done
docker exec "$BOX" test -e /tmp/rebooted && pass "reboot asked of systemd after answering" || fail "reboot not run"

echo "== tatu-root down"
kill "$BRIDGE_PID"; wait "$BRIDGE_PID" 2>/dev/null || true; BRIDGE_PID=; rm -f "$TATU_ROOT_SOCKET"
[[ $(api GET /api/server/security) == 503 ]] && grep -q 'tatu_root_down' "$WORK/body" \
  && pass "missing helper named in error" || fail "helper down: $(cat "$WORK/body")"

echo "== done ($IP seen as attacker)"
