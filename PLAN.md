# Tatu

Personal deploy tool that replaces Dokploy for one Hetzner server. It runs on the server itself, so no remote queue can block a deploy.

## Scope

What Dokploy does for us today, and nothing more:

- 1 server, N docker compose apps (today: `meilisearch`, `robotnews-api`).
- Deploy on GitHub push to the tracked branch, plus a manual Deploy button.
- One domain per app, with HTTPS via Caddy.
- One `.env` per app, edited in the UI.
- Deploy log (live) and container log (tail).
- Docker cleanup: a systemd timer, not Tatu code.

Out of scope: backups, schedules, metrics, multiple servers, teams, rollback UI.

## Stack

- Backend: Loco (SQLite, `BackgroundAsync` workers, session auth: HttpOnly cookie, sessions stored in SQLite).
- Frontend: Vite+ SPA (`vp check` formats, lints and type-checks; `vp build` bundles) with TanStack Router, React Query and Tailwind, served by Loco from `frontend/dist`.
- Proxy: Caddy, config generated from the apps table.

## Model

- `App`: `slug`, `repo_url`, `branch`, `domain`, `port`, `https`, `webhook_secret`.
- `Deployment`: `app_id`, `trigger` (push or manual), `commit`, `status`, `started_at`, `finished_at`.

The app's directory is derived from its slug as `/srv/tatu/apps/<slug>`. The deploy log path is derived from the deployment id as `/srv/tatu/logs/<id>.log`. No path is ever taken from a request.

## Deploy

`DeployWorker` takes a deployment id and runs, without a shell:

1. `git fetch origin <branch>` then `git reset --hard origin/<branch>`.
2. `docker compose up -d --build --remove-orphans`.

A per-app lock serializes deploys of the same app. Output streams to the log file and the UI reads it over SSE.

## Security

Tatu holds the keys to the server: whoever controls it can run any container, which means root. Every decision below follows from that.

| Threat | Mitigation |
|---|---|
| Forged webhook triggers deploys | HMAC-SHA256 of the raw body with a per-app secret, compared in constant time. The payload is only a trigger: Tatu fetches the configured repo and branch, never a URL or commit from the payload. |
| Panel takeover from the internet | Caddy exposes only `/hooks/*` publicly. The UI listens on `127.0.0.1` and is reached through an SSH tunnel or Tailscale. Login stays as a second layer. |
| Extra auth endpoints | Register, verify, forgot, reset and magic link are removed. One user, created with `cargo loco task user:create`. No mailer. |
| Command injection | Commands are spawned with argument lists, never through a shell. Slugs, branches and repo URLs are validated once when saved (`^[a-z0-9-]+$` for slugs, `git check-ref-format` rules for branches, `git@github.com:` or `https://github.com/` for repos). |
| Path traversal | Paths come from validated slugs and database ids only. |
| Secrets leak | `.env` files have mode `0600`. Their values never go to tracing logs or deploy logs. Webhook secrets are shown once, at creation. |
| Root blast radius | Tatu runs as user `tatu` in the `docker` group under systemd with `NoNewPrivileges`, `ProtectSystem=strict`, `ProtectHome`, and `ReadWritePaths=/srv/tatu`. Docker group access is still root-equivalent; the hardening limits everything else. |
| Git credentials | A GitHub App (read-only contents, push events) with installation tokens; a read-only deploy key per repo for other git hosts. |
| Stolen or forged session | The cookie is `HttpOnly`, `SameSite=Lax`, `Secure` in production, and carries only a signed random id. Sessions live in SQLite, so signing out ends them on the server. `TATU_SESSION_SECRET` is required in production, with at least 32 random bytes. |
| Cross-site requests | Forgery protection refuses cross-site `POST`/`PUT`/`DELETE` (`Sec-Fetch-Site`/`Origin`). `/hooks/*` is exempt and signed instead. |
| Caddyfile injection | Domains must match a strict hostname pattern before they reach the Caddyfile. Global options come only from `TATU_CADDY_GLOBAL`, set by the operator. |
| Domain pointed at the panel | An app's port can be neither Tatu's own port nor Caddy's admin port (2019). |
| Broken proxy config | Tatu writes `Caddyfile.next` and runs `caddy reload` on it. Only when Caddy accepts it does it replace the live file and save the domain; otherwise Caddy's error is shown and nothing changes. |
| Vulnerable dependencies | `cargo audit` and `pnpm audit` in CI. |
| Open ports | The firewall allows only 22, 80 and 443. |
| Server page needs root | `tatu-root` (root, started per connection by `tatu-root.socket`, group `tatu`, mode 0660) runs a fixed list of actions and checks every argument against a pattern. No sudo: `NoNewPrivileges` blocks it anyway. |
| SSH change locks the owner out | `sshd -t` before reload; the change sits in `sshd_config.d/00-tatu.conf` and reverts after 60 s unless confirmed. Removing the last root key is refused. |

