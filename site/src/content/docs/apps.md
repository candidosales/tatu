---
title: Apps
description: Deploy Docker Compose apps on push, with rollback, domains, variables, logs and cron jobs.
---

Each app is a Git repo with a Compose file (`compose.yaml` or `docker-compose.yml`) or a Dockerfile at its root.

## Compose or a Dockerfile

A repo without a Compose file deploys its Dockerfile as one service, `app`, on the app's port, with `PORT` set. Compose apps show one chip per service in the header, with its state, exit code or port.

![App header with its Compose services: web, worker, db and an exited migrate job](../../../../docs/services.webp)

## Deploy on push

Push to GitHub or GitLab (gitlab.com or self-hosted), or press Deploy. The log streams live. One deploy per app runs at a time.

![Apps screen with a deploy streaming its build log](../../../../docs/apps.webp)

`/hooks/<slug>` accepts GitHub's HMAC-SHA256 signature or GitLab's `X-Gitlab-Token`. The payload only triggers a deploy; the repo and branch come from Tatu's database.

## Rollback

A deploy that fails to build, exits, or crash-loops (checked ten seconds after it starts) is marked failed, and the last working commit comes back up.

![Failed deploy whose web service crashed on start, rolled back to the previous commit](../../../../docs/rollback.webp)

## Domains with HTTPS

Caddy serves each app's domain with a Let's Encrypt certificate. Tatu writes the whole Caddyfile, validates it with Caddy, and only then swaps it in, so a rejected domain leaves the live sites untouched.

![Domain tab with the domain, local port and the generated Caddy block](../../../../docs/domain.webp)

## Variables

Each app has its own `.env`, stored at mode 0600 and edited in the browser. `${VAR}` in the compose file takes its value from this tab.

![Variables tab with masked environment values](../../../../docs/variables.webp)

## Logs and terminal

Container logs and a terminal into any running service.

![Container logs with error and warning counters](../../../../docs/logs.webp)

![Terminal inside the web container](../../../../docs/terminal.webp)

## Cron jobs

A job is a path, a five-field crontab and a timezone. Tatu calls `http://127.0.0.1:<app port><path>` when the crontab matches, keeps the last 50 runs with HTTP status, duration and the first 2 KB of the response, and alerts while the latest run failed. Run now from the tab or over MCP.

![Cron tab with a job open: path, crontab, timezone, next runs and the last responses](../../../../docs/cron.webp)

## Command palette

⌘K (Ctrl+K) finds an app; → lists its actions (deploy, logs, terminal, variables, domain, run a cron job, copy URL); ⌫ goes back. ⇧⌘D deploys and ⇧⌘L opens logs.

![Command palette open on the demo app, listing its actions with shortcuts](../../../../docs/palette.webp)
