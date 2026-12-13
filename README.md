<p align="center">
  <img src="design/mascote/final/tatu-256.png" width="160" alt="">
</p>

<h1 align="center">tatu</h1>

<p align="center">
  A lightweight alternative to Coolify and Dokploy.<br>
  Push to git and your Docker Compose app is live, with its databases, cron jobs and alerts. One server, one binary, 54 MB of RAM.
</p>

<p align="center">
  <a href="https://github.com/candidosales/tatu/releases/latest"><img src="https://img.shields.io/github/v/release/candidosales/tatu?color=6b9a5b" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/rust-loco-b7410e" alt="Rust + Loco">
  <img src="https://img.shields.io/badge/license-MIT-6b9a5b" alt="MIT license">
  <img src="https://img.shields.io/badge/RAM-54%20MB-2b2620" alt="54 MB of RAM">
</p>

<p align="center">
  <img src="docs/login.webp" width="720" alt="Tatu sign-in page">
</p>

Tatu is a lightweight, self-hosted alternative to Coolify and Dokploy for one developer with one server and a handful of apps. It pulls your repo on every push, runs `docker compose up --build`, puts Caddy with automatic HTTPS in front, and rolls back when a deploy breaks.

Tatu does less on purpose. Tatu itself runs no Swarm, Traefik, Postgres or Redis, and the panel does not run in containers. Your apps and databases do; Tatu does not. A Compose file or a Dockerfile is all the platform your app needs.

## Why Tatu

Measured on a fresh Ubuntu 24.04 host with 2 CPUs and 4 GB, nothing deployed. Full method in [BENCHMARK.md](BENCHMARK.md).

| | Tatu | Dokploy |
|---|---|---|
| RAM added to the host | **54 MB** | ~600 MB |
| CPU at idle | **0.60%** of a core | 1.37% |
| Disk | **61 MB** | 5996 MB |
| Containers of its own | **0** | 3 |
| Install until the panel answers | **6 s** | 77 s |
| Ports open to the internet at install | **none** | 80, 443, 3000, 2377, 7946 |

The panel is not on the internet. It listens on `127.0.0.1` and you reach it through an SSH tunnel. Publicly, Caddy serves only `/hooks/*` and the domains of your apps.

## Compared

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/scale-dark.webp">
    <img alt="Scale from a bare VPS over SSH (0 MB) to full platforms: Tatu at 54 MB near the light end, then Coolify and Dokploy at 2 GB, Openship at 4 GB (its smallest Cloud plan) and Temps at 4 GB" src="docs/scale-light.webp" width="100%">
  </picture>
</p>

| | VPS + SSH | Tatu | Coolify | Dokploy | Openship | Temps |
|---|---|---|---|---|---|---|
| What it installs | nothing | one Rust binary + Caddy | Laravel app, Postgres, Redis, proxy | Next.js app, Postgres, Redis, Traefik, Swarm | Bun app, Postgres, Redis, OpenResty | Rust binary, TimescaleDB, optional ClickHouse |
| Minimum RAM (per its docs) | — | **512 MB** | 2 GB | 2 GB | 4 GB (smallest Cloud plan) | 4 GB |
| Panel on the public internet | — | **no**, SSH tunnel | yes, port 8000 | yes, port 3000 | optional, port 3001 | yes, on your domain |
| Deploy on push (GitHub, GitLab) | your own script | ✓ | ✓ | ✓ | ✓ | ✓ |
| Docker Compose | by hand | ✓ | ✓ | ✓ | ✓ | ✓ |
| Dockerfile without Compose | by hand | ✓ | ✓ | ✓ | ✓ | ✓ |
| Nixpacks, buildpacks or presets | — | — | ✓ | ✓ | stack detection | framework presets |
| Automatic HTTPS | set it up yourself | ✓ Caddy | ✓ | ✓ | ✓ | ✓ |
| Rollback to the last good commit | — | ✓ automatic | ✓ | ✓ | ✓ | not documented |
| Alerts | your own script | ✓ email, Slack, webhook | ✓ email, chat, webhook | ✓ email, chat | not documented | ✓ email, Slack, Telegram, webhook |
| Cron jobs | crontab | ✓ HTTP to the app | ✓ | ✓ | not documented | ✓ HTTP, in `.temps.yaml` |
| Two-step sign-in | SSH keys | ✓ required | optional | optional | not documented | optional |
| Multiple servers | — | — | ✓ | ✓ | ✓ SSH, k3s, Swarm | Temps Cloud |
| Preview deploys per pull request | — | — | ✓ | ✓ | ✓ | ✓ |
| Databases and services from a template (Postgres, Redis, MySQL…), no repo needed | install by hand | ✓ | ✓ | ✓ | ✓ | ✓ |
| Database backups | — | — | ✓ | ✓ | ✓ | Temps Cloud |
| Teams and roles | — | — | ✓ | ✓ | ✓ | ✓ |
| Error tracking, analytics, uptime | — | — | — | — | traffic analytics | ✓ |

