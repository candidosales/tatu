---
title: Upgrade and remove
description: Update the installed release, verify service health or retire the panel while preserving application data.
---

## Before upgrading

Read the [changelog](https://github.com/candidosales/tatu/blob/main/CHANGELOG.md) and [back up panel state and app data](/tatu/backups/). Wait for deployments to finish. The installer restarts Caddy and Tatu. Schedule around time-sensitive cron jobs and pushes.

Run `dpkg-query -W tatu` to check for a Debian package. For a script installation, check `tatu version` and keep a record of the release you installed.

## Use the original installation method

- **Script** — rerun the [one-command installer](/tatu/install/#install-with-one-command) with your existing values. It replaces release files and keeps the existing environment file. The flags fill initial placeholders. Edit [configuration](/tatu/configuration/) to change an existing hostname or email.
- **Debian package** — download the new package and its checksum into a clean directory. Verify it with `sha256sum -c tatu_*_amd64.deb.sha256`, then run `apt install ./tatu_*_amd64.deb` as root. The package runs the installer on upgrade.

Check `systemctl is-active tatu caddy tatu-root.socket`, open the panel through the tunnel and load a public app. Confirm the latest deployment and upcoming jobs. If startup fails, [read the logs](/tatu/troubleshooting/) before retrying. A previous release may require its matching database backup.

## Restrict SSH access

Follow the [SSH access guide](/tatu/server/#restrict-ssh-access) to review, test and confirm a change. Tatu saves the rules in `/etc/tatu-ssh.nft` and keeps a separate copy in `/etc/tatu-ssh.confirmed` for rollback and boot. The `tatu-access.service` unit runs `/usr/local/lib/tatu-access` at boot to restore the dedicated `inet tatu_ssh` table from that copy. Editing or deleting the `.nft` file triggers a warning and blocks new changes until the files agree. Check these rules after changing SSH ports or reloading other firewalls. Removing the panel leaves the restriction and boot helper in place. To retire the restriction, first configure replacement protection, then use **Remove restriction** and test before confirming.

## Retire the panel

Plan who will serve existing domains and manage running containers. Disable incoming deploy hooks and scheduled work. Save your backups before removing anything.

For a **Debian package**, `apt remove tatu` stops and disables the panel and helper socket and removes their units, the CLI wrapper and Caddy override. It keeps `/srv/tatu`.

For a **script installation**, there is no package to remove. To stop the panel and prevent automatic startup, run as root on the server:

```sh
systemctl disable --now tatu.service tatu-root.socket
```

After moving traffic, archive the installer-owned files listed below outside systemd's unit paths and the executable search path. Check for local changes first.

- `/etc/systemd/system/tatu.service`
- `/etc/systemd/system/tatu-root.socket` and `tatu-root@.service` in the same directory
- `/etc/systemd/system/caddy.service.d/tatu.conf`
- `/usr/local/bin/tatu`

Run `systemctl daemon-reload`. For either method, check the replacement Caddy configuration before its next restart. Removing the override changes what Caddy loads on startup. Running containers, named volumes, the system user, firewall rules and files under `/srv/tatu` need separate decisions.
