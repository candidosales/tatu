---
title: Install
description: Install Tatu on Ubuntu or Debian with one line or a .deb package.
---

## Requirements

| | |
|---|---|
| OS | Ubuntu 22.04+ or Debian 12+, x86_64 |
| Installed first | Docker with the Compose plugin |
| RAM | 512 MB plus what your apps and their builds use |
| Disk | 100 MB plus your app images |
| Ports | 22 for the tunnel, 80 and 443 for webhooks and app domains |

The largest Docker build sets the real minimum RAM: Tatu itself uses 54 MB.

## One line

On the server, as root:

```sh
curl -fsSL https://github.com/candidosales/tatu/releases/latest/download/install.sh \
  | bash -s -- --domain hooks.example.com --email you@example.com
```

`--domain` is the public hostname for webhooks; point its DNS at the server. `--email` is the Let's Encrypt contact. The script downloads the latest release, checks its SHA-256, creates a `tatu` system user, installs Caddy and the systemd units, and starts Tatu.

## From the .deb

Download the `.deb` from the [latest release](https://github.com/candidosales/tatu/releases/latest), then pass the two values to the installer. On Ubuntu 22.04, which has no `caddy` package, add [Caddy's apt repo](https://caddyserver.com/docs/install#debian-ubuntu-raspbian) first.

```sh
apt install ./tatu_<version>_amd64.deb
/usr/lib/tatu/deploy/install.sh --domain hooks.example.com --email you@example.com
```

## Create your user

```sh
tatu task user:create email:you@example.com name:You password:...
```

## Open the panel

The panel listens on `127.0.0.1` only. From your machine, open a tunnel and visit <http://localhost:5150>:

```sh
ssh -L 5150:127.0.0.1:5150 root@your-server
```

The first sign-in shows a QR code for your authenticator app. Two-step sign-in is mandatory.

![Six-digit code step of the sign-in](../../../../docs/sign-in-code.webp)

## Upgrade and remove

Run the same `curl` line or `apt install` the new `.deb`; the installer is idempotent. `apt remove tatu` stops Tatu and keeps `/srv/tatu` (apps, database, keys).
