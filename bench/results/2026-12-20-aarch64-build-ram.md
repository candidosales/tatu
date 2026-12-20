# Tatu build memory (aarch64, 2026-12-20T21:49:50Z)

Fresh Ubuntu 24.04 container with its own dockerd, 2 CPUs, 1024 MiB RAM plus 1024 MiB swap. Tatu runs two nginx apps (examples/hello), then deploys a fresh create-next-app@15 project: `npm install` and `next build` inside `docker compose up --build`. Available is the cap minus memory in use, counting inactive file cache as free. Sampled every second during the deploy; settled values 30 s after it.

| | Available | Swap used |
|---|---:|---:|
| Before the deploy, two apps running | 807 MiB | 0 MiB |
| Worst point during the build | 144 MiB | 72 MiB |
| After the deploy, three apps running | 531 MiB | 20 MiB |

Result: **pass**, deploy took 51 s, OOM kills 0.
