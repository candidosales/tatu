---
title: Domains and HTTPS
description: Route a hostname to the right host port and check DNS, Caddy and the application separately.
---

For the [first app](/tatu/quickstart/), the request travels from `https://hello.example.com` to Caddy, then `127.0.0.1:8080` on the host, then port `80` in the container.

## Point DNS at the server

Create an A record for the app hostname. If you publish an AAAA record, make sure IPv6 reaches the same server. Use a different hostname for `TATU_HOOKS_SITE`. Allow incoming TCP 80 and 443 at your hosting provider and on the host.

## Choose a local port

Use a different free host port for every web app. In `127.0.0.1:8080:80`, enter **8080** in Tatu. Dockerfile-only apps must listen on the configured `PORT`. The panel port (normally 5150) and Caddy admin port (2019) are reserved.

## Save and verify

Enter a lowercase hostname such as `hello.example.com` without a scheme, path or port. Enable HTTPS for automatic certificates. With HTTPS off, Tatu generates an HTTP site.

![Domain tab with hostname, port and generated Caddy block](../../../../docs/domain.webp)

Saving reloads the whole Caddy configuration immediately. Caddy must accept the configuration before Tatu saves the domain. Certificate issuance can continue afterward. Manual edits to the generated Caddyfile are overwritten on the next sync.

If you changed the port mapping, redeploy. Check the first URL on the server and the second from your computer.

```sh
curl -i http://127.0.0.1:8080/
curl -i https://hello.example.com/
```

A failed local request points to the service or port mapping. If only the public request fails, check DNS and [Caddy logs](/tatu/troubleshooting/). Clearing the domain also clears the app port used by [cron jobs](/tatu/cron/).
