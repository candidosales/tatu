---
title: Apps and deployments
description: Configure Compose or a Dockerfile, pass variables to services, inspect failures and understand rollback.
---

Start with [your first deployment](/tatu/quickstart/) or [connect an existing repository](/tatu/git/). Database templates have a [separate setup](/tatu/databases/).

## Compose

Put one of `compose.yaml`, `compose.yml`, `docker-compose.yaml` or `docker-compose.yml` at the repository root. Compose takes precedence over a standalone Dockerfile. Tatu runs the project under the app slug.

This example builds a service from the Dockerfile in your repository. The app must listen on `0.0.0.0:3000` inside the container and serve `/health`. The health check assumes the image includes `wget`.

```yaml
services:
  web:
    build: .
    restart: unless-stopped
    ports: ["127.0.0.1:8080:3000"]
    environment:
      PORT: "3000"
      DATABASE_URL: ${DATABASE_URL:?Set DATABASE_URL in Variables}
    healthcheck:
      test: ["CMD", "wget", "-q", "-O", "-", "http://127.0.0.1:3000/health"]
      interval: 5s
      timeout: 3s
      retries: 8
```

Use **8080** in [Domain](/tatu/domains/). Keep workers and other internal services on the Compose network without publishing extra ports. Each service has its own status in the app header.

![Service states for web, worker, db and an exited migration](../../../../docs/services.webp)

## Dockerfile only

With just a root `Dockerfile`, Tatu generates a single service called `app` with `restart: unless-stopped` and the app's environment file. For example, a repository with an `index.html` can use this minimal demonstration server.

```dockerfile
FROM python:3-alpine
WORKDIR /site
COPY index.html .
CMD ["sh", "-c", "exec python -m http.server ${PORT:-8080} --bind 0.0.0.0"]
```

Set a domain and port, then **deploy again**. Only when a port is configured does Tatu set `PORT` and map the same port on the host and container. A service with a fixed internal port that differs from the host port needs Compose. Use a production web server for a real site.

## Variables

Save one `NAME=value` per line under **Variables**. Tatu keeps the file outside the checkout at `/srv/tatu/env/<slug>.env` with mode `0600`. Changes take effect on the **next deploy**.

![Variables tab with masked values](../../../../docs/variables.webp)

In Compose, `${DATABASE_URL}` reads a value from that file. Assign it under `environment` to pass it into a service. Dockerfile-only apps receive the file as runtime environment variables. Neither approach copies the file into the image. Keep secrets out of Dockerfile build arguments and build logs.

GitHub and GitLab connections start a deploy immediately. If the build needs a missing value, save it and deploy again.

## Deploy and verify

Push to the tracked branch or press **Deploy**. Wait for any queued or running deploy on this app to finish before starting another. Tatu fetches the branch, resets the checkout to its head and runs Compose with `up -d --build --remove-orphans --wait --wait-timeout 60`. Changes made directly to tracked files on the server can be overwritten. Tatu runs one deploy at a time across all apps, so two builds never compete for memory.

The startup check passes when, within 60 seconds, every container is running and each one with a health check reports healthy. A container that exits with an error, turns unhealthy or is still starting after 60 seconds fails the deploy. Ten seconds later Tatu looks again for crashes and restarts. Without a health check, a running process passes even when it cannot answer requests yet, for example while migrations run. Add a health check that succeeds only once the app serves requests. Verify a real request through the domain too.

![Apps screen with a deployment streaming its build log](../../../../docs/apps.webp)

## Rollback

After a failed build or startup check, Tatu writes the last 50 lines of each failed service's output to the deployment log. It then looks for the most recent successful deployment with a commit, resets the checkout to it and starts the images that deployment ran. Nothing is rebuilt, so the rollback works even when the old version can no longer build. The rolled-back containers get the same crash check. Read the end of the deployment log for `rollback to …: ok` or `failed`. The original deployment stays failed even after successful recovery.

![Failed deployment followed by a rollback](../../../../docs/rollback.webp)

There is no previous commit on a first deployment or a database template. A rollback reuses current variables and persistent data. It cannot undo schema migrations or recover deleted files. Plan [backups](/tatu/backups/) and backward-compatible migrations. Fix or revert the change in Git before deploying again.

After each successful deployment, Tatu tags its images as `tatu-pin/<app>:<service>-<commit>` and removes the tags of older deployments. It then runs `docker image prune -f` and `docker builder prune -f --filter until=168h`. These remove untagged images and build cache unused for a week across the whole server, not only Tatu's. A deployment made before Tatu 0.16 has no tags, so a rollback to it rebuilds the commit.

## Logs and terminal

Use the deployment log for clone, build and startup errors. Use **Logs** for output from a running service. Select the service before opening **Terminal**. Files written only inside the container can disappear when it is replaced.

![Container logs with error and warning counters](../../../../docs/logs.webp)

![Terminal inside the web container](../../../../docs/terminal.webp)

## Volumes

**Volumes** lists the app's named volumes and server folders (bind mounts), each with its size and the services that mount it at which path. `ro` marks a read-only mount. Docker names a volume `<slug>_<name>`; the tab shows `<name>`. Only data under these paths survives a redeploy.

## Cron jobs

[Schedule an HTTP request](/tatu/cron/) to the app's local port, inspect recent results or run a job manually.

## Command palette

Open **⌘K** or **Ctrl+K**. Find an app, press → for actions and ⌫ to go back. On an app page, **⇧⌘D** deploys and **⇧⌘L** opens logs. Database actions include **Connection**.

![Command palette showing app actions](../../../../docs/palette.webp)

## Remove an app

Wait for active deployments to finish and [back up the data](/tatu/backups/). Deleting an app stops its containers and removes its Caddy site, checkout, variables, deploy key, logs and records. Named volumes remain unless you choose to delete volumes. External volumes remain either way. Keep a record of the volume names listed under **Volumes** and connection settings before deleting the app. Remove any manual webhooks and DNS records you no longer need.
