---
title: Troubleshooting
description: Diagnose installation, SSH tunnel, deployment, webhook, DNS, database and notification problems.
---

Start with the first step that failed. A healthy panel, successful deployment and working public domain are separate checks.

## The panel won't open

Run on the server as root.

```sh
systemctl status tatu caddy tatu-root.socket --no-pager
journalctl -u tatu -n 80 --no-pager
curl -I http://127.0.0.1:5150/
```

If Tatu never started, check for unresolved `CHANGE_ME` values in `/srv/tatu/tatu.env` and review the startup error. If the server answers locally, reopen the [tunnel](/tatu/install/#open-the-panel). When your computer's port 5150 is busy, forward another local port and open the matching URL.

```sh
ssh -N -L 5151:127.0.0.1:5150 you@your-server
```

Use `http://localhost:5151` in this example. OAuth callbacks and MCP clients must use that same local address. Lost your authenticator? Use [the TOTP reset task](/tatu/cli/#manage-users).

## SSH restrictions are unavailable

If **Firewall & SSH** shows a pending change, finish testing it or let it roll back. Otherwise, run these read-only checks as root on the server.

```sh
command -v nft
sshd -T | grep '^port '
systemctl is-enabled tatu-access.service
journalctl -u tatu-access.service -b --no-pager
```

Editing requires the `nftables` package and exactly one SSH port. If the helper or unit is missing after an upgrade, check that you updated the [whole installation](/tatu/maintenance/), including the installer files.

If Tatu reports that rules changed, keep your current connection open. Compare `/etc/tatu-ssh.nft` with `/etc/tatu-ssh.confirmed`, the snapshot used for rollback and boot. If the `.nft` file is missing or different, verify the snapshot against `nft list table inet tatu_ssh` and the current SSH port after any trial ends. Restore the `.nft` file from the verified snapshot before making further changes. A firewall reload or a port change can invalidate the previous check. Before the first confirmation or after removing the restriction, both files and the table can be absent.

## The build or deployment failed

Read the first error in the deployment log. Later rollback messages describe recovery and can obscure the original cause.

| Symptom | Next check |
|---|---|
| Repository missing or clone denied | Confirm repository access, exact branch and [connection type](/tatu/git/). For a deploy key, try **Test clone**. |
| No Compose file or Dockerfile | Check the [supported filenames](/tatu/apps/#compose) at the root of the deployed branch. |
| Missing variable | Save it under Variables, reference it in the service and deploy again. |
| `--wait-timeout` unknown | Check `docker compose version` and update the Compose plugin on the server. |
| Address already in use | Choose a free host port and update both Compose and Domain. |
| Unhealthy or restarting | Read the failed service's last lines in the deployment log, then review the health command and startup time. Verify required databases are running. |
| Rollback failed | Inspect the rollback log, current variables and data compatibility. `rebuilding it` means no pinned images existed and the old commit had to build again. Fix or revert the tracked branch and redeploy. |
| No space left | Check `df -h /srv/tatu` and `docker system df`. Tatu prunes unused images and week-old build cache after each successful deploy, so look first at volumes, logs and other projects. |

## The app builds but HTTPS fails

Check the [local port](/tatu/domains/) first and adapt this example to your app.

```sh
curl -i http://127.0.0.1:8080/
journalctl -u caddy -n 80 --no-pager
```

- **Connection refused** — check the host port mapping and the app's listening address inside the container. Redeploy Dockerfile-only apps after configuring a port.
- **502** — check that the domain proxies to the host port and that the service answers HTTP there.
- **`ports_in_use`** — another proxy may own ports 80 or 443. Follow the [cutover procedure](/tatu/migrate-from-dokploy/#cut-over) before stopping a live proxy.
- **Certificate pending** — check both A and AAAA records and inbound access to ports 80 and 443. Read the certificate error in Caddy's log.

## A push did nothing

Check [provider delivery results](/tatu/git/#verify-a-push). If the provider cannot connect to a fresh installation, confirm that you [activated the webhook site](/tatu/install/#activate-webhooks). A working SSH tunnel only verifies the private panel.

## Data or jobs look wrong

- **Empty database after migration** — pause writes and check the Compose project name, volume and mount path against the [migration inventory](/tatu/migrate-from-dokploy/#move-persistent-data).
- **Database hostname fails** — check the consuming service joined the [tatu network](/tatu/databases/#connect-an-app-to-postgres). Desktop clients need the tunnel address.
- **Cron job failed** — verify the [local port, GET path and response](/tatu/cron/), then use **Run now**.
- **Alert missing** — check saved channels, disabled rules and thresholds. [Send a test](/tatu/alerts/) and inspect the Tatu journal.

If you need help, include the Tatu version, OS, Compose version, failed step and a short redacted log excerpt in a [GitHub issue](https://github.com/candidosales/tatu/issues). Remove credentials, tokens and private URLs first.
