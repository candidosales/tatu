---
title: Databases
description: Postgres, MySQL, MariaDB, MongoDB and Redis from a template.
---

On the apps screen, **new database** creates Postgres 17, MySQL 8.4, MariaDB 11.4, MongoDB 8 or Redis 7, no repo needed. Tatu generates the password, keeps the data in a named volume and publishes the port on `127.0.0.1` only.

![The new database picker: Postgres, MySQL, MariaDB, MongoDB and Redis, a name and Create](../../../../docs/new-database.webp)

The connection tab shows the URL, an SSH tunnel command and the lines an app adds to join the `tatu` network:

```yaml
services:
  web:
    environment:
      DATABASE_URL: ${DATABASE_URL}   # set it in the Variables tab
    networks: [tatu, default]
networks:
  tatu:
    external: true
```

## SQLite

SQLite needs no server. Keep its file in a named volume so it survives deploys:

```yaml
services:
  web:
    environment:
      DATABASE_URL: sqlite:///data/app.db
    volumes: [data:/data]
volumes:
  data:
```