Need clusters, previews, managed databases or observability? Use Coolify, Dokploy, Openship or Temps. Want one small server to deploy your Compose apps and stay out of the way? Use Tatu.

## Architecture

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/architecture-dark.webp">
    <img alt="Tatu architecture: GitHub and GitLab push through Caddy to tatu, which deploys Docker Compose apps; you and coding agents reach the panel over an SSH tunnel; alerts go out through Resend or Cloudflare" src="docs/architecture-light.webp" width="100%">
  </picture>
</p>

## Components

1. **Panel and API (`src/controllers/`, `frontend/`)**: a Loco server that serves the React SPA and a JSON API, with session cookies and mandatory TOTP. Runs as the unprivileged `tatu` user.
2. **Deploy worker (`src/workers/deploy.rs`, `src/models/deployments.rs`)**: fetches the branch with the app's deploy key, runs Compose with `--wait`, checks for crash loops ten seconds later, and rolls back to the last good commit on failure. One deploy per app at a time.
3. **Webhooks (`src/controllers/hooks.rs`)**: `/hooks/<slug>` accepts GitHub's HMAC-SHA256 signature or GitLab's `X-Gitlab-Token`. The payload only triggers a deploy; the repo and branch come from the database.
4. **Caddy (`src/data/caddy.rs`)**: Tatu writes the whole Caddyfile from the apps table, validates it with Caddy, and only then swaps it in. A rejected domain leaves the live sites untouched.
5. **Root helper (`deploy/tatu-root`)**: the server page (firewall, fail2ban, SSH, apt upgrades, reboot) talks to a root script over a Unix socket. It knows a fixed list of actions and checks every argument.
6. **MCP server (`src/controllers/mcp.rs`)**: `list_apps`, `app_status`, `deploy`, `deployment_log` and `container_logs` for coding agents, with a bearer token.
7. **Alerts (`src/data/alerts.rs`, `src/data/alert_mail.rs`)**: a loop checks the host and every app each minute and mails on a change only: once when something breaks, once when it recovers. Settings saved in the panel override the env.

## Features

- **Compose or a Dockerfile.** A repo without a Compose file deploys its Dockerfile as one service on the app's port, with `PORT` set.

  <img src="docs/services.webp" width="560" alt="App header with its Compose services: web, worker, db and an exited migrate job">

- **Deploy on push** from GitHub or GitLab (gitlab.com or self-hosted), or with a Deploy button. The log streams live.

  <img src="docs/apps.webp" width="640" alt="Apps screen with a deploy streaming its build log">

- **Rollback.** A deploy that fails to build, exits, or crash-loops is marked failed, and the last working commit comes back up.

  <img src="docs/rollback.webp" width="640" alt="Failed deploy whose web service crashed on start, rolled back to the previous commit">

- **Domains with HTTPS** through Caddy and Let's Encrypt.

  <img src="docs/domain.webp" width="640" alt="Domain tab with the domain, local port and the generated Caddy block">

- **Per-app `.env`**, stored at mode 0600 and edited in the browser.

  <img src="docs/variables.webp" width="640" alt="Variables tab with masked environment values">

- **Container logs** and a **terminal** into any running service.

  <p>
  <img src="docs/logs.webp" width="49%" alt="Container logs with error and warning counters">
  <img src="docs/terminal.webp" width="49%" alt="Terminal inside the web container">
  </p>

- **Cron jobs** per app: a path, a crontab and a timezone. Tatu calls the path on the app's local port, keeps each job's last 50 runs with status, time and the start of the response, and alerts when a run fails. Run now from the tab or over MCP.

  <img src="docs/cron.webp" width="640" alt="Cron tab with a job open: path, crontab, timezone, next runs and the last responses">

