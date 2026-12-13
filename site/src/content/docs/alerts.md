---
title: Alerts
description: Email, Slack and signed webhook alerts when an app, a deploy or the server breaks.
---

Tatu checks the host and every app each minute and sends an alert on a change only: once when something breaks, once when it recovers.

Rules: an app goes down, a deploy fails, the disk fills, CPU or memory stay high, Docker or Caddy stop, a port opens to the internet, or a cron job fails.

Channels: email (Resend or Cloudflare), Slack through an incoming webhook, and any URL as JSON signed with `X-Tatu-Signature`. Set them and turn rules on or off at `/server/alerts`. Send test names each channel that failed.

![Alerts page with email, Slack and webhook channels and seven rules](../../../../docs/alerts.webp)

Each alert shows what broke, since when, the last log lines, a fix when one is known and a link into the panel.

![Alert mail saying storefront is down, with its last log lines](../../../../docs/alert-mail.webp)

The env variables and the webhook payload are in [Configuration](/tatu/configuration/#webhook-payload).
