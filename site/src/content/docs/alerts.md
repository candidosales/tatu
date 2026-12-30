---
title: Alerts
description: Set up email, Slack or signed webhook delivery and understand the eight alert rules.
---

Open **Server → Alerts** (`/server/alerts`). Choose one or more channels. With no channels configured, Tatu sends nothing.

## Configure and test delivery

| Channel | What to enter |
|---|---|
| Resend | Recipient, sender on a verified domain and a Resend API key |
| Cloudflare | Recipient, verified sender, account ID and API token with email sending permission |
| Slack | The incoming webhook URL for the destination channel |
| Webhook | An HTTPS endpoint that accepts [signed JSON](/tatu/configuration/#webhook-payload) |

Save, then choose **Send test**. Check every destination. The test reports which channels failed. When adding or changing a webhook URL, copy the signing secret from the save response immediately. Saving the same URL keeps the existing secret.

![Alerts page with email, Slack, webhook and rule controls](../../../../docs/alerts.webp)

Panel settings take effect without a restart and override [environment defaults](/tatu/configuration/#alerts). Use a destination where recipients may see log excerpts and cron responses. Links into the panel use `HOST` and normally require the SSH tunnel.

## When Tatu sends a notification

| Rule | Trigger |
|---|---|
| Apps | A container crashes or restarts, or an app has containers but none running |
| Deploy | Each failed deployment, including a failure followed by a successful rollback |
| Disk | At least 95% used on the filesystem containing Tatu's working directory. The server page warns from 80%. |
| CPU | At or above the configured threshold for five consecutive checks |
| Memory | At or above the configured threshold for five consecutive checks |
| Services | Docker fails its version check or Caddy's local admin port is unreachable |
| Ports | A Docker container publishes a port on all interfaces |
| Cron | An enabled job's most recent run failed |
| Backups | A database's most recent [backup](/tatu/backups/) failed |

By default checks run every 60 seconds and both resource thresholds are 90%. For monitored conditions Tatu sends `down` when the problem appears and `resolved` when it clears. A restart clears the notification history in memory, so an ongoing incident can trigger another message.

Deployment failures send `deploy_failed` individually. A later successful deploy does not send a matching `resolved`. Use deployment history to confirm recovery.

![Alert email with the affected app and recent logs](../../../../docs/alert-mail.webp)

If a channel fails, correct the settings and send another test. The monitoring loop does not retry delivery on every check while the same condition persists.

## Watch Tatu from outside

Alerts run inside Tatu, so they stop when Tatu or the server does. Point an uptime monitor on another machine or service at your webhook hostname:

```text
https://hooks.example.com/health
```

It answers 200 while Tatu and its database work. When Tatu is down, Caddy answers 502 even if your apps are still up. When the server is down, nothing answers. The address works once the [webhook site is active](/tatu/install/#activate-webhooks). If you upgraded from 0.17.2 or earlier, run `tatu task caddy:sync` once as root.
