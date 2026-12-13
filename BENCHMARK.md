# Idle footprint of Tatu and Dokploy

The [benchmark guide](https://candidosales.github.io/tatu/benchmark/) explains the method, timing exclusions and limitations. See the [guide source](site/src/content/docs/benchmark.md), [runner](bench/run.sh), [raw JSON](bench/results/2026-12-10-aarch64.json) and [generated report](bench/results/2026-12-10-aarch64.md).

On December 10, 2026 the Ubuntu 24.04 test hosts ran one at a time on aarch64 with two CPUs, 4 GB of memory and no user applications.

| Measurement | Tatu v0.1.1 | Dokploy v0.31.9 | Docker only |
|---|---:|---:|---:|
| Host memory | 97 MiB | 688 MiB | 88 MiB |
| Increase over baseline | 9 MiB | 600 MiB | — |
| Idle CPU, one core | 0.60% | 1.37% | 0.15% |
| Disk in measured paths | 61 MiB | 5,996 MiB | 1 MiB |
| Install until panel answered | 6 s | 77 s | — |

The separate 54 MiB RSS figure adds Tatu (21 MiB) and Caddy (33 MiB). Comparable process memory was unavailable for Dokploy. The Tatu archive and main Dokploy image were downloaded before timing started.
