---
title: Server
description: Open ports, firewall, fail2ban, SSH hardening and updates from the panel.
---

The server page shows open ports (including ones Docker publishes past ufw), fail2ban, SSH hardening, pending updates with one-click upgrade, and reboot.

![Server page with checks, open ports, firewall and updates](../../../../docs/server.webp)

The panel runs as the unprivileged `tatu` user. These actions go through a root helper over a Unix socket. It knows a fixed list of actions and checks every argument.

## What is public

The panel listens on `127.0.0.1` and you reach it through an SSH tunnel. Publicly, Caddy serves only `/hooks/*` and the domains of your apps.
