---
title: Server
description: Read host checks, understand exposed ports and plan system updates, SSH changes and reboots.
---

Open **Server** to review the host. Expand a row for details before acting. The page lists the most urgent checks first.

![Server page showing host checks, ports, firewall and updates](../../../../docs/server.webp)

## What is public

The panel and [MCP](/tatu/mcp/) use the SSH tunnel. Caddy serves the webhook paths and configured app domains. Separately, Docker can publish container ports on every interface, even with UFW active. For a service behind Caddy, use a mapping such as `127.0.0.1:8080:80` in Compose, redeploy and check the port list again.

## Firewall, SSH and fail2ban

Review the host's SSH port and ensure you have another way to reach the machine before changing access settings. Keep your original session open. After an SSH change, test a fresh login in another terminal before confirming the pending change in Tatu. If the new login fails, let the displayed rollback timer expire and recheck access.

Check the fail2ban status and recent SSH activity together when investigating login problems. Changes here affect access to the whole host, including the tunnel you use for Tatu.

## Updates and reboot

Review pending system packages and [back up data](/tatu/backups/) before upgrading. Packages can restart services. Schedule a reboot when interruption is acceptable and verify app restart policies first. Afterward reconnect your SSH tunnel, check the services and test a public request. For a script-installed Tatu release, follow [Upgrade and remove](/tatu/maintenance/).

## How actions run

The panel runs under the `tatu` account with [Docker group access](https://docs.docker.com/engine/install/linux-postinstall/). Treat panel access as administrative access to the host. A separate root helper handles supported server actions over `/run/tatu-root.sock`. If the page fails while app deployments work, check `systemctl status tatu-root.socket` and the [service logs](/tatu/troubleshooting/).
