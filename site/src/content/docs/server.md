---
title: Server
description: Read host checks, understand exposed ports and plan system updates, SSH changes and reboots.
---

Open **Server** to review the host. Expand a row for details before acting. The page lists the most urgent checks first.

![Firewall and SSH details showing separate IPv4 and IPv6 policies and example trusted sources](../../../../docs/firewall-ssh.png)

## What is public

The panel and [MCP](/tatu/mcp/) use the SSH tunnel. Caddy serves the webhook paths and configured app domains. The installer sets Docker's default bind address to `127.0.0.1`, so `8080:80` in Compose stays off the internet. Docker skips UFW, so `0.0.0.0:8080:80` is public even with UFW active. On a server whose `/etc/docker/daemon.json` already existed, the installer prints the line to add.

## Read the firewall checks

Open **Firewall & SSH → Inbound default**. Read the IPv4 and IPv6 columns separately.

| Row | What it tells you |
| --- | --- |
| Inbound default | The default policy of the host's INPUT chain. A deny default can still have exceptions. |
| UFW · SSH | Which sources match UFW allow or rate-limit rules for the SSH port. |
| Tatu · SSH | Which sources pass Tatu's additional SSH restriction. Other firewall rules can still block them. |

For example, UFW can show **Any source** while Tatu lists only your office network. Both rules apply. **Unknown** means Tatu could not verify the setting. The page cannot see your hosting provider's firewall or evaluate every custom rule.

## Restrict SSH access

Editing requires systemd, the `nft` command from the `nftables` package and a single port reported by `sshd -T`. Verify that the displayed port matches the SSH listener. Keep your original session open and make sure you can use the provider's console.

1. In **Firewall & SSH**, enter up to 16 comma-separated IP addresses or CIDR networks under **Trusted sources**. Include the source address the server sees for your connection. If you use a VPN, check its exit address.
2. Select **Review**. Check both address families. If you list only IPv4 addresses, Tatu blocks new remote SSH connections over IPv6, and vice versa.
3. Select **Apply**. The server schedules rollback in 60 seconds, even if the dashboard disconnects.
4. In another terminal, open a new connection without reusing the existing SSH session. Replace the user and host below and add `-p PORT` if needed.

   ```sh
   ssh -S none you@your-server
   ```

5. If you get a shell, select **I got in, confirm**. If the login fails, select **Undo** or let the timer expire. Verify that a new login works before closing your original session.

**Remove restriction** uses the same review and confirmation steps. Check the remaining firewall rules first. Removing Tatu's restriction may make SSH reachable from additional networks.

See [how confirmed rules survive a reboot](/tatu/maintenance/#restrict-ssh-access) and [what to check if editing is unavailable](/tatu/troubleshooting/#ssh-restrictions-are-unavailable).

## SSH and fail2ban

Check the fail2ban status and recent SSH activity together when investigating login problems. Changes here affect access to the whole host, including the tunnel you use for Tatu.

## Updates and reboot

Review pending system packages and [back up data](/tatu/backups/) before upgrading. Packages can restart services. Schedule a reboot when interruption is acceptable and verify app restart policies first. Afterward reconnect your SSH tunnel, check the services and test a public request. For a script-installed Tatu release, follow [Upgrade and remove](/tatu/maintenance/).

## How actions run

The panel runs under the `tatu` account with [Docker group access](https://docs.docker.com/engine/install/linux-postinstall/). Treat panel access as administrative access to the host. A separate root helper handles supported server actions over `/run/tatu-root.sock`. If the page fails while app deployments work, check `systemctl status tatu-root.socket` and the [service logs](/tatu/troubleshooting/).
