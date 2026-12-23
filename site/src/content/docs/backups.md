---
title: Backups and restore
description: Protect panel state, application databases and file uploads, then test a recovery on a separate host.
---

Tatu copies its own state and every Postgres, MySQL, MariaDB and MongoDB app to an S3-compatible bucket each night. Each copy is encrypted on the server before upload. Tatu's state is its database, `tatu.env`, every app's variables and the SSH keys. Redis, uploaded files and other volumes are not included. [Copy them by hand](#inventory-what-you-need).

## Schedule backups

1. Create a private bucket on Cloudflare R2, Backblaze B2 or AWS S3, and an access key limited to that bucket.
2. Open **Server → Backups**. Enter the endpoint, bucket, access key and secret key. Pick the time and how many copies of each database to keep.
3. Click **Test upload**, then **Save**.
4. Click **Download it now** and keep `tatu-backup.key` off the server, for example in a password manager.

:::caution
No one can open a copy without the key, including you. It lives at `/srv/tatu/keys/_backup.age`. If the server is lost and you have no other copy of the key, the backups are lost with it.
:::

| Provider | Endpoint |
|---|---|
| Cloudflare R2 | `https://<account-id>.r2.cloudflarestorage.com` |
| Backblaze B2 | `https://s3.<region>.backblazeb2.com` |
| AWS S3 | `https://s3.<region>.amazonaws.com` |

Copies are named `tatu-<id>/<app>/<UTC time>.<ext>.age`, and `_panel/` holds Tatu's own. The id comes from the key, so servers with different keys can share a bucket. Past the number to keep, the oldest are deleted. Copies made by **Back up now** end in `-manual` and are counted apart, so they never push a nightly one out. A database switched off on the page is skipped. **Back up now** runs every database at once. A failed copy turns the Backups row on the Server page red and, with [alerts](/tatu/alerts/) on, sends a **Backups** alert. So does a copy under half the size of the one before it.

If Tatu is down at the set time, the run starts once it is back. A database that takes over 6 hours to copy and upload counts as failed. A copy is built in `/var/tmp` before it is uploaded, so the disk needs room for the largest one.

- Each Postgres, MySQL and MariaDB copy holds the app's own database. Other databases on the same server, and Postgres roles, are not included. MongoDB users are not restored.
- A failed upload can leave parts in the bucket that still cost money. Add a lifecycle rule that deletes incomplete multipart uploads after a day.

### Restore tests

After each nightly run, Tatu downloads one of the new copies and loads it, so every database gets its turn. An app's copy goes into an empty database of the same image, in a temporary container with no network and a 512 MB limit. The Backups page shows the date of each database's last good test.

A copy that does not load counts as a failed backup. Tatu tests that database again on every run, and deletes none of its old copies until one loads. The test is skipped when the server has less than 1 GB of memory available, or less free disk than twice the database, or when the test runs out of its 512 MB. A skipped test is not a failure and sends no alert.

## Restore from the bucket

On the server, as root:

```sh
tatu task backup:restore app:shop-db
tatu task backup:restore app:shop-db at:2026-12-20T030000Z
```

The first command takes the newest copy and `at:` picks one by its time. After you type `yes`, the copy replaces what the app's database holds, tables made since included. MongoDB is the exception: collections and databases made since stay. Opening a database on the Backups page shows its command.

Tatu opens the whole copy before it touches the database, so a wrong key or a damaged copy changes nothing. Postgres loads the copy next to the live database and then swaps them, which needs disk room for both; if it fails, the live one stays. MySQL, MariaDB and MongoDB are replaced in place. If that load fails, fix the cause and run the command again.

`app:_panel` writes Tatu's files to the folder `/srv/tatu/<time>/` and leaves the running panel alone. To use them:

```sh
cd /srv/tatu
systemctl stop tatu
rm -f tatu.sqlite-wal tatu.sqlite-shm
cp -a <time>/tatu.sqlite <time>/env <time>/keys <time>/.ssh .
systemctl start tatu
```

The folder also holds the old `tatu.env`, with the mail and alert settings. Copy the lines you need into `/srv/tatu/tatu.env` before the start. The folder holds secrets, so delete it when you are done.

## Restore on a new server

1. Install Tatu. Before you open the Backups page, put the saved key in place as root:

   ```sh
   install -d -o tatu -g tatu -m 0700 /srv/tatu/keys
   install -o tatu -g tatu -m 0600 tatu-backup.key /srv/tatu/keys/_backup.age
   ```

2. Enter the same bucket under **Server → Backups** and save.
3. Restore `app:_panel` and copy its files in as shown above. This brings back the old users, apps, variables, integrations and settings. Sign in with the old server's user and password.
4. Deploy each database app, for example with `tatu task deploy slug:shop-db`. It starts empty, with its old password. If you had created Postgres roles or MongoDB users of your own, create them again. Then run its `backup:restore`.
5. Deploy the other apps.

Two servers with the same key write to the same folder and delete each other's old copies. Before you restore, switch off backups on the old server if it still runs. On a rehearsal server, use a key that can only read the bucket.

## Open a copy without Tatu

On any computer with [age](https://age-encryption.org) and the downloaded key:

```sh
age -d -i tatu-backup.key -o shop.dump 2026-12-20T030000Z.dump.age
```

| Copy | Restore with |
|---|---|
| `.dump` (Postgres) | `pg_restore --clean --if-exists --no-owner -d <db> shop.dump` |
| `.sql.gz` (MySQL / MariaDB) | `gunzip -c shop.sql.gz | mysql <db>` or `gunzip -c shop.sql.gz | mariadb <db>` |
| `.archive` (MongoDB) | `mongorestore --archive=shop.archive --gzip --drop --nsExclude 'admin.system.*'` |
| `.tar.gz` (Tatu) | `tar -xzf`, then copy the files into `/srv/tatu` while Tatu is stopped |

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
