#!/usr/bin/env bash
# Installs or upgrades Tatu. Run as root, either piped from the latest release:
#   curl -fsSL https://github.com/candidosales/tatu/releases/latest/download/install.sh \
#     | bash -s -- --domain hooks.example.com --email you@example.com
# or from an unpacked release directory:
#   tar xzf tatu-x86_64.tar.gz && cd tatu && ./deploy/install.sh [--domain ... --email ...]
# Idempotent. Does not touch ports 80/443: Caddy starts with only its admin API,
# and `caddy:sync` (run during migration) loads the sites.
set -euo pipefail
[[ $EUID -eq 0 ]] || { echo "run as root"; exit 1; }

domain='' email=''
while [[ $# -gt 0 ]]; do
  case $1 in
    --domain) domain=$2; shift 2 ;;
    --email) email=$2; shift 2 ;;
    *) echo "unknown option: $1"; exit 1 ;;
  esac
done

# Piped from curl: no release next to this script, so fetch the latest one and rerun from it.
# TATU_RELEASE_URL points at another copy of the release files (e2e/install.sh serves one locally).
here=$(dirname "${BASH_SOURCE[0]:-$0}")
if [[ ! -x $here/../tatu-cli ]]; then
  tarball=tatu-$(uname -m).tar.gz
  base=${TATU_RELEASE_URL:-https://github.com/candidosales/tatu/releases/latest/download}
  tmp=$(mktemp -d)
  cd "$tmp"
  curl -fsSLO "$base/$tarball" && curl -fsSLO "$base/$tarball.sha256" \
    || { echo "no $tarball in the latest release"; exit 1; }
  sha256sum -c "$tarball.sha256" >/dev/null
  tar xzf "$tarball"
  exec tatu/deploy/install.sh ${domain:+--domain "$domain"} ${email:+--email "$email"}
fi
cd "$here/.."
command -v docker >/dev/null || { echo "docker is required"; exit 1; }

command -v git >/dev/null && command -v caddy >/dev/null || apt-get update -q
command -v git >/dev/null || apt-get install -y git

id tatu >/dev/null 2>&1 || useradd --system --home-dir /srv/tatu --shell /usr/sbin/nologin tatu
usermod -aG docker tatu

install -d -o tatu -g tatu -m 0755 /srv/tatu
install -d -o tatu -g tatu -m 0700 /srv/tatu/{apps,logs,env,.ssh}
install -d -o root -g root -m 0755 /srv/tatu/bin
install -o root -g root -m 0755 tatu-cli /srv/tatu/bin/tatu-cli
install -o root -g root -m 0755 deploy/tatu-root /srv/tatu/bin/tatu-root
install -D -m 0755 deploy/tatu-access /usr/local/lib/tatu-access
install -m 0644 deploy/tatu-access.service /etc/systemd/system/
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
[[ -n $domain ]] && sed -i "s/CHANGE_ME\.example\.com/$domain/" /srv/tatu/tatu.env
[[ -n $email ]] && sed -i "s/CHANGE_ME@example\.com/$email/" /srv/tatu/tatu.env

# `tatu task ...` runs the CLI as user tatu with the service's environment.
cat > /usr/local/bin/tatu <<'SH'
#!/usr/bin/env bash
set -euo pipefail
# The service starts from a clean environment; a PORT from this shell would
# make caddy:sync proxy /hooks/* to a port the panel does not listen on.
unset PORT
set -a; . /srv/tatu/tatu.env; set +a
cd /srv/tatu && LOCO_ENV=production exec runuser -u tatu -- /srv/tatu/bin/tatu-cli "$@"
SH
chmod 0755 /usr/local/bin/tatu

# The override goes in before the package: Debian starts Caddy on install, and
# its stock Caddyfile would grab port 80.
install -d /etc/systemd/system/caddy.service.d
install -m 0644 deploy/caddy-override.conf /etc/systemd/system/caddy.service.d/tatu.conf
systemctl daemon-reload
if ! command -v caddy >/dev/null; then
  # Debian 12 and Ubuntu 24.04 ship Caddy; Ubuntu 22.04 needs Caddy's own repo.
  if [[ $(apt-cache policy caddy) != *"Candidate: "[0-9]* ]]; then
    apt-get install -y gnupg
    curl -fsSL https://dl.cloudsmith.io/public/caddy/stable/gpg.key | gpg --dearmor --yes -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
    curl -fsSL https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt > /etc/apt/sources.list.d/caddy-stable.list
    apt-get update -q
  fi
  apt-get install -y caddy
fi
# Docker-published ports skip ufw; Caddy runs on the host and does not.
if command -v ufw >/dev/null && grep -q 'Status: active' <<<"$(ufw status)"; then
  ufw allow 80/tcp >/dev/null && ufw allow 443/tcp >/dev/null
fi
# So `ports: ["8080:80"]` binds 127.0.0.1, where Caddy and cron reach apps.
# `0.0.0.0:8080:80` still opens a port on purpose. Restarting Docker would
# restart running apps, so an upgrade leaves that to the next reboot.
if [[ ! -e /etc/docker/daemon.json ]]; then
  install -d /etc/docker
  echo '{ "ip": "127.0.0.1" }' > /etc/docker/daemon.json
  if [[ -z $(docker ps -q 2>/dev/null) ]]; then
    systemctl restart docker
  else
    echo "Docker publishes ports on 127.0.0.1 after its next restart: systemctl restart docker"
  fi
elif ! grep -q '"ip"' /etc/docker/daemon.json; then
  echo 'Add "ip": "127.0.0.1" to /etc/docker/daemon.json so Docker stops publishing ports on every interface.'
fi
install -m 0644 deploy/tatu.service deploy/tatu-root.socket deploy/tatu-root@.service /etc/systemd/system/
systemctl daemon-reload
systemctl enable caddy tatu
systemctl enable --now tatu-root.socket
systemctl enable tatu-access.service
systemctl restart caddy

if grep -q CHANGE_ME /srv/tatu/tatu.env; then
  echo "Edit /srv/tatu/tatu.env (CHANGE_ME values), then: systemctl start tatu"
  echo "Or rerun with --domain hooks.example.com --email you@example.com"
  exit 0
fi
systemctl restart tatu
echo "Tatu running on 127.0.0.1:5150."
echo "Create your user: tatu task user:create email:you@example.com name:You <<< \"\$panel_password\""
echo "Then from your machine: ssh -L 5150:127.0.0.1:5150 you@your-server and open http://localhost:5150"
site=$(sed -n 's/^TATU_HOOKS_SITE=//p' /srv/tatu/tatu.env)
[[ $site == *://* ]] || site=https://$site
echo "Once DNS points here and ports 80 and 443 are free: tatu task caddy:sync"
echo "Then have an uptime monitor outside this server watch: $site/health"
