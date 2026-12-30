---
title: Cron jobs
description: Schedule a GET request in a named time zone, run it manually and diagnose failed jobs.
---

A job calls a path on the app's local HTTP port. Set that port under [Domain](/tatu/domains/) first. Tatu sends a GET request to `http://127.0.0.1:<port><path>`. The job runs in your web app.

## Schedule a check

1. Open **Cron** on the app. Enter a path such as `/health` that your app already serves.
2. Enter a five-field schedule and a time zone such as `UTC` or `America/Toronto`. Review the next runs before enabling the job.
3. Save and choose **Run now**. Open the latest result and confirm the HTTP status and response match what you expect.

![Cron editor showing schedule, time zone, next runs and responses](../../../../docs/cron.webp)

| Schedule | In the selected time zone |
|---|---|
| `*/15 * * * *` | At minutes 0, 15, 30 and 45 |
| `0 * * * *` | Every hour on the hour |
| `0 2 * * *` | Daily at 02:00 |
| `0 9 * * 1` | Mondays at 09:00 |

Tatu checks the local time each minute. During daylight saving changes a local minute can be skipped or occur twice. Choose UTC for a fixed schedule.

:::caution[Missed runs are skipped]
If Tatu is down at the scheduled minute, that run never happens. A daily 07:00 job waits until 07:00 the next day unless you choose **Run now**. For a job that must not be missed, have it ping a dead man's switch such as [Healthchecks.io](https://healthchecks.io) when it finishes, and [watch Tatu from outside](/tatu/alerts/#watch-tatu-from-outside).
:::

A new run can start while a previous one is still running, so design repeatable jobs or prevent overlap in the app.

## Read the result

A final 2xx response succeeds. Other statuses, connection failures and requests exceeding ten minutes fail. Tatu saves the last 50 runs per job, including duration and the first 2,048 response bytes. Avoid returning sensitive data. A path served by the public app can also be called through its domain.

The [cron alert](/tatu/alerts/) tracks the latest run of an enabled job. After a fix, use **Run now** or [MCP](/tatu/mcp/) to confirm recovery.
