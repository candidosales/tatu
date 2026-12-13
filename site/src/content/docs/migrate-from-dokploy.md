---
title: Moving from Dokploy
description: Move apps from Dokploy to Tatu on the same server, with seconds of downtime.
---

Tatu and Dokploy run side by side on the same server until the cutover, so the apps stay up while you move them.

1. **Install Tatu.** Follow [Install](/tatu/install/). Caddy starts with only its admin API, so nothing public changes yet.
2. **Sign in.** Create your user with `tatu task user:create`, open the SSH tunnel and visit `http://localhost:5150`.
3. **Create each app.** Follow "Connect to GitHub": add the deploy key Tatu shows to the repo and press "Test clone". The private key never leaves the server. Copy the app's `.env` from Dokploy into the variables tab, then set its domain and port.
4. **Deploy each app by hand.** Its ports must differ from Dokploy's containers while both run.
5. **Cut over.** This takes a few seconds of downtime. Stop Dokploy's Traefik, run `tatu task caddy:sync` so Caddy takes ports 80 and 443 and fetches certificates, stop Dokploy's copies of the apps, and check each domain.
6. **Move the webhooks.** Point each GitHub webhook at `https://<TATU_HOOKS_SITE>/hooks/<slug>` with the new secret, and push once to confirm.
7. **Remove Dokploy** after a quiet week. Delete Dokploy's `dokploy` line from root's `authorized_keys` and leave Swarm with `docker swarm leave --force`.

## What goes wrong

- **Volumes come up empty.** Tatu runs `docker compose -p <slug>`, so named volumes get a new prefix. Before the first deploy, pin each existing data volume with `name:` and `external: true`.
- **`container_name` collides with Dokploy's container.** Turn off Dokploy's auto-deploy, `docker network disconnect` the Dokploy networks, rename and stop the old container, then deploy.
- **The build can't find `.env`.** Dokploy writes `.env` into the build context, so `COPY .env*` in a Dockerfile worked there and baked secrets into the image. Pass every variable through `environment:` in the Compose file instead.
- **A fresh database rejects old API keys.** Services that create keys on first start (Meilisearch, for one) make new ones, and clients holding the old keys get 403. Move the data volume too, or update the clients.