- **Databases from a template**: Postgres 17, MySQL 8.4, MariaDB 11.4, MongoDB 8 and Redis 7, no repo needed. Tatu generates the password, keeps the data in a named volume and publishes the port on `127.0.0.1` only. The connection tab shows the URL, an SSH tunnel command and the lines an app adds to join the `tatu` network:

  ```yaml
  services:
    web:
      environment:
        DATABASE_URL: ${DATABASE_URL}   # set it in the Variables tab
      networks: [tatu, default]
  networks:
    tatu:
      external: true
  ```

  SQLite needs no server. Keep its file in a named volume so it survives deploys:

  ```yaml
  services:
    web:
      environment:
        DATABASE_URL: sqlite:///data/app.db
      volumes: [data:/data]
  volumes:
    data:
  ```

- **Server page**: open ports (including ones Docker publishes past ufw), fail2ban, SSH hardening, pending updates with one-click upgrade, reboot.

  <img src="docs/server.webp" width="640" alt="Server page with checks, open ports, firewall and updates">

- **Alerts** by email (Resend or Cloudflare), Slack or a signed webhook when an app goes down, a deploy fails, the disk fills, CPU or memory stay high, Docker or Caddy stop, a port opens to the internet, or a cron job fails. Each alert shows what broke, since when, the last log lines, a fix when one is known and a link into the panel; another follows when it recovers. Set the channels and turn rules on or off at `/server/alerts`.

  <p>
  <img src="docs/alerts.webp" width="49%" alt="Alerts page with email, Slack and webhook channels and seven rules">
  <img src="docs/alert-mail.webp" width="49%" alt="Alert mail saying storefront is down, with its last log lines">
  </p>

- **Command palette** with ⌘K (Ctrl+K): find an app, → for its actions (deploy, logs, terminal, variables, domain, run a cron job, copy URL), ⌫ to go back. On an app page it opens inside that app. ⇧⌘D deploys and ⇧⌘L opens logs.

  <img src="docs/palette.webp" width="640" alt="Command palette open on the demo app, listing its actions with shortcuts">

- **Mandatory two-step sign-in** (TOTP).

  <img src="docs/sign-in-code.webp" width="360" alt="Six-digit code step of the sign-in">

- 10 languages: English, Arabic (right to left), Spanish, French, German, Portuguese, Japanese, Simplified Chinese, Turkish and Russian. Pick one from the top bar.

  <img src="docs/apps-pt.webp" width="640" alt="Apps screen in Portuguese">

## Requirements

| | |
|---|---|
| OS | Ubuntu 22.04+ or Debian 12+, x86_64 |
| Installed first | Docker with the Compose plugin |
| RAM | 512 MB plus what your apps and their builds use |
| Disk | 100 MB plus your app images |
| Ports | 22 for the tunnel, 80 and 443 for webhooks and app domains |

Each app needs a Compose file (`compose.yaml` or `docker-compose.yml`) at the repo root. The largest Docker build sets the real minimum RAM: Tatu itself uses 54 MB.

## Install

On the server, as root:

```sh
curl -fsSL https://github.com/candidosales/tatu/releases/latest/download/install.sh \
  | bash -s -- --domain hooks.example.com --email you@example.com
```

`--domain` is the public hostname for webhooks; point its DNS at the server. `--email` is the Let's Encrypt contact. The script downloads the latest release, checks its SHA-256, creates a `tatu` system user, installs Caddy and the systemd units, and starts Tatu.

