---
title: Install
description: Install Tatu on Ubuntu or Debian, verify the services and sign in over SSH.
---

Use a server where Tatu can manage Caddy. If Traefik already serves your apps, read [Moving from Dokploy](/tatu/migrate-from-dokploy/) before starting.

## Prepare the server

| Requirement | What to check |
|---|---|
| OS | Ubuntu 22.04+ or Debian 12+ with systemd and apt. Release packages target x86_64 (amd64). |
| Docker | Install Docker Engine and the Compose plugin for [Ubuntu](https://docs.docker.com/engine/install/ubuntu/) or [Debian](https://docs.docker.com/engine/install/debian/). |
| Memory | Start with 512 MB plus space for running apps and your largest build ([measured](https://github.com/candidosales/tatu/blob/main/bench/results/2026-12-14-aarch64-min-ram.md); a Next.js build next to two running apps took 660 MiB, [measured](https://github.com/candidosales/tatu/blob/main/bench/results/2026-12-20-aarch64-build-ram.md)). |
| Storage | Budget 100 MB for Tatu plus checkouts, build cache, images, logs and persistent data. |
| Network | SSH access from your computer, usually TCP 22. Allow inbound TCP 80 and 443 for domains and webhooks. Keep 5150 local. |
| DNS | Point a dedicated hostname such as `hooks.example.com` at the server. Reserve a separate hostname for each app. |

Run these checks as root on the server. Expect `x86_64`, a running Docker server and Compose help that includes `--wait-timeout`.

```sh
uname -m
docker version
docker compose version
docker compose up --help | grep -- --wait-timeout
```

The installer needs HTTPS downloads and, on first setup, outbound SSH to GitHub to record its host key. Have `curl`, `openssl` and `openssh-client` available.

:::caution[Already using Caddy?]
The installer replaces the service's startup configuration with a systemd override and restarts Caddy using `/srv/tatu/Caddyfile`. Plan how to move any existing sites first. If UFW is active, the installer allows TCP 80 and 443.
:::

## Install with one command

Replace the webhook hostname and certificate contact email. Run as root.

```sh
curl -fsSL https://github.com/candidosales/tatu/releases/latest/download/install.sh \
  | bash -s -- --domain hooks.example.com --email you@example.com
```

The script downloads and checks the release archive against its SHA-256 file, creates a `tatu` system user with Docker access, installs Git and Caddy if needed, and starts the services. Continue at [Verify the installation](#verify-the-installation).

## Install a Debian package

Alternatively, download the amd64 `.deb` and matching `.sha256` from the [latest release](https://github.com/candidosales/tatu/releases/latest). On Ubuntu 22.04, add [Caddy's apt repository](https://caddyserver.com/docs/install#debian-ubuntu-raspbian) first. Run in a directory containing just one Tatu package and its checksum. Stop if verification fails.

```sh
sha256sum -c tatu_*_amd64.deb.sha256 &&
  apt install ./tatu_*_amd64.deb &&
  /usr/lib/tatu/deploy/install.sh --domain hooks.example.com --email you@example.com
```

## Verify the installation

```sh
systemctl is-active tatu caddy tatu-root.socket
curl -fsS -o /dev/null http://127.0.0.1:5150/
```

Expect three `active` lines and a successful request. If startup fails, see [Troubleshooting](/tatu/troubleshooting/).

## Create your user

In Bash on the server, replace the email and name, then enter a unique password at the prompt. Use at least two characters for the name. Save the user PID printed by the command for [account administration](/tatu/cli/).

```bash
read -rs -p 'Panel password: ' panel_password
echo
tatu task user:create email:you@example.com name:"Your Name" <<< "$panel_password"
unset panel_password
```

## Open the panel

On **your computer**, replace `you@your-server` with your SSH login. Keep the terminal open while you use the panel.

```sh
ssh -N -L 5150:127.0.0.1:5150 you@your-server
```

Visit [localhost:5150](http://localhost:5150). Scan the QR code with an authenticator and enter its six-digit code. Two-step sign-in is required. You can change the panel language on the sign-in screen or in the top bar.

![Six-digit code step of the sign-in](../../../../docs/sign-in-code.webp)

The installer leaves SSH access unchanged. To [restrict SSH to trusted addresses](/tatu/server/#restrict-ssh-access), first make sure you can reach the host through your provider's console.

## Activate webhooks

A fresh Caddyfile starts with just the local admin API. On a new server, once DNS points here and ports 80 and 443 are free, run this as root to load the webhook site even before you have an app domain.

```sh
tatu task caddy:sync
```

Saving a domain also loads the webhook site. Then [watch `/health` from outside](/tatu/alerts/#watch-tatu-from-outside) to hear when Tatu or the server goes down. If another proxy owns those ports, wait for [cutover](/tatu/migrate-from-dokploy/#cut-over).

Next, [deploy your first app](/tatu/quickstart/). For an existing installation, see [Upgrade and remove](/tatu/maintenance/).
