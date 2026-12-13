---
title: Configuration
description: Environment variables in tatu.env and the alert webhook payload.
---


`/srv/tatu/tatu.env`, mode 0600, read by systemd. The installer fills in the paths and a random session secret.

| Variable | Default | Description |
| :--- | :--- | :--- |
| `TATU_HOOKS_SITE` | required | Public hostname Caddy serves `/hooks/*` on |
| `TATU_CADDY_GLOBAL` | `""` | Caddy global options, usually `email you@example.com` |
| `TATU_SESSION_SECRET` | generated | Signs session cookies; at least 32 random bytes |
| `HOST` | required | Panel URL, `http://127.0.0.1:5150` |
| `DATABASE_URL` | required | SQLite file, `sqlite:///srv/tatu/tatu.sqlite?mode=rwc` |
| `PORT` | `5150` | Panel port |
| `BINDING` | `127.0.0.1` | Panel address; keep it local |
| `TATU_WEB_DIR` | `frontend/dist` | Built frontend |
| `TATU_APPS_DIR` | `/srv/tatu/apps` | One checkout per app |
| `TATU_LOGS_DIR` | `/srv/tatu/logs` | Deploy logs |
| `TATU_ENV_DIR` | `/srv/tatu/env` | Per-app `.env` files |
| `TATU_KEYS_DIR` | `/srv/tatu/keys` | Per-app deploy keys |
| `TATU_CADDYFILE` | `/srv/tatu/Caddyfile` | Caddyfile Tatu writes |
| `TATU_ROOT_SOCKET` | `/run/tatu-root.sock` | Root helper socket |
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

## Alerts

Alerts go out once when something breaks and once when it recovers: CPU or memory over the limit, Docker or Caddy down, a full disk, a port open to the internet, an app with a crashed or stopped container, a failed deploy. They go to every channel set: email, Slack, webhook. With none set, alerts are off. The alerts page in the panel changes these settings without a restart.

## Webhook payload

The webhook receives a `POST` with this JSON body:

```json
{
  "event": "down",
  "rule": "apps",
  "key": "app shop",
  "ok": false,
  "title": "shop is down",
  "at": "2026-12-12T11:51:24Z",
  "rows": { "Service": "web · exited", "Server": "vps-1" },
  "log": ["…last log lines…"],
  "fix": null,
  "url": "https://tatu.example.com/apps/shop/logs"
}
```

`event` is `down`, `resolved`, `deploy_failed` or `test`. An alert and its `resolved` share `key`. `X-Tatu-Signature: sha256=<hex>` is the HMAC-SHA256 of the raw body with the secret; compare it before trusting the body:

```sh
printf '%s' "$BODY" | openssl dgst -sha256 -hmac "$TATU_WEBHOOK_SECRET" | sed 's/^.* /sha256=/'
```

Saving a webhook URL in the panel makes a new secret and shows it once.

