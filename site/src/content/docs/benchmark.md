---
title: Benchmark
description: Compare measured idle resource use for Tatu v0.12.0 and Dokploy v0.31.12 with a Docker-only baseline.
---

On December 14, 2026, the idle test host used **125 MiB with Tatu** and **729 MiB with Dokploy**. No user applications were deployed. These figures describe the versions and test environment below. See [Install](/tatu/install/) for current release requirements.

## Results

| Measurement | Tatu v0.12.0 | Dokploy v0.31.12 | Docker only |
|---|---:|---:|---:|
| Host memory | 125 MiB | 729 MiB | 41 MiB |
| CPU at idle, one core | 0.73% | 1.10% | 0.16% |
| Disk in measured paths | 73 MiB | 5,965 MiB | 1 MiB |
| Docker images | 0 | 4 | 0 |
| Running containers | 0 | 3 | 0 |
| Processes | 10 | 30 | 7 |
| Time until panel answered | 10 s | 50 s | — |
| Public TCP listeners | None | 80, 443, 3000, 2377, 7946 | None |

## What does 57 MiB mean?

The process snapshot recorded 23 MiB of resident memory (RSS) for Tatu and 34 MiB for Caddy. Adding those gives **57 MiB**. RSS can include shared pages. The host measurement uses cgroup memory minus inactive file cache. The Docker-only host measured 233 MiB in one run and 41 MiB in the next on this engine, so these results do not subtract a baseline.

Nested Docker reported zero memory for Dokploy's containers, so there is no comparable process figure for Dokploy. Use the host rows to compare the two installations. The raw fields use the suffix `_mb` but the script divides memory by 1,048,576 and uses `du -m` for disk.

## How the test ran

Each run used its own privileged Ubuntu 24.04 container on Apple Silicon with the Kiri Docker engine, a private Docker daemon, two CPUs and 4 GB of memory. Runs were sequential. The script waited 120 seconds after installation, then averaged CPU over 300 seconds.

- **Installation** — the Tatu release archive was already downloaded and the main Dokploy image was preloaded. The timer ended when a local HTTP request succeeded. It excludes DNS, certificate issuance and first deployment.
- **Disk** — the script counted Docker storage, `/etc/dokploy`, `/srv/tatu` and the Caddy executable. It did not measure the entire OS.
- **Ports** — the test recorded listening TCP sockets. Tatu had loopback listeners on 2019 and 5150. Activating a webhook site or app domain changes the result. Firewall rules are separate.
- **Architecture** — this run used aarch64 and a local build of the v0.12.0 archive. Packaged releases target x86_64.
- **Workloads** — the test does not measure build peaks, application throughput or production capacity. Size your server for your own applications and builds.

## Reproduce the measurement

Review the [benchmark script](https://github.com/candidosales/tatu/blob/main/bench/run.sh), [raw JSON](https://github.com/candidosales/tatu/blob/main/bench/results/2026-12-14-aarch64.json) and [generated report](https://github.com/candidosales/tatu/blob/main/bench/results/2026-12-14-aarch64.md). Use a dedicated test machine with Docker, GitHub CLI, Bash, jq, bc and shasum. The script starts privileged containers. Check that the chosen release has an archive for your machine.

From the repository root, `bench/run.sh` selects the latest Tatu release. Pass a release tag to select another version. Set `TATU_TARBALL` to a local archive when the release has none for your CPU. The Dokploy installer fetches its current version, so record both versions and preserve the output before repeating a run on the same day.

## Compared

The test covers Tatu and Dokploy only. For a feature overview including Coolify, Openship and Temps, see the [project comparison](https://github.com/candidosales/tatu#compared). Published RAM requirements and cloud plan sizes describe different workloads and cannot substitute for measured idle use.
