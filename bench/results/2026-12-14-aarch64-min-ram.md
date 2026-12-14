# Tatu minimum memory (aarch64, 2026-12-14T17:43:08Z)

Fresh Ubuntu 24.04 container with its own dockerd, 2 CPUs, memory capped with no swap. Install Tatu, deploy examples/hello (nginx:alpine build), wait 30 s, check the app and the panel answer. Peak includes file cache the kernel can reclaim.

| Memory cap | Result | Peak | In use after deploy | OOM kills |
|---|---|---:|---:|---:|
| 1024 MiB | pass | 539 MiB | 229 MiB | 0 |
| 512 MiB | pass | 479 MiB | 168 MiB | 0 |
| 384 MiB | pass | 384 MiB | 156 MiB | 0 |
| 256 MiB | pass | 264 MiB | 163 MiB | 0 |
| 192 MiB | pass | 199 MiB | 150 MiB | 0 |
| 128 MiB | fail | 128 MiB | 43 MiB | 1 |