Or install the `.deb` from the [latest release](https://github.com/candidosales/tatu/releases/latest), then pass the two values to the installer. On Ubuntu 22.04, which has no `caddy` package, add [Caddy's apt repo](https://caddyserver.com/docs/install#debian-ubuntu-raspbian) first.

```sh
apt install ./tatu_<version>_amd64.deb
/usr/lib/tatu/deploy/install.sh --domain hooks.example.com --email you@example.com
```

Create your user:

```sh
tatu task user:create email:you@example.com name:You password:...
```

From your machine, open the tunnel and visit <http://localhost:5150>. The first sign-in shows a QR code for your authenticator app.

```sh
ssh -L 5150:127.0.0.1:5150 root@your-server
```

To upgrade, run the same `curl` line or `apt install` the new `.deb`. The installer is idempotent. `apt remove tatu` stops Tatu and keeps `/srv/tatu` (apps, database, keys). Moving from Dokploy? Follow [Moving from Dokploy](docs/migrate-from-dokploy.md).

## Configuration

`/srv/tatu/tatu.env`, mode 0600, read by systemd. The installer fills in the paths and a random session secret.

| Variable | Default | Description |
| :--- | :--- | :--- |
| `TATU_HOOKS_SITE` | required | Public hostname Caddy serves `/hooks/*` on |
| `TATU_CADDY_GLOBAL` | `""` | Caddy global options, usually `email you@example.com` |
| `TATU_SESSION_SECRET` | generated | Signs session cookies; at least 32 random bytes |
| `HOST` | required | Panel URL, `http://127.0.0.1:5150` |
| `DATABASE_URL` | required | SQLite file, `sqlite:///srv/tatu/tatu.sqlite?mode=rwc` |
| `PORT` | `5150` | Panel port |
| `BINDING` | `127.0.0.1` | Panel address; keep it local |
| `TATU_WEB_DIR` | `frontend/dist` | Built frontend |
| `TATU_APPS_DIR` | `/srv/tatu/apps` | One checkout per app |
| `TATU_LOGS_DIR` | `/srv/tatu/logs` | Deploy logs |
| `TATU_ENV_DIR` | `/srv/tatu/env` | Per-app `.env` files |
| `TATU_KEYS_DIR` | `/srv/tatu/keys` | Per-app deploy keys |
| `TATU_CADDYFILE` | `/srv/tatu/Caddyfile` | Caddyfile Tatu writes |
| `TATU_ROOT_SOCKET` | `/run/tatu-root.sock` | Root helper socket |
| `LOG_LEVEL` | `info` | Server log level |
| `TATU_ALERT_TO` | `""` | Email for alerts |
| `TATU_ALERT_FROM` | — | Sender, on a domain verified with the provider |
| `TATU_MAIL_PROVIDER` | `resend` | `resend` or `cloudflare` |
| `TATU_MAIL_KEY` | — | Resend API key, or Cloudflare API token with email send permission |
| `TATU_CF_ACCOUNT` | — | Cloudflare account id, with `cloudflare` |
| `TATU_SLACK_URL` | `""` | Slack incoming webhook URL |
| `TATU_WEBHOOK_URL` | `""` | URL that receives each alert as signed JSON |
| `TATU_WEBHOOK_SECRET` | — | Signing secret, with `TATU_WEBHOOK_URL` |
| `TATU_ALERT_CPU` / `TATU_ALERT_MEM` | `90` | Percent that, held for 5 checks, sends an alert |
| `TATU_ALERT_EVERY` | `60` | Seconds between checks |

Alerts go out once when something breaks and once when it recovers: CPU or memory over the limit, Docker or Caddy down, a full disk, a port open to the internet, an app with a crashed or stopped container, a failed deploy. They go to every channel set: email, Slack, webhook. With none set, alerts are off. The alerts page in the panel changes these settings without a restart.

The webhook receives a `POST` with this JSON body:

```json
{
  "event": "down",
  "rule": "apps",
  "key": "app shop",
  "ok": false,
  "title": "shop is down",
  "at": "2026-12-12T11:51:24Z",
  "rows": { "Service": "web · exited", "Server": "vps-1" },
  "log": ["…last log lines…"],
  "fix": null,
  "url": "https://tatu.example.com/apps/shop/logs"
}
```

`event` is `down`, `resolved`, `deploy_failed` or `test`. An alert and its `resolved` share `key`. `X-Tatu-Signature: sha256=<hex>` is the HMAC-SHA256 of the raw body with the secret; compare it before trusting the body:

```sh
printf '%s' "$BODY" | openssl dgst -sha256 -hmac "$TATU_WEBHOOK_SECRET" | sed 's/^.* /sha256=/'
```

Saving a webhook URL in the panel makes a new secret and shows it once.

## CLI

`tatu` on the server runs as the `tatu` user with the production environment.

| Command | What it does |
| :--- | :--- |
| `tatu task user:create email:… name:… password:…` | Create the panel user |
| `tatu task user:totp_reset email:…` | Lost phone: next sign-in enrolls a new authenticator |
| `tatu task deploy slug:…` | Deploy an app from the shell |
| `tatu task caddy:sync` | Rebuild the Caddyfile from the apps table |

## Development

```sh
cargo loco start                          # backend on :5150
cd frontend && pnpm install && pnpm dev   # UI, proxies /api to the backend
```

Before a change is done:

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
cd frontend && npx vp check
```

End-to-end suites in `e2e/` run against real Docker and Caddy and leave logs and screenshots in `e2e/artifacts/`.

## Out of scope

One server, one user. No backups, metrics, teams or multi-server clusters. Tatu deploys Compose apps and keeps the server tidy; everything else stays in your Compose files.

Built with [Loco](https://loco.rs), React, TanStack Router, Tailwind and Caddy. MIT licensed, see [LICENSE](LICENSE).
