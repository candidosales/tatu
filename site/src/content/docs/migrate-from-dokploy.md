---
title: Moving from Dokploy
description: Stage apps on one server, move persistent data and hand traffic from Traefik to Caddy with a recovery plan.
---

This guide assumes Dokploy and Tatu share a host. You can stage independent web containers side by side. Schedule a maintenance window for the final data transfer, proxy switch and certificate issuance. Rehearse on a copy first to estimate downtime.

:::caution[Before you create an app]
GitHub App and GitLab connections start a deployment immediately. Saving a domain immediately asks Caddy to bind public ports. Use the manual repository URL flow while staging, and leave domains unset until Traefik releases ports 80 and 443.
:::

## Inventory and back up

1. Record each repository, deployed commit, branch, environment, domain, host port and container port. Include database versions, volume names, bind mounts, workers and schedules.
2. [Back up the data](/tatu/backups/) and prove you can restore it. Record how to restart the original proxy and apps. Keep the old configuration until the replacement is verified.
3. Freeze deploys during the move. Disable automatic deployments in Dokploy and postpone new push hooks. Plan which workers, cron jobs and external integrations must remain paused to prevent duplicate actions.

## Stage the apps

1. [Install Tatu](/tatu/install/) and sign in. **Skip webhook activation** while Traefik serves the old sites.
2. Choose [repository URL and deploy key](/tatu/git/#repository-url-and-deploy-key). Use a unique slug for each app. Save variables before pressing Deploy.
3. Prepare a staging branch if needed. Map each web service to an unused loopback port, for example `127.0.0.1:18080:3000`. Remove fixed `container_name` entries that conflict with existing containers. Keep workers and scheduled jobs disabled.
4. Use an isolated restored database for testing. Verify the running version, data and page responses locally, for example with `curl -i http://127.0.0.1:18080/`. Leave the **Domain** tab untouched.

## Move persistent data

Tatu uses the slug as the Compose project name. A volume named `data` can therefore become a new, empty volume. Check the actual mount before permitting writes.

Prefer a tested restore into a separate volume. If reusing a compatible local volume, stop the old service and all writers **before** starting its replacement. Never run two database servers against the same data directory. Declare the existing volume explicitly in the final Compose file, replacing the example name with its actual Docker name.

```yaml
volumes:
  data:
    external: true
    name: existing_production_data
```

Keep the service's existing mount path. Confirm engine versions and data ownership match. If the new service appears empty, stop it and check the mounted volume and credentials before initializing anything.

## Cut over

1. Pause user writes, workers and schedules. Take a final consistent backup. Restore the latest data or complete the exclusive volume handoff. Verify expected row counts and uploaded files.
2. Stop Dokploy's Traefik and ensure it stays stopped. Once ports 80 and 443 are free, save the [domain and local port](/tatu/domains/) for each app. Each save reloads Caddy. `tatu task caddy:sync` can reapply saved sites and the webhook host.
3. Check each HTTPS certificate, a real application request and the deployed version. Test the database connection before reopening writes.
4. Enable only the new workers and schedules. Move manual webhooks to the new URL and secret, then [verify a push](/tatu/git/#verify-a-push).

## If cutover fails

Keep writes paused. Stop new workers and any replacement database sharing the original volume. Release ports 80 and 443 by stopping Caddy on this dedicated host. Restore the original data if necessary, then restart the old stack and Traefik. Verify requests and data before resuming writes. If the replacement accepted writes, reconcile those changes before reverting.

## Retire Dokploy

After a stable observation period and a verified fresh backup, remove obsolete hooks and access only after identifying their owners. Check for other Swarm workloads before decommissioning Dokploy. Keep the recovery copy according to your retention policy.
