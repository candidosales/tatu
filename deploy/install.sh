#!/usr/bin/env bash
# Installs or upgrades Tatu from an unpacked release directory. Run as root:
#   tar xzf tatu-<arch>.tar.gz && cd tatu && sudo ./deploy/install.sh
# Idempotent. Does not touch ports 80/443: Caddy starts with only its admin API,
# and `caddy:sync` (run during migration) loads the sites.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $EUID -eq 0 ]] || { echo "run as root"; exit 1; }
command -v docker >/dev/null || { echo "docker is required"; exit 1; }

command -v git >/dev/null || apt-get install -y git

id tatu >/dev/null 2>&1 || useradd --system --home-dir /srv/tatu --shell /usr/sbin/nologin tatu
usermod -aG docker tatu

install -d -o tatu -g tatu -m 0755 /srv/tatu
install -d -o tatu -g tatu -m 0700 /srv/tatu/{apps,logs,env,.ssh}
install -d -o root -g root -m 0755 /srv/tatu/bin
install -o root -g root -m 0755 tatu-cli /srv/tatu/bin/tatu-cli
install -o root -g root -m 0755 deploy/tatu-root /srv/tatu/bin/tatu-root
install -d -o root -g root -m 0755 /srv/tatu/config
install -o root -g root -m 0644 config/production.yaml /srv/tatu/config/production.yaml
rm -rf /srv/tatu/web && cp -R web /srv/tatu/web && chmod -R a+rX /srv/tatu/web
# GitHub's published ed25519 host key fingerprint; refuse anything else.
if [[ ! -s /srv/tatu/.ssh/known_hosts ]]; then
  key=$(ssh-keyscan -t ed25519 github.com 2>/dev/null)
  grep -q 'SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU' <<<"$(ssh-keygen -lf - <<<"$key")" \
    || { echo "github.com host key mismatch"; exit 1; }
  echo "$key" > /srv/tatu/.ssh/known_hosts
  chown tatu:tatu /srv/tatu/.ssh/known_hosts
fi
if [[ ! -e /srv/tatu/Caddyfile ]]; then
  printf '{\n\tadmin localhost:2019\n}\n' > /srv/tatu/Caddyfile
  chown tatu:tatu /srv/tatu/Caddyfile && chmod 0644 /srv/tatu/Caddyfile
fi

if [[ ! -e /srv/tatu/tatu.env ]]; then
  sed "s|^TATU_SESSION_SECRET=.*|TATU_SESSION_SECRET=$(openssl rand -hex 32)|" deploy/tatu.env.example > /srv/tatu/tatu.env
  chmod 0600 /srv/tatu/tatu.env
fi

# `tatu task ...` runs the CLI as user tatu with the service's environment.
cat > /usr/local/bin/tatu <<'SH'
#!/usr/bin/env bash
set -euo pipefail
set -a; . /srv/tatu/tatu.env; set +a
cd /srv/tatu && LOCO_ENV=production exec runuser -u tatu -- /srv/tatu/bin/tatu-cli "$@"
SH
chmod 0755 /usr/local/bin/tatu

# The override goes in before the package: Debian starts Caddy on install, and
# its stock Caddyfile would grab port 80.
install -d /etc/systemd/system/caddy.service.d
install -m 0644 deploy/caddy-override.conf /etc/systemd/system/caddy.service.d/tatu.conf
systemctl daemon-reload
command -v caddy >/dev/null || apt-get install -y caddy
# Docker-published ports skip ufw; Caddy runs on the host and does not.
if command -v ufw >/dev/null && grep -q 'Status: active' <<<"$(ufw status)"; then
  ufw allow 80/tcp >/dev/null && ufw allow 443/tcp >/dev/null
fi
install -m 0644 deploy/tatu.service deploy/tatu-root.socket deploy/tatu-root@.service /etc/systemd/system/
systemctl daemon-reload
systemctl enable caddy tatu
systemctl enable --now tatu-root.socket
systemctl restart caddy

if grep -q CHANGE_ME /srv/tatu/tatu.env; then
  echo "Edit /srv/tatu/tatu.env (CHANGE_ME values), then: systemctl start tatu"
  exit 0
fi
systemctl restart tatu
echo "Tatu running on 127.0.0.1:5150. Tunnel: ssh -L 5150:127.0.0.1:5150 <server>"
