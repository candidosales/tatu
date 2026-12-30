---
title: Configuration
description: Environment variables in tatu.env and the alert webhook payload.
---

## Apply settings

Edit `/srv/tatu/tatu.env` as root. Keep mode `0600`. Both systemd and the CLI wrapper read it, so use simple `NAME=value` assignments and quote values containing spaces. Preserve the generated session secret. See the [installer template](https://github.com/candidosales/tatu/blob/main/deploy/tatu.env.example) for the initial file.

After a file change, run `systemctl restart tatu` and check `systemctl is-active tatu`. The next CLI invocation reads the new values immediately. For Caddy changes, also run [`tatu task caddy:sync`](/tatu/cli/#rebuild-the-caddyfile) once ports are free. If the hooks hostname changes, update DNS and the webhook destinations at your Git provider.

Use [Variables](/tatu/apps/#variables) for an individual app. Keep panel settings out of app repositories.

## Environment reference

| Variable | Default | Description |
| :--- | :--- | :--- |
| `TATU_HOOKS_SITE` | required | Public hostname Caddy serves `/hooks/*` and `/health` on |
| `TATU_CADDY_GLOBAL` | `""` | Caddy global options, usually `email you@example.com` |
| `TATU_SESSION_SECRET` | generated | Signs session cookies; at least 32 random bytes |
| `HOST` | required | Panel URL, `http://127.0.0.1:5150` |
| `DATABASE_URL` | required | SQLite file, `sqlite:///srv/tatu/tatu.sqlite?mode=rwc` |
| `PORT` | `5150` | Panel port |
| `BINDING` | `127.0.0.1` | Panel address; keep it local |
| `TATU_WEB_DIR` | `frontend/dist` | Built frontend. Installer sets `/srv/tatu/web` |
| `TATU_APPS_DIR` | `/srv/tatu/apps` | One checkout per app |
| `TATU_LOGS_DIR` | `/srv/tatu/logs` | Deploy logs |
| `TATU_ENV_DIR` | `/srv/tatu/env` | Per-app `.env` files |
| `TATU_KEYS_DIR` | `/srv/tatu/keys` | Per-app deploy keys |
| `TATU_CADDYFILE` | `/srv/tatu/Caddyfile` | Caddyfile Tatu writes |
| `TATU_ROOT_SOCKET` | `/run/tatu-root.sock` | Root helper socket |
| `TATU_GITHUB_API` | `https://api.github.com` | GitHub API base, normally unchanged |
| `TATU_GITHUB_WEB` | `https://github.com` | GitHub installation and clone URL base |
| `TATU_MAIL_API` | Provider default | Endpoint override for testing |
| `LOG_LEVEL` | `info` | Server log level |
| `TATU_ALERT_TO` | `""` | Email for alerts |
| `TATU_ALERT_FROM` | — | Sender, on a domain verified with the provider |
| `TATU_MAIL_PROVIDER` | `resend` | `resend` or `cloudflare` |
| `TATU_MAIL_KEY` | — | Resend API key, or Cloudflare API token with email send permission |
| `TATU_CF_ACCOUNT` | — | Cloudflare account id, with `cloudflare` |
| `TATU_SLACK_URL` | `""` | Slack incoming webhook URL |
| `TATU_WEBHOOK_URL` | `""` | URL that receives each alert as signed JSON |
| `TATU_WEBHOOK_SECRET` | — | Signing secret, with `TATU_WEBHOOK_URL` |
| `TATU_ALERT_CPU` / `TATU_ALERT_MEM` | `90` | Percent that, held for 5 checks, sends an alert |
| `TATU_ALERT_EVERY` | `60` | Seconds between checks |

## Panel database

These advanced settings affect the panel’s own database. Application database credentials belong in each app’s Variables tab. Leave pool settings at their production defaults unless you have measured a reason to change them.

| Variable | Default | Purpose |
|---|---|---|
| `DB_AUTO_MIGRATE` | `true` | Apply pending migrations on startup. [Back up](/tatu/backups/) before an upgrade. |
| `DB_LOGGING` | `false` | Log SQL queries |
| `DB_CONNECT_TIMEOUT` | `500` | Connection acquisition timeout |
| `DB_IDLE_TIMEOUT` | `500` | Idle connection timeout |
| `DB_MIN_CONNECTIONS` | `1` | Minimum pool size |
| `DB_MAX_CONNECTIONS` | `10` | Maximum pool size |

## Alerts

Until you save settings in the panel, Tatu reads channels and thresholds from the environment. After that, the saved values in SQLite take precedence, including empty channels. Change them under **Server → Alerts**. `TATU_ALERT_EVERY` still controls the polling interval. Use a positive number of seconds. See [alert rules and delivery tests](/tatu/alerts/).

## Webhook payload

Tatu sends a `POST` with `Content-Type: application/json`. The `X-Tatu-Event` header matches the body’s `event`. Return a 2xx response within 15 seconds. Here is an example of an app alert.

```json
{
  "event": "down",
  "rule": "apps",
  "key": "app shop",
  "ok": false,
  "title": "shop down",
  "at": "2026-12-12T11:51:24Z",
  "rows": { "Service": "web · exited", "Server": "vps-1" },
  "log": ["…last log lines…"],
  "fix": null,
  "url": "http://127.0.0.1:5150/apps/shop/logs"
}
```

`event` is `down`, `resolved`, `deploy_failed` or `test`. An alert and its `resolved` share `key`. `X-Tatu-Signature: sha256=<hex>` is the HMAC-SHA256 of the raw body with the secret; compare it before trusting the body.

```sh
printf '%s' "$BODY" | openssl dgst -sha256 -hmac "$TATU_WEBHOOK_SECRET" | sed 's/^.* /sha256=/'
```

Adding or changing the webhook URL in the panel generates a secret and shows it once. Saving an unchanged URL keeps the existing secret. For an environment-only configuration set both `TATU_WEBHOOK_URL` and `TATU_WEBHOOK_SECRET`.

Use the exact bytes received before parsing or reformatting JSON. Set `BODY` to the received bytes and `TATU_WEBHOOK_SECRET` to the signing secret. The shell example prints the expected header for a manual comparison. Only `down` and `resolved` form a pair. Treat `deploy_failed` and `test` separately. Fields such as `fix` and `url` can be null.
