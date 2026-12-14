# tatu

## What this codebase does

Self-hosted single-server PaaS, pitched as a lightweight Coolify/Dokploy. Rust + Loco (Axum, SeaORM, SQLite) backend serving a React SPA. On a git push it pulls the repo, runs `docker compose up --build`, writes and reloads a Caddyfile for HTTPS, streams build and container logs, runs per-app cron jobs, and sends alerts.

The panel binds `127.0.0.1` and is reached over an SSH tunnel; publicly Caddy serves only `/hooks/*` and the apps' own domains. The process runs as the `tatu` unix user with Docker socket access; anything needing root goes through `deploy/tatu-root` over a Unix socket.

Layout: `src/controllers/` (HTTP routes + the MCP server), `src/models/` (fat models, validation), `src/data/` (docker runtime, Caddy, ssh deploy keys, alerts, root helper, TOTP, settings), `src/workers/` (deploy queue), `src/tasks/` (CLI), `migration/`, `frontend/` (SPA), `site/worker/` (a separate public documentation MCP Worker).

## Auth shape

- Browser: Loco `auth_session` with the database session store, cookie signed by `TATU_SESSION_SECRET`, `secure: true`. Panel handlers take `type Signed = CurrentUser<users::Model>` as their first extractor — that extractor is the whole gate.
- TOTP is mandatory: `SessionUser::find_by_session_id` returns `None` when `totp_secret` is unset, so a password-only session never resolves to a user. The two-step flow keeps only `pending` (the user pid) in the session until `confirm_totp` succeeds; five wrong codes clear the session; `totp_last_step` blocks code replay.
- MCP: `Authorization: Bearer <users.api_key>` checked by the `bearer` axum middleware layered on `/mcp`; rotated with `POST /api/session/key`.
- Webhooks carry no session. `/hooks/_github` verifies the GitHub App HMAC; `/hooks/{slug}` accepts either a GitHub HMAC (`webhook::verify`, `tolerance_secs: 300`) or GitLab's `X-Gitlab-Token` compared through `ring::hmac` on both sides.
- Loco `forgery_protection` runs in header mode with `/hooks/` exempt.
- No roles and no tenancy: one operator, and every signed-in user is a full admin.

## Threat model

- Panel compromise is host compromise. Handlers reach `docker`, a `docker exec` pty, per-app `.env`, deploy keys, the Caddyfile and `tatu-root`. Session + TOTP is the entire perimeter.
- `/hooks/*` is the only internet-facing application ingress. Signature forgery, replay inside the tolerance window, or slug probing there starts deploys; unknown slug and bad signature deliberately answer alike.
- `tatu-root` is the privilege boundary: `Action` enum → one text line → a bash `case` whose `want` regexes re-check every argument. A value that reaches sshd, fail2ban or apt unchecked is root code execution.
- Argument injection into subprocesses: slug, branch, repo URL and domain flow into `docker compose -p`, `git ls-remote`, `ssh-keygen` and the generated Caddyfile. The only defence is regex validation at the model (`SLUG_RE`, `BRANCH_RE`, `REPO_RE`, `DOMAIN_RE`); `REPO_RE` exists to reject `ext::` and other command-running git transports.
- Caddyfile injection: `caddy_global` is written verbatim from the environment, domains are regex-constrained, and the panel port plus Caddy admin 2019 are refused as proxy targets.
- Secret handling: app webhook secrets and `api_key` are returned by panel endpoints by design, per-app `.env` is written 0600 and edited over HTTP, deploy private keys live in `keys_dir` at 0700, and the GitHub App PEM plus GitLab refresh tokens sit in SQLite.
- Outbound: alerts POST to operator-set Slack/webhook URLs with an HMAC `X-Tatu-Signature`; cron calls `http://127.0.0.1:<port><path>`.

## Project-specific patterns to flag

- A handler in `src/controllers/` whose signature omits `_: Signed` / `CurrentUser<users::Model>` — legitimate only in `session.rs`, `hooks.rs`, and the `/mcp` route that uses the bearer layer instead.
- A new `tatu-root` action, or an `Action` variant whose `line()` interpolates a value with no matching `want` regex on the script side, or a missing `only <n>` arity check.
- Any new `Command::new("docker"|"git"|"caddy"|"ssh-keygen")` fed a value the apps `Validator` regexes never saw, and any string that reaches `caddy::render`.
- Touching `settings.env_file` or `key_file` outside `apps.rs`, `keys.rs` and `source.rs`, or an MCP tool that reads or writes `.env` — the module contract says no tool does.
- A webhook handler that starts using body fields beyond `ref` and `repository.full_name`: repo and branch must always come from the database.
- `cron_jobs::check` loosening the "path starts with `/`, no whitespace, under 2000 chars" rule that keeps a run on loopback, or `is_reserved_port` losing a case.

## Known false-positives

- TOTP compares `format!("{n:06}") == code`, not constant time. Throttled by `TRIES = 5` and the `totp_last_step` replay guard; accepted.
- `BINDING` defaults to `127.0.0.1` and the panel has no public listener, so CORS, Host-header and "no rate limit on /api" findings on panel routes assume an exposure that does not exist.
- Panel-set `slack_url`, `webhook_url`, cron paths and app domains are operator-controlled SSRF by design; the operator already has shell-equivalent power on the box.
- `src/models/users.rs` still carries Loco's generated magic-link, password-reset and email-verification helpers. No route calls them — flagging those flows is dead code.
- `GET /api/apps/{slug}/secret` and `GET /api/session` returning secrets is deliberate: the operator needs them to configure GitHub/GitLab.
- `src/models/_entities/` and `frontend/src/bindings/` are generated (SeaORM, ts-rs). `e2e/` and `e2e/artifacts/` are harness scripts and recorded output.
- Portuguese error strings such as "deploy em andamento" are intentional UI text, not placeholders.
