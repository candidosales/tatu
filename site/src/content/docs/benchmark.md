---
title: Benchmark
description: Idle footprint of Tatu next to Dokploy, and how Tatu compares with Coolify, Openship and Temps.
---

Idle footprint of a fresh install, nothing deployed. Run with [`bench/run.sh`](https://github.com/candidosales/tatu/tree/main/bench). Raw data and the generated table are in `bench/results/` in the repo.

Each panel ran alone on a fresh Ubuntu 24.04 host with its own dockerd, limited to 2 CPUs and 4 GB (privileged container, private cgroup). The measurement started 120 s after install, and CPU was averaged over 300 s. "Docker only" is the same host with nothing else installed. The run below was on aarch64 (Apple Silicon, Docker Desktop) on 2026-12-10.

| | Tatu v0.1.1 | Dokploy v0.31.9 | Docker only |
|---|---|---|---|
| RAM, whole host | 97 MB | 688 MB | 88 MB |
| Panel's own processes (RSS) | 54 MB (tatu 21 + caddy 33) | ~600 MB above Docker | — |
| CPU at idle (% of one core) | 0.60% | 1.37% | 0.15% |
| Disk | 61 MB | 5996 MB | 1 MB |
| Docker images / containers | 0 / 0 | 4 / 3 | 0 / 0 |
| Processes | 10 | 30 | 7 |
| Install until the panel answers | 6 s | 77 s | — |
| Listening publicly | nothing | 80, 443, 3000, 2377, 7946 | — |

## Requirements

| | Tatu | Dokploy |
|---|---|---|
| Minimum RAM | 512 MB plus what the apps and their builds use | 2 GB |
| Minimum disk | 100 MB plus app images | 30 GB |
| OS | Linux with systemd and apt (Ubuntu or Debian), x86_64 or aarch64 | Linux, installed by its script |
| Needs installed first | Docker with Compose | nothing, the script installs Docker |
| Ports it opens | none until a domain exists; then 80 and 443 | 80, 443, 3000, plus Swarm 2377 and 7946 |

Dokploy's figures come from its docs, which ask for 2 GB of RAM and 30 GB of disk so Docker builds do not freeze the server. Tatu's figures come from the measurement below: the panel uses 54 MB of RAM and 61 MB of disk. The rest of the server is left for the apps. A Docker build takes the same memory under either panel, so the build of the largest app sets the real minimum.

## Results

- **RAM:** Dokploy adds about 600 MB to the host (Node panel, Postgres and Traefik in Swarm). Tatu adds about 54 MB, for its binary and Caddy.
- **CPU at idle:** Dokploy uses 1.37% of a core; Tatu uses 0.60%.
- **Disk:** Dokploy needs about 6 GB of images. Tatu needs 61 MB.
- **Exposure:** Tatu listens only on `127.0.0.1`. Its UI is reached through an SSH tunnel, and Caddy opens 80/443 only once a domain exists. Dokploy publishes its panel on `:3000`, plus the Swarm ports.

Caveats:

- The two "RAM" rows measure different things. The whole-host figure is the cgroup's memory, which includes page cache, so Tatu sits only 9 MB above the baseline. The RSS row adds up the panel's own processes.
- `docker stats` reported 0 B for Dokploy's containers inside the nested Docker. Its share is therefore the host total minus the baseline.
- The `dokploy/dokploy` image was preloaded into the host to avoid Docker Hub's rate limit, so Dokploy's install time leaves out that ~500 MB download. A real install takes longer.
- These numbers are for idle panels only. Deploying apps costs about the same under both, since both run Docker Compose builds.

## Compared

![Scale from a bare VPS over SSH (0 MB) to full platforms: Tatu at 54 MB, Coolify and Dokploy at 2 GB, Openship and Temps at 4 GB](../../../../docs/scale-light.webp)

| | VPS + SSH | Tatu | Coolify | Dokploy | Openship | Temps |
|---|---|---|---|---|---|---|
| What it installs | nothing | one Rust binary + Caddy | Laravel app, Postgres, Redis, proxy | Next.js app, Postgres, Redis, Traefik, Swarm | Bun app, Postgres, Redis, OpenResty | Rust binary, TimescaleDB, optional ClickHouse |
| Minimum RAM (per its docs) | — | **512 MB** | 2 GB | 2 GB | 4 GB (smallest Cloud plan) | 4 GB |
| Panel on the public internet | — | **no**, SSH tunnel | yes, port 8000 | yes, port 3000 | optional, port 3001 | yes, on your domain |
| Deploy on push (GitHub, GitLab) | your own script | ✓ | ✓ | ✓ | ✓ | ✓ |
| Docker Compose | by hand | ✓ | ✓ | ✓ | ✓ | ✓ |
| Dockerfile without Compose | by hand | ✓ | ✓ | ✓ | ✓ | ✓ |
| Nixpacks, buildpacks or presets | — | — | ✓ | ✓ | stack detection | framework presets |
| Automatic HTTPS | set it up yourself | ✓ Caddy | ✓ | ✓ | ✓ | ✓ |
| Rollback to the last good commit | — | ✓ automatic | ✓ | ✓ | ✓ | not documented |
| Alerts | your own script | ✓ email, Slack, webhook | ✓ email, chat, webhook | ✓ email, chat | not documented | ✓ email, Slack, Telegram, webhook |
| Cron jobs | crontab | ✓ HTTP to the app | ✓ | ✓ | not documented | ✓ HTTP, in `.temps.yaml` |
| Two-step sign-in | SSH keys | ✓ required | optional | optional | not documented | optional |
| Multiple servers | — | — | ✓ | ✓ | ✓ SSH, k3s, Swarm | Temps Cloud |
| Preview deploys per pull request | — | — | ✓ | ✓ | ✓ | ✓ |
| Databases and services from a template (Postgres, Redis, MySQL…), no repo needed | install by hand | ✓ | ✓ | ✓ | ✓ | ✓ |
| Database backups | — | — | ✓ | ✓ | ✓ | Temps Cloud |
| Teams and roles | — | — | ✓ | ✓ | ✓ | ✓ |
| Error tracking, analytics, uptime | — | — | — | — | traffic analytics | ✓ |

Need clusters, previews, managed databases or observability? Use Coolify, Dokploy, Openship or Temps. Want one small server to deploy your Compose apps and stay out of the way? Use Tatu.
