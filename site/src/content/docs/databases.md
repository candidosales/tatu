---
title: Databases
description: Create a database, connect an app over Docker networking and connect a desktop client through SSH.
---

Choose **New database** on the apps screen. Pick an engine, give it a unique slug such as `shop-db` and create it. Tatu generates credentials, starts a `db` service and stores its data in a named volume. Wait for the deployment to succeed before connecting.

![Database picker with five engines, a name and Create](../../../../docs/new-database.webp)

| Template | Internal port | URL format on the tatu network |
|---|---|---|
| Postgres 17 | 5432 | `postgres://USER:PASSWORD@shop-db:5432/DB` |
| MySQL 8.4 | 3306 | `mysql://USER:PASSWORD@shop-db:3306/DB` |
| MariaDB 11.4 | 3306 | `mysql://USER:PASSWORD@shop-db:3306/DB` |
| MongoDB 8 | 27017 | `mongodb://USER:PASSWORD@shop-db:27017/?authSource=admin` |
| Redis 7 | 6379 | `redis://:PASSWORD@shop-db:6379` |

## Connect an app to Postgres

1. Open **Connection** on `shop-db` and copy the URL. The copy includes the real password even when the display is masked.
2. Open the consuming app's **Variables**. Save `DATABASE_URL=` followed by that URL. Keep the password out of Git.
3. Join the service to the external `tatu` network. Merge the following into your existing Compose file. Keep `default` if the app also talks to its own services.
4. Deploy the consuming app. Check its logs and exercise a page that reads the database.

```yaml
services:
  web:
    build: .
    environment:
      DATABASE_URL: ${DATABASE_URL:?Set DATABASE_URL in Variables}
    networks: [tatu, default]
networks:
  tatu:
    external: true
```

Inside `web`, `localhost` points to the web container. Use the database slug and internal port from **Connection**. Add workers that need the database to the same network. For a Dockerfile-only app, add a Compose file to declare this network and preserve your [port mapping](/tatu/apps/#compose).

## Connect from your computer

Copy the SSH command from **Connection**, replace the login and server, and run it locally. The template publishes a separate, automatically selected port on the server's loopback address. For example, if Tatu shows server port `49160` and local port `5432` is busy, use this tunnel.

```sh
ssh -N -L 15432:127.0.0.1:49160 you@your-server
```

Point your client at `127.0.0.1` port `15432`. Keep the database name, username, password and any URL options from **Connection**. For Postgres, try `SELECT current_database(), current_user;` to check the connection.

## Preserve the data

[Back up and test a restore](/tatu/backups/) before upgrades, credential changes or deletion. Treat the generated variables as initialization settings. Editing a password variable alone may leave the running database using its old password. Change credentials in the engine, update dependent apps and verify each connection.

Deleting the database app removes its saved variables even if you keep the volume. Record the volume name and credentials securely first. Selecting volume removal can permanently delete the data.

## SQLite

SQLite runs inside your application. Mount a named volume at the directory containing the file. Adapt the URL to your database driver and ensure the app can write to `/data`.

```yaml
services:
  web:
    build: .
    environment:
      DATABASE_URL: sqlite:///data/app.db
    volumes: [data:/data]
volumes:
  data:
```
