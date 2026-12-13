---
title: Architecture
description: How Tatu's panel, deploy worker, webhooks, Caddy and alerts fit together.
---

![Tatu architecture: GitHub and GitLab push through Caddy to tatu, which deploys Docker Compose apps; you and coding agents reach the panel over an SSH tunnel](../../../../docs/architecture-light.webp)

1. **Panel and API**: a Loco server that serves the React SPA and a JSON API, with session cookies and mandatory TOTP. Runs as the unprivileged `tatu` user.
2. **Deploy worker**: fetches the branch with the app's deploy key, runs Compose with `--wait`, checks for crash loops ten seconds later, and rolls back to the last good commit on failure. One deploy per app at a time.
3. **Webhooks**: `/hooks/<slug>` accepts GitHub's HMAC-SHA256 signature or GitLab's `X-Gitlab-Token`. The payload only triggers a deploy; the repo and branch come from the database.
4. **Caddy**: Tatu writes the whole Caddyfile from the apps table, validates it with Caddy, and only then swaps it in. A rejected domain leaves the live sites untouched.
5. **Root helper**: the server page (firewall, fail2ban, SSH, apt upgrades, reboot) talks to a root script over a Unix socket. It knows a fixed list of actions and checks every argument.
6. **MCP server**: `list_apps`, `app_status`, `deploy`, `deployment_log`, `container_logs`, `list_cron_jobs` and `run_cron_job` for coding agents, with a bearer token.
7. **Alerts**: a loop checks the host and every app each minute and mails on a change only: once when something breaks, once when it recovers. Settings saved in the panel override the env.


Out of scope: one server, one user. No backups, metrics, teams or multi-server clusters.