### Existing issue to fix during migration

Strapi sends the Meilisearch master key over plain HTTP to `178.156.181.30:7700`. Anyone on the path can read it. Fix: point Strapi at `https://meilisearch.vps-wings.org` and remove the `7700:7700` port mapping.

## Phases

1. **Engine.** Strip auth to login and current. Add models, `DeployWorker`, the webhook endpoint and the CLI task `deploy <slug>`. E2E: push to a local test repo, then the webhook, then the container answers `curl`. The run leaves a log artifact.
2. **UI.** Design: option C (`design/app-detail/c-lista.html`): warm beige palette, Fraunces wordmark, one column of app cards, the deploying app opens its live log inline. Login, app detail, variables and new app are separate pages (`design/flows/3-paginas.html`). Pages: Login, Apps, App (deploys, live log, `.env`, domain, webhook). Domain tab: option A (`design/domain/a-aba.html`). Tatu writes the whole Caddyfile and reloads Caddy; `cargo loco task caddy:sync` rebuilds it from the apps table. The frontend ships next to the binary (`TATU_WEB_DIR`) instead of being embedded: Loco's SPA middleware already sets cache headers and ETags.
3. **Migration.** Install Tatu and Caddy on the server, stop Dokploy's Traefik, move `robotnews-api`, then `meilisearch` (and reindex from Strapi), switch the GitHub webhooks, then cancel Dokploy. Steps below.
4. **i18n, 2FA, MCP.** Done 2026-12-10. In this order: i18n first, so the 2FA and MCP screens ship in both languages.
   - **i18n (pt, en).** No library. `frontend/src/i18n.ts` holds `const pt = {...}` and `const en: typeof pt`, so `vp check` fails on a missing key. A `useT()` hook reads the language from `localStorage`, defaulting to `navigator.language`. Dates and numbers go through `Intl`. Routes stay as they are (`/novo`, `/servidor`), so saved links keep working. Backend messages that reach the UI return a `code` the frontend translates; Caddy, sshd and GitHub output passes through untranslated. The language picker lives on a new `/conta` page; the sign-in page follows `navigator.language`. E2E: Playwright walks every page in both languages, fails on Portuguese text in `en`, saves screenshots to `e2e/artifacts/i18n-<stamp>/`. `deploy/tatu-root` errors are codes too.
   - **2FA (TOTP), mandatory.** `users` gains `totp_secret` (nullable) and `totp_last_step` (refuses a reused code). TOTP is HMAC-SHA1 from `ring`, already a dependency; the QR is an SVG from the `qrcode` crate. Sign-in is two steps: `POST /api/session` checks the password, stores only `pending_user` in the session and answers `{ step: "code" }`, or `{ step: "enroll", qr, secret }` when the user has no 2FA yet; `POST /api/session/totp` checks the code (saving the secret on enroll) and only then sets the user id. No session without 2FA, so no route needs a 2FA check. Five wrong codes end the pending sign-in. Lost phone: `tatu task user:totp_reset email:...` (root on the server is the owner, so no recovery codes). E2E computes codes with Python stdlib: forced enrollment, sign-in, wrong code, reused code, lockout after five, reset task. Artifact: `e2e/artifacts/2fa-<stamp>/`. Other e2e scripts sign in through `e2e/signin.sh` (`totp.py` computes codes).
   - **MCP.** Streamable HTTP at `/mcp` inside the Tatu server, reached through the same SSH tunnel as the panel. Not a separate `tatu mcp` stdio process: `DEPLOY_LOCK` is per process, so a deploy from MCP could race a webhook deploy. Auth: `Authorization: Bearer <api_key>` (`users.api_key` exists); `/conta` shows and regenerates it, behind 2FA. SDK: `rmcp`. Tools call existing model methods: `list_apps`, `app_status`, `deploy(slug)`, `deployment_log(id)`, `container_logs(slug, tail)`. No `.env` access: secrets stay out of agent context. E2E: curl `initialize`, `tools/list`, `deploy` on a local test repo, container answers. Artifact: `e2e/artifacts/mcp-<stamp>/mcp.jsonl`. MCP deploys record trigger `mcp`.
   - **Design.** Enrollment: `design/conta/c-no-login.html` frame 1 (inside the sign-in split screen). Code step: `design/login-2fa/a-troca.html` (one field, `autocomplete=one-time-code`). `/conta`: `design/conta/a-pagina.html` frame 2 (MCP token, language).

