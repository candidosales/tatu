---
title: Backups and restore
description: Protect panel state, application databases and file uploads, then test a recovery on a separate host.
---

Tatu does not schedule backups. Decide how much data you can afford to lose, schedule copies accordingly and keep encrypted copies off the server. A Git rollback only recovers code.

## Inventory what you need

| Data | Where to look |
|---|---|
| Panel users, apps, integrations, deployment history and cron definitions | `/srv/tatu/tatu.sqlite` |
| Service settings, app variables and keys | `/srv/tatu/tatu.env`, `env/`, `keys/` and `.ssh/` |
| Checkouts, generated Compose files and logs | `/srv/tatu/apps/` and `/srv/tatu/logs/` |
| Database contents and uploaded files | Docker volumes, bind mounts and any external storage your app uses |
| Release and local overrides | Installed release version, custom paths and systemd configuration |

The paths above assume the [default configuration](/tatu/configuration/). The panel database contains sensitive integration settings. Treat the entire archive as private.

## Copy panel state

For a simple offline copy, wait for deployments and jobs to finish. Pause pushes and other changes. The following example runs as root in Bash on a server where Tatu is running. It briefly stops the panel, so webhook delivery and scheduled jobs can be missed. Running application containers continue independently.

```bash
(
  set -eu
  umask 077
  archive="/root/tatu-$(date -u +%Y%m%dT%H%M%SZ).tar.gz"
  systemctl stop tatu
  trap 'systemctl start tatu' EXIT
  tar -C /srv -czf "$archive" tatu
  tar -tzf "$archive" >/dev/null
  printf 'Panel archive: %s\n' "$archive"
)
systemctl is-active tatu
```

Require both a successful archive and an active service. Copy the archive off the host securely. If your checkouts contain live application data, stop writes there separately. This archive does **not** include Docker's named volumes.

## Copy application data

Use the engine's backup method for running databases. Record the engine version, role names and database name beside each backup. Keep the matching application variables. Use a consistent point in time for related uploads and database records.

| Engine | Backup and recovery method |
|---|---|
| [Postgres](https://www.postgresql.org/docs/17/backup-dump.html) | Dump with `pg_dump`. Restore a custom archive with `pg_restore` or a SQL dump with `psql`. Account for roles separately. |
| [MySQL](https://dev.mysql.com/doc/refman/8.4/en/backup-and-recovery.html) / [MariaDB](https://mariadb.com/docs/server/server-usage/backup-and-restore) | Use the matching engine's dump tool and import into a compatible empty database. Include routines and events if used. |
| [MongoDB](https://www.mongodb.com/docs/database-tools/mongodump/) | Pair `mongodump` with `mongorestore`. Plan a consistent snapshot if writes continue. |
| [Redis](https://redis.io/docs/latest/operate/oss_and_stack/management/persistence/) | Check the active persistence mode and preserve the required snapshot or append-only files. |
| [SQLite](https://www.sqlite.org/backup.html) | Use SQLite's online backup facility or stop writers before copying the database directory. |

For a Postgres template named `shop-db`, open the [SSH tunnel](/tatu/databases/#connect-from-your-computer) on local port `15432`. On your computer with compatible PostgreSQL client tools, substitute the actual username and database from **Connection**. Enter the password when prompted.

```sh
pg_dump -h 127.0.0.1 -p 15432 -U shop_db -W -Fc -f shop.dump shop_db
pg_restore --list shop.dump
```

Test on a **separate, empty** database. Here a second tunnel on `15433` reaches the recovery server. The example restores objects under the recovery user without production grants.

```sh
pg_restore --exit-on-error --no-owner --no-privileges -h 127.0.0.1 -p 15433 -U recovery -W -d recovery shop.dump
```

Verify row counts and a representative application query. Listing the archive alone cannot prove the data is usable.

## Rehearse a full restore

1. Prepare an isolated host with the same Tatu release, Docker and Caddy. Prevent real notifications, push events and scheduled work from reaching production. Stop the fresh Tatu service before replacing state.
2. Extract the panel archive into a separate directory. Inspect the paths. Restore the SQLite files, settings, variables, keys, known hosts and app files into their configured locations. Preserve restrictive modes and match ownership to the new host's `tatu` account. Use the installed binaries and service units for that release.
3. Restore volumes and bind mounts before starting their consumers. Check Compose project names and the mounted paths. Start databases first and verify their contents before deploying dependent apps.
4. Start Tatu with schedules isolated. Check sign-in, app settings, deployments and a sample read and write. Confirm the intended branch head before deploying, since Tatu fetches the branch again.
5. For a real replacement, retire the old writers before switching traffic. Reapply domains with `tatu task caddy:sync` when the ports are available. Verify webhooks, alerts and jobs. Record the elapsed recovery time and any missing steps.
