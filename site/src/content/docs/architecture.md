---
title: Architecture
description: Follow a request from the private panel or a public webhook to a deployment and see where Tatu stores state.
---

Tatu is designed for one operator managing one server. A Loco process serves the React panel and JSON API, runs deployment jobs, schedules HTTP requests and checks alerts. Applications and database templates run under Docker Compose.

![Git providers reach Tatu through Caddy while the operator and coding agents use an SSH tunnel](../../../../docs/architecture-light.webp)

## How requests reach Tatu

- **Operator** — SSH forwards the panel's loopback port to your computer. Sign-in uses a session cookie and mandatory TOTP. [MCP clients](/tatu/mcp/) use a bearer token on the same private listener.
- **Git provider** — Caddy forwards `/hooks/*` on the webhook hostname. The [GitHub App or per-app hook](/tatu/git/) checks the event and tracked branch before scheduling work.
- **App visitor** — Caddy proxies each configured hostname to the app's local port. The app handles the request directly.

## What a deploy changes

The worker uses a deploy key, GitHub App installation token or GitLab OAuth token to fetch the configured branch. For a database it reads a built-in template. Tatu runs Compose, checks for crashes and can [attempt rollback](/tatu/apps/#rollback) when a previous successful commit exists.

Saving a domain rebuilds all Caddy sites from the apps table. Tatu asks Caddy to reload the candidate configuration before replacing the live file. The [root helper](/tatu/server/) handles a limited set of host administration tasks.

## Default filesystem layout

```text
/srv/tatu/
├── apps/          Git checkouts and generated Compose files
├── bin/           Tatu binary and root helper
├── config/        Production configuration
├── env/           Per-app variables
├── keys/          Per-app SSH deploy keys
├── logs/          One file per deployment ID
├── web/           Built panel
├── .ssh/          Known Git hosts
├── Caddyfile      Generated routes
├── tatu.env       Service settings
└── tatu.sqlite    Panel state and integration settings
```

[Configuration](/tatu/configuration/) lists path overrides. Named Docker volumes live separately. A complete [backup](/tatu/backups/) covers both.

## While apps are running

[HTTP jobs](/tatu/cron/) and [alerts](/tatu/alerts/) run inside Tatu. Existing containers can keep serving while the panel is stopped, but scheduling, deployment processing and monitoring pause. Plan independent backups and an [external uptime check](/tatu/alerts/#watch-tatu-from-outside). Tatu does not provide team roles or cluster orchestration.