## Migration runbook

Releases come from tags (`git tag v0.1.0 && git push --tags`): `.github/workflows/release.yaml` builds `tatu-x86_64.tar.gz` and `tatu-aarch64.tar.gz` with the binary, `web/` and `deploy/`.

1. **Install, nothing public changes yet.** On the server: download the tarball for `uname -m`, check its `.sha256`, unpack, run `./deploy/install.sh`. It creates user `tatu` (home `/srv/tatu`), installs Caddy with only its admin API, pins GitHub's host key, and writes `/srv/tatu/tatu.env` with a fresh session secret. Fill the `CHANGE_ME` values, then `systemctl start tatu`.
2. **Sign-in.** `tatu task user:create email:... name:... password:...` (a root-only wrapper the installer adds), then `ssh -L 5150:127.0.0.1:5150 <server>` and open `http://localhost:5150`.
3. **Deploy keys.** Tatu generates one per app (`/srv/tatu/keys/<slug>`, 0600) when the app is created. The "Conecte ao GitHub" screen and the app's github tab show the public key, the webhook URL and a "Testar clone" button. The private key never leaves the server.
4. **Apps.** Create each app in the panel and follow "Conecte ao GitHub", copy its `.env` from Dokploy into the variables tab, set its domain and port. Run a manual deploy; ports must differ from Dokploy's containers while both run.
5. **Cutover (downtime of a few seconds).** Stop Dokploy's Traefik, run `tatu task caddy:sync` so Caddy takes 80/443 and fetches certificates, stop the Dokploy copies of the apps, check each domain.
6. **Webhooks.** Point each GitHub webhook at `https://<TATU_HOOKS_SITE>/hooks/<slug>` with the new secret. Push once to confirm.
7. **Meilisearch.** Fix the plain-HTTP key leak above while moving it, then reindex from Strapi.
8. **Cancel Dokploy** after a quiet week.

Done on 2026-12-10. What bit us, for the next server:

- Docker-published ports skip ufw; Caddy on the host does not. `install.sh` now opens 80/443.
- Tatu runs `docker compose -p <slug>`, so named volumes get a new prefix. Pin existing data volumes with `name:` and `external: true` before the first deploy.
- `container_name` in a repo's compose collides with Dokploy's container. Turn off Dokploy auto-deploy first, then `docker network disconnect` the Dokploy networks, rename and stop the old container, and deploy.
- A Dockerfile with `COPY .env*` worked under Dokploy only because Dokploy writes `.env` into the build context, which baked secrets into the image. Pass every variable through `environment:` in compose.
- A fresh Meilisearch database gets new default API keys; clients holding the old Admin or Search key get 403.
- Remove Dokploy's `dokploy` line from root's `authorized_keys` and leave Swarm (`docker swarm leave --force`) when done.
