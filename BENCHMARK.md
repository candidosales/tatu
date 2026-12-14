# Idle footprint of Tatu and Dokploy

The [benchmark guide](https://candidosales.github.io/tatu/benchmark/) explains the method, timing exclusions and limitations. See the [guide source](site/src/content/docs/benchmark.md), [runner](bench/run.sh), [raw JSON](bench/results/2026-12-14-aarch64.json) and [generated report](bench/results/2026-12-14-aarch64.md).

On December 14, 2026 the Ubuntu 24.04 test hosts ran one at a time on aarch64 with two CPUs, 4 GB of memory and no user applications.

| Measurement | Tatu v0.12.0 | Dokploy v0.31.12 | Docker only |
|---|---:|---:|---:|
| Host memory | 125 MiB | 729 MiB | 41 MiB |
| Idle CPU, one core | 0.73% | 1.10% | 0.16% |
| Disk in measured paths | 73 MiB | 5,965 MiB | 1 MiB |
| Install until panel answered | 10 s | 50 s | — |

The separate 57 MiB RSS figure adds Tatu (23 MiB) and Caddy (34 MiB). The Docker-only host memory varied between runs on this engine, so the table does not subtract it. Comparable process memory was unavailable for Dokploy. The Tatu archive and main Dokploy image were downloaded before timing started.
