#!/usr/bin/env bash
# End-to-end for both install paths, each in a fresh Ubuntu container:
#   curl: `install.sh | bash -s -- --domain --email` fetches the release (served from a
#         local folder through TATU_RELEASE_URL), checks its SHA-256 and starts Tatu.
#   deb:  apt install the .deb, finish with install.sh --domain/--email, then apt remove
#         and check /srv/tatu survives. Skipped where the distro has no caddy package.
# Both create a user and reach the panel. No systemd in a container: a stub starts and
# stops the units with the commands from deploy/tatu.service.
# The release tarball supplies the binary and web/; deploy/ and config/ come from this checkout.
# usage: [UBUNTU=24.04] [KEEP=1] e2e/install.sh [tatu-<arch>.tar.gz]
#        default tarball: bench/work/tatu-<arch>.tar.gz. KEEP=1 keeps the containers.
# Writes e2e/artifacts/<timestamp>-install.log.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
UBUNTU=${UBUNTU:-24.04}
case $(docker info -f '{{.Architecture}}') in x86_64|amd64) TARCH=x86_64 ;; *) TARCH=aarch64 ;; esac
TARBALL=$(cd "$(dirname "${1:-$ROOT/bench/work/x}")" && pwd)/$(basename "${1:-tatu-$TARCH.tar.gz}")
ART="$ROOT/e2e/artifacts/$(date +%Y%m%d-%H%M%S)-install.log"
mkdir -p "$(dirname "$ART")"
exec > >(tee "$ART") 2>&1
WORK=$(mktemp -d)
IMAGE=tatu-e2e-install:$UBUNTU
trap '[[ -n ${KEEP:-} ]] || docker rm -f tatu-e2e-curl tatu-e2e-deb >/dev/null 2>&1; rm -rf "$WORK"' EXIT

C=
pass() { echo "PASS [$UBUNTU $C] $*"; }
fail() { echo "FAIL [$UBUNTU $C] $*"; docker exec "tatu-e2e-$C" tail -20 /var/log/tatu.log 2>/dev/null; exit 1; }
host() { docker exec "tatu-e2e-$C" bash -c "$1"; }
fresh() {
  C=$1
  docker rm -f "tatu-e2e-$C" >/dev/null 2>&1 || true
  docker run -d --name "tatu-e2e-$C" -v "$WORK:/work" "$IMAGE" sleep infinity >/dev/null
}
panel_and_user() {
  host 'for i in $(seq 30); do curl -sf -o /dev/null http://127.0.0.1:5150/ && exit 0; sleep 1; done; exit 1' \
    && pass "panel answers on 127.0.0.1:5150" || fail "panel"
  host 'tatu task user:create email:e2e@tatu.test name:E2E password:e2e-password-123 >/dev/null' \
    && pass "tatu task user:create" || fail "user:create"
}

echo "== release from $TARBALL, deploy/ and config/ from this checkout, Ubuntu $UBUNTU"
tar xzf "$TARBALL" -C "$WORK"
rm -rf "$WORK/tatu/deploy" && cp -R "$ROOT/deploy" "$WORK/tatu/deploy"
cp "$ROOT/config/production.yaml" "$WORK/tatu/config/production.yaml"
mkdir "$WORK/release"
(cd "$WORK" && tar czf "release/tatu-$TARCH.tar.gz" tatu && cd release \
  && shasum -a 256 "tatu-$TARCH.tar.gz" > "tatu-$TARCH.tar.gz.sha256")
cp "$ROOT/deploy/install.sh" "$WORK/release/install.sh"

docker build -q -t "$IMAGE" --build-arg UBUNTU="$UBUNTU" - <<'EOF' >/dev/null
ARG UBUNTU
FROM mirror.gcr.io/library/ubuntu:${UBUNTU}
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update -q && apt-get install -y -q docker.io curl openssh-client >/dev/null
RUN cat > /usr/bin/systemctl <<'STUB' && chmod +x /usr/bin/systemctl
#!/bin/bash
case "$*" in
  "restart caddy") pkill -x caddy; nohup /usr/bin/caddy run --config /srv/tatu/Caddyfile --adapter caddyfile >/var/log/caddy.log 2>&1 & ;;
  "restart tatu")
    pkill -f "tatu-cli start"
    (set -a; . /srv/tatu/tatu.env; set +a; cd /srv/tatu
     LOCO_ENV=production nohup runuser -u tatu -- /srv/tatu/bin/tatu-cli start >/var/log/tatu.log 2>&1 &) ;;
  "disable --now tatu.service"*) pkill -f "tatu-cli start" ;;
esac
exit 0
STUB
EOF

echo "== curl | bash"
fresh curl
host 'cat /work/release/install.sh | TATU_RELEASE_URL=file:///work/release bash -s -- --domain hooks.example.com --email ops@example.com >/var/log/install.log 2>&1' \
  || { host 'tail -20 /var/log/install.log'; fail "install.sh"; }
host 'grep -q "^TATU_HOOKS_SITE=hooks.example.com$" /srv/tatu/tatu.env && grep -q "email ops@example.com" /srv/tatu/tatu.env && ! grep -q CHANGE_ME /srv/tatu/tatu.env' \
  && pass "--domain and --email written to tatu.env" || fail "flags"
host 'grep -q "\"ip\": \"127.0.0.1\"" /etc/docker/daemon.json' \
  && pass "Docker publishes ports on 127.0.0.1" || fail "daemon.json"
host 'grep -q "watch: https://hooks.example.com/health$" /var/log/install.log' \
  && pass "installer prints the uptime URL" || fail "uptime URL"
host 'caddy version' | sed "s/^/caddy: /"
panel_and_user

echo "== .deb"
fresh deb
if [[ $(host 'apt-get update -q >/dev/null && apt-cache policy caddy') != *"Candidate: "[0-9]* ]]; then
  echo "SKIP [$UBUNTU deb] no caddy package in this distro"
else
  deb=$(host 'cd /work && tatu/deploy/build-deb.sh tatu 0.0.0-e2e')
  host "dpkg-deb -I /work/$deb" | grep -E 'Package|Version|Architecture|Depends'
  host "apt-get install -y -q /work/$deb >/var/log/install.log 2>&1" || { host 'tail -20 /var/log/install.log'; fail "apt install"; }
  host 'grep -q "^TATU_HOOKS_SITE=CHANGE_ME" /srv/tatu/tatu.env' && pass "postinst installed, waits for config" || fail "postinst"
  host '/usr/lib/tatu/deploy/install.sh --domain hooks.example.com --email ops@example.com >/dev/null'
  host '! grep -q CHANGE_ME /srv/tatu/tatu.env' && pass "install.sh flags after apt install" || fail "flags"
  panel_and_user
  host 'apt-get remove -y -q tatu >/dev/null 2>&1'
  host 'for i in $(seq 10); do pgrep -f "[t]atu-cli start" >/dev/null || exit 0; sleep 1; done; exit 1' \
    && pass "apt remove stops tatu" || fail "still running"
  host '! test -e /usr/local/bin/tatu && ! test -e /etc/systemd/system/tatu.service && ! test -e /usr/lib/tatu' \
    && pass "package files and units removed" || fail "leftovers"
  host 'test -s /srv/tatu/tatu.sqlite && test -s /srv/tatu/tatu.env' && pass "/srv/tatu kept" || fail "data removed"
fi
echo "ALL PASS"
