# Changelog

Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow [SemVer](https://semver.org/).

## [Unreleased]

### Added

- `https://<webhook hostname>/health` for an uptime monitor outside the server. It answers 200 while Tatu and its database work, and Caddy answers 502 when Tatu is down, even if your apps are still up. The installer prints the URL. On an existing server, run `tatu task caddy:sync` once after upgrading.

## [0.17.2] - 2026-12-22

### Changed

- **Server → Backups** shows each database's logo and Tatu's own icon instead of emojis.

## [0.17.1] - 2026-12-22

### Changed

- The bucket choice under **Server → Backups** shows each provider's icon, in the same cards as the email provider under **Alerts**.

## [0.17.0] - 2026-12-22

### Added

- Scheduled backups under **Server → Backups**. Each night Tatu copies its own state (its database, `tatu.env`, every app's variables and the SSH keys) and every Postgres, MySQL, MariaDB and MongoDB app to an S3-compatible bucket (Cloudflare R2, Backblaze B2, AWS S3), encrypted with an [age](https://age-encryption.org) key kept on the server and offered for download. The page sets the time and how many copies to keep, tests the bucket, switches databases on or off and runs a backup on demand. A failed copy turns the Server row red and sends a **Backups** alert. `tatu task backup:restore app:<slug> [at:<time>]` puts a copy back. A run missed while Tatu was down starts once it is back, and a run Tatu stopped in shows as failed. A restore opens the whole copy before it touches the database. After each nightly run Tatu loads one of the new copies into a throwaway container, and a copy that does not load counts as failed. A test that runs out of memory is skipped. Opening a failed row shows the whole error. A copy under half the size of the one before it also sends the alert. Copies made by hand are counted apart from the nightly ones.

### Changed

- The installer sets Docker's default bind address to `127.0.0.1` when `/etc/docker/daemon.json` does not exist, so a Compose mapping such as `8080:80` is no longer public. `0.0.0.0:8080:80` still publishes a port. On an upgrade with running apps, it takes effect after Docker's next restart.

## [0.16.0] - 2026-12-20

### Changed

- A rollback starts the images the last successful deployment ran instead of rebuilding its commit, so it works when the old version can no longer build. The rolled-back containers get the same crash check as a deploy.
- A failed deploy writes the last 50 lines of each failed service's output to the deployment log before the rollback replaces the containers.
- After each successful deploy, Tatu removes untagged images and build cache unused for a week.

### Added

- `bench/build-ram.sh` measures available memory and swap while a Next.js app builds next to two running apps.

## [0.15.6] - 2026-12-20

### Changed

- On an app's page, the back link, the domain and the Deploy button sit on one line, and the app's name starts level with the top of the log. The tabs, name and delete link share one left edge. The delete link is plain lowercase text.

## [0.15.5] - 2026-12-20

### Changed

- On a wide screen, an app's tabs sit in a column on the left, with its name, branch and the delete link. Switching tabs changes only the content on the right. On a phone the page stacks as before.

## [0.15.4] - 2026-12-20

### Added

- The domain next to an app's name links to the site.

## [0.15.3] - 2026-12-20

### Fixed

- The app and server pages hold still while data loads. Tabs keep their place, the footer stays put when switching tabs, the page no longer jumps sideways when the scrollbar appears, and loading rows are the size of the rows they stand in for.
- Variables and cron open with their data already loaded.

### Changed

- The Volumes tab shows only when a service mounts a volume or a server folder.
- On a phone, a long app subtitle or GitHub/GitLab status is cut to one line instead of pushing the title down.

## [0.15.2] - 2026-12-19

### Fixed

- A GitHub or GitLab API that stops answering no longer freezes deploys. Tatu gives up on each call after 30 seconds, and the deploy fails instead of holding up every app's queue until a restart.

## [0.15.1] - 2026-12-18

### Changed

- Alert subjects start with an emoji that says how bad it is: 🔴 down, ❌ a deploy or cron run failed, ⚠️ near a limit, 🔓 a port is exposed, ✅ resolved. Subjects drop the server name; a resolved subject ends with how long it lasted.
- The gray line under the subject shows what the subject does not: the service and its state, the fix, or a failed deploy's error line. It drops the time, which the inbox already shows.
- The webhook `title` is shorter: `shop down` instead of `shop is down`, `CPU 94%` instead of `CPU at 94% on host`.

## [0.15.0] - 2026-12-17

### Added

- A Volumes tab on each app lists its named volumes and server folders, their size, and the services that mount them at which path.

## [0.14.2] - 2026-12-16

### Added

- The docs are available in Portuguese and Spanish.

### Changed

- ⌘K, ⌘⇧D and ⌘⇧L work on non-Latin keyboard layouts. On a Mac they use ⌘ only; Ctrl elsewhere.
- Esc on a full-screen log closes an open palette or dialog first; the next Esc shrinks the log.

## [0.14.1] - 2026-12-15

### Changed

- The Tatu version sits on the last line of each page: next to the server status on the home page, next to Delete app on an app.
- Variables keep the same box hidden and shown; hidden values stay on their lines.

## [0.14.0] - 2026-12-15

### Added

- Variables and Domain show unsaved changes on the card, with Discard and Save next to them. Leaving the page with unsaved changes asks first.
- Replacing a key or secret, disconnecting GitLab and removing an SSH key ask for confirmation in a dialog.
- Lists show grey placeholder rows while they load.

### Changed

- The panel works on phones: larger tap areas, no sideways scrolling, app tabs scroll to the open tab, and GitHub setup rows stack so keys and URLs read in full.

## [0.13.1] - 2026-12-15

### Changed

- Server shows the Tatu section below Integrations, and only once the version has loaded.

## [0.13.0] - 2026-12-15

### Added

- Server shows a Tatu row with the running version, whether a newer release exists, release notes, and a link to the upgrade guide.
- Every signed-in page shows the Tatu version and build at the bottom. Clicking it copies them.

### Changed

- Server → Firewall & SSH lists three protections: unknown traffic blocked, SSH key-only, fail2ban on. SSH open to the internet is marked safe while login needs a key, and red when it accepts passwords. Limiting SSH to trusted IPs sits behind "Limit to my IPs".

### Security

- `user:totp_reset` also sets a new password, read from stdin, so the old password cannot enroll a new authenticator.
- MySQL and Redis apps no longer pass their passwords as command-line arguments.
- App pages and the command palette refuse addresses whose app name is not a valid slug.

## [0.12.2] - 2026-12-15

### Security

- `user:totp_reset` ends every session of the user for good. Before, old sessions came back once the user enrolled a new authenticator.
- Connecting GitHub checks that the browser returning from GitHub is the one that started the connection.
- The app terminal refuses connections opened from another site.

## [0.12.1] - 2026-12-14

### Changed

- The panel loads about half the font data per page: 42 KB instead of 94 KB in English and Portuguese, 58 KB to 63 KB instead of 115 KB to 122 KB in Russian, Arabic and Japanese. Text looks the same.
- The panel frontend runs on TanStack Start in single-page mode. Screens and addresses are unchanged.

### Fixed

- Emptying a number field on Server → Alerts or Server → Firewall & SSH restores the last valid value instead of sending 0. Fail2ban no longer accepts 0 retries this way.
- Cron job rows open and close with the Space key as well as Enter.
- Showing the GitHub webhook secret no longer drops a second click made while the secret loads.
- Screen readers announce names for the fail2ban switch, its number fields, the never-ban field and the SSH tries field.

## [0.12.0] - 2026-12-14

### Added

- Server → Firewall & SSH shows IPv4 and IPv6 inbound policies and matching UFW rules. You can restrict new SSH connections to trusted IP addresses or networks. Unconfirmed changes roll back after 60 seconds.
- The documentation site includes installation, deployment and maintenance guides.

### Security

- MCP app listings and status responses omit database connection URLs. Slack delivery errors omit webhook URLs from logs.
- Database connection previews mask passwords that contain special characters.
- Resetting a user's two-factor authentication also revokes their MCP token. `user:create` reads the password from standard input.
- Caddy no longer routes an app to a port reserved for the panel or the Caddy admin API. The open-port check flags any container port published beyond loopback.

### Changed

- Tatu is licensed under Apache-2.0 instead of MIT.
- Scheduled jobs use Jiff's bundled time zone database in place of the unmaintained chrono-tz dependency.

### Fixed

- The deploy key link opens the correct GitHub page. Live log counts follow the current filter, and copy failures are visible.
- A deploy that errors ends as failed and sends the deploy-failed alert. Git steps and Docker Compose commands time out, so one hung build no longer blocks every other deploy.
- Pushes that arrive during a deploy queue a single follow-up deploy. A deploy left running by a killed task is marked failed.
- An app that fails to provision is removed, so its name can be reused. Deleting an app with a GitLab webhook always finishes.

## [0.11.1] - 2026-12-13

### Fixed

- On a database, the command palette offers Connection instead of domain and cron.

## [0.11.0] - 2026-12-13

### Added

- Databases from a template: Postgres, MySQL, MariaDB, MongoDB and Redis. "+ new database" sits next to "+ new app". Tatu generates the password, keeps the data in a named volume, and publishes the port on 127.0.0.1 only. The connection tab shows the URL, an SSH tunnel command and the Compose lines an app adds to reach the database by name.
- Command palette: ⌘K (Ctrl+K) on any screen but sign-in. Type to find an app, → to see its actions, ⌫ to go back. On an app page it opens inside that app. Deploy, logs, terminal, variables, domain, run a cron job, copy URL and delete are all reachable from the keyboard. A ⌘K button in the top bar opens it with the mouse.
- ⇧⌘D deploys and ⇧⌘L opens logs for the current app; elsewhere they ask which app.

### Fixed

- `${VAR}` in an app's compose file now takes the value from its Variables tab. Before, the panel's own variables won, so `${DATABASE_URL}` pointed at the panel's SQLite file.

## [0.10.0] - 2026-12-13

### Added

- The panel speaks 10 languages: English, Arabic, Spanish, French, German, Portuguese, Japanese, Simplified Chinese, Turkish and Russian. A language menu sits in the top bar and on the sign-in screen. The browser's language is the default.
- Arabic renders right to left. Code, logs and terminals stay left to right.
- Only the chosen language downloads.

### Changed

- The language picker moved from the account screen to the top bar.

## [0.9.0] - 2026-12-12

### Added

- Cron jobs, in a new cron tab on each app. A job is a path, a five-field crontab and a timezone; Tatu calls `http://127.0.0.1:<app port><path>` when the crontab matches. Each job keeps its last 50 runs with HTTP status, duration and the first 2 KB of the response. Run now, toggle and delete from the row. A new `cron` alert rule fires while a job's latest run failed. MCP gains `list_cron_jobs` and `run_cron_job`.

## [0.8.0] - 2026-12-12

### Added

- One-line install: `curl -fsSL https://github.com/candidosales/tatu/releases/latest/download/install.sh | bash -s -- --domain hooks.example.com --email you@example.com`. It downloads the release for the server's CPU, checks its SHA-256, fills `tatu.env` and starts Tatu.
- `.deb` package in each release. `apt install ./tatu_X.Y.Z_amd64.deb` installs Tatu, and `apt remove tatu` stops it and keeps `/srv/tatu`.
- `install.sh` takes `--domain` and `--email`, so `tatu.env` needs no hand edits.
- Tatu runs on Ubuntu 22.04 and Debian 12. On Ubuntu 22.04 the installer adds Caddy's apt repo.
- Moving from Dokploy has its own guide in `docs/migrate-from-dokploy.md`.
- MIT license.

## [0.7.1] - 2026-12-12

### Changed

- Choosing Cloudflare for alert mail shows the three steps to create the API token, with a link to the token page and the permission to pick (Email Sending · Edit). When Cloudflare rejects the token, Send test says which permission it needs and links to a new token instead of the raw 401.

## [0.7.0] - 2026-12-12

### Added

- Email alerts through Resend or Cloudflare for CPU or memory over a limit, a full disk, Docker or Caddy down, an open database port, an app down and a failed deploy. A resolved mail follows when it recovers.
- Alerts also go to Slack through an incoming webhook, and to any URL as JSON signed with `X-Tatu-Signature` (HMAC-SHA256). The alerts page has a switch per channel, shows the webhook secret once, and Send test names each channel that failed.
- Alerts page at `/server/alerts`: set where mail goes, send a test, and turn each rule on or off.
- Alert mails show a status card with what broke, since when, the last log lines, a fix when one is known and a link into the panel, plus a plain-text copy.
- With no apps, the home picks the git host (GitHub, GitLab, repository URL) and then the repo.
- Motion: the deploy log collapses when a deploy ends, new deploy squares land, the status dot pulses, and buttons and Copy give feedback. Reduced motion turns it off.
- README compares Tatu with a bare VPS and Temps.

### Changed

- The API takes and returns an app's `source` as a tagged union instead of `github_repo` and `gitlab_repo`.
- MCP `app_status` returns the same service JSON as the services page.
- Server start marks deploys left queued or running as failed.

### Fixed

- Deleting a GitLab app removes its push webhook from GitLab.

## [0.6.9] - 2026-12-10

### Changed

- The panel uses Bricolage Grotesque for titles, Geist for text and Geist Mono for code and logs.

## [0.6.8] - 2026-12-10

### Changed

- Panel routes are English: `/new`, `/server`, `/account`, `/apps/{slug}/variables`, `/apps/{slug}/domain`, `/apps/{slug}/delete`. Old Portuguese links no longer open.

## [0.6.7] - 2026-12-10

### Added

- Hovering or focusing a deploy square on the apps list shows its number, status, trigger, commit, age and duration.
- GitHub on the server page shows the account the app is installed on and how many repos it reads.

### Changed

- The server page groups its checks into Security and Integrations sections, with Update all in the updates row.

## [0.6.6] - 2026-12-10

### Added

- A repo with a Dockerfile and no Compose file deploys as one service, `app`, on the app's port with `PORT` set and the app's `.env`.
- Compose apps show one chip per service in the header, with its state, exit code or port. Logs and terminal show the picked service and otherwise open a service that is down, else the one on the app's port.

## [0.6.5] - 2026-12-10

### Changed

- Favicon armadillo faces right, like the other mascot drawings.

## [0.6.4] - 2026-12-10

### Added

- Favicon and Apple touch icon with the armadillo mascot.

## [0.6.3] - 2026-12-10

### Changed

- Sign-in page shows a colored-pencil illustration of the armadillo flying kites over the cerrado.

## [0.6.2] - 2026-12-10

### Fixed

- A deploy whose containers exit or crash-loop after start is now marked failed instead of success.

### Added

- A failed deploy rolls back to the last successful commit and brings it up again; the deploy log says whether the rollback worked.

## [0.6.1] - 2026-12-10

### Changed

- Connecting GitLab shows two numbered cards: what to fill in on GitLab, then the Application ID and Secret GitLab shows after you save. Step 1 ticks once the ID is pasted.

## [0.6.0] - 2026-12-10

### Added

- GitLab connection (gitlab.com or self-hosted). Paste an OAuth application's ID and secret, authorize once, then pick a project on the new app page's GitLab tab. Tatu adds the push webhook on GitLab and clones with an access token it renews by itself.
- Server page has a GitLab card: connect, or see `@user · host` and disconnect.

### Changed

- The per-app webhook accepts GitLab's `X-Gitlab-Token` besides GitHub's signature.

## [0.5.4] - 2026-12-10

### Changed

- The logs tab keeps the page's usual width again; a ⤢ button next to the filter opens the log full screen, and Esc or ⤡ closes it.

## [0.5.3] - 2026-12-10

### Changed

- The logs tab widens the page to 80rem, so long lines wrap far less.

## [0.5.2] - 2026-12-10

### Changed

- The logs tab fills the window down to its bottom edge, so a short window still shows the newest line.

### Fixed

- Logs open at the newest line. A chunk landing while the box scrolled down no longer stops it from following.

## [0.5.1] - 2026-12-10

### Changed

- Two-step setup labels the key under the QR code, explains it restores access on a new phone, and adds a Copy button.
- The code field is six boxes and submits on the sixth digit; paste and one-time-code autofill still work.

## [0.5.0] - 2026-12-10

### Added

- Two-step sign-in (TOTP), mandatory. After the password, a code from an authenticator app; the first sign-in shows a QR code to add Tatu to the app. Five wrong codes end the attempt; a used code is refused. Lost phone: `tatu task user:totp_reset email:...`.
- MCP server at `/mcp` (streamable HTTP) for coding agents: `list_apps`, `app_status`, `deploy`, `deployment_log`, `container_logs`. Auth with `Authorization: Bearer <token>`; the token and a ready config live on the new Conta page, which can also replace it. No tool reads or writes `.env`.
- The panel speaks English and Portuguese. Pick the language on Conta; it defaults to the browser's.

### Changed

- Existing sessions end on upgrade: every user signs in again and sets up the authenticator app.
- Backend and `tatu-root` errors reach the panel as codes the panel translates.
- Releases build x86_64 only, from a release cache CI keeps warm on main.

## [0.4.1] - 2026-12-10

### Fixed

- The panel no longer stops when Docker restarts (a `docker-ce` upgrade did that mid "Atualizar tudo"): `tatu.service` now `Wants=` Docker instead of `Requires=`, and stops within 5 s.
- "Atualizar tudo" runs apt detached and keeps its log in `/var/log/tatu-upgrade.log`. Closing or reloading the page no longer loses it: the card shows the last run and follows it live while apt still runs.

## [0.4.0] - 2026-12-10

### Added

- Terminal tab on each app: pick a running service and get a shell inside its container (`docker exec`, bash or sh) in the browser through xterm.js. Shows "Nenhum container rodando." when nothing runs.
- Servidor › Atualizações lists every pending package and marks the security ones. "Atualizar tudo" runs `apt-get update && apt-get upgrade` and streams apt's output into the card.
- "Reiniciar servidor": typing the hostname confirms; the page waits for the server to come back and reloads.

### Changed

- The update button now upgrades every package, not only security ones.

## [0.3.0] - 2026-12-10

### Added

- Apagar app: a link at the bottom of the app page opens `/apps/{slug}/apagar`. Typing the slug enables the button. It stops the containers, removes the Caddy site, code, `.env`, deploy key, deploy logs and history. Named volumes stay unless "Apagar também os volumes" is checked. Refused while a deploy is queued or running; if `docker compose down` or Caddy fails, nothing is deleted. Deploy-key apps link to GitHub's webhook settings, since GitHub keeps the webhook and key.

## [0.2.0] - 2026-12-10

### Added

- GitHub App: "Novo app" connects GitHub once (GitHub's manifest flow creates a private, read-only app), then lists the repos it can read; picking one creates the app and deploys it. Clones use a one-hour installation token passed through git's environment, never written to logs or `.git/config`. One webhook (`/hooks/_github`) deploys every app on the pushed repo and branch. Deploy-key apps on GitHub show "Passar para o GitHub App". The Servidor page links to GitHub's access settings. "usar outro git" keeps the URL + deploy key flow.
- Logs tab per app: the containers' output, last 300 lines then live. Selecting text in any log copies it.
- The webhook secret and env values stay hidden until the eye button reveals them; env names stay visible.
- Servidor page: open ports (flags ones Docker publishes past ufw), fail2ban (install, limits, ban/unban), SSH (password and root login, max tries, root keys), security updates (install now, daily on/off) and who is connected or failing to log in. Root actions run through `tatu-root`, a fixed-action helper on a systemd socket; `install.sh` sets it up. An SSH change reverts after 60 s unless confirmed from a new session.
- The GitHub tab lists each field in the order GitHub's "Add deploy key" and "Add webhook" forms ask for it, and marks each step ✓ once the clone test passes or the first push arrives.

### Fixed

- Webhooks sent with GitHub's default content type (`application/x-www-form-urlencoded`) deploy instead of failing with 400.
- A failed deploy step logs `step failed: exit status: 1` instead of a Rust debug dump.

## [0.1.1] - 2026-12-10

Fixes found while installing 0.1.0 on the first server.

### Added

- Saving a domain while another program holds ports 80/443 says so, instead of showing Caddy's raw error.
- A failed clone test links straight to the repo's "Add deploy key" page on GitHub.

### Fixed

- Release tarballs include `config/production.yaml`; without it the service exited at start.
- `install.sh` opens 80/443 in ufw when it is active. Traefik in Docker bypassed ufw; Caddy on the host does not, so sites went down at cutover.
- `install.sh` installs Caddy after its override, so Caddy no longer tries port 80 on first start.
- `TATU_CADDY_GLOBAL` is quoted in `tatu.env.example`; unquoted, the `tatu` wrapper ran the email as a command.
- Creating an app with a name already in use returns 400 with a message instead of 500.

## [0.1.0] - 2026-12-09

First release. Tatu replaces Dokploy for one server: it deploys Docker Compose apps from GitHub pushes and serves them through Caddy.

### Added

- Deploys: a GitHub push to the app's branch clones the repo, runs `docker compose up -d --build`, and streams the log live. Deploys can also be started by hand.
- GitHub webhook at `/hooks/<slug>`. Signed with HMAC-SHA256; unsigned or wrongly signed requests get 401.
- Per-app deploy keys (ed25519). The private key stays on the server at 0600. The panel shows the public key, tests the clone, and rotates the key.
- Webhook secret rotation. The new secret is shown once.
- "Conecte ao GitHub" screen after creating an app: deploy key, Payload URL and secret, in the order GitHub's settings ask for them.
- Per-app `.env` editing. Files are stored at 0600 and never returned with the app list.
- Domains through Caddy with automatic HTTPS. A domain Caddy rejects leaves the live Caddyfile and the database untouched.
- Server checks on the apps screen: Docker and Caddy running, disk usage, and container ports published on all interfaces, each with its fix.
- Web panel: login, apps list, and per-app pages for deploys, variables, domain and GitHub.
- Cookie sessions (HttpOnly) and CSRF protection on every write.
- CLI tasks: `user:create`, `app:create`, `caddy:sync`.
- Deploy kit: systemd unit, install script, root-only `tatu` wrapper, and a migration runbook from Dokploy in `PLAN.md`.
- E2E suite (`e2e/run.sh`) with a real Docker and Caddy. Each run writes a log to `e2e/artifacts`.
- CI: strict lints, `cargo-deny` supply-chain checks, E2E. Tagged releases build binaries.

### Security

- The panel listens on `127.0.0.1` only. You reach it through an SSH tunnel or Tailscale. Caddy exposes only `/hooks/*`.
- Git runs with `BatchMode=yes`, so a rejected key fails within seconds instead of waiting for a password prompt.
- Inputs are validated at the API: no option-like branches, no `ext::` repos, no Caddyfile injection through domains.

[Unreleased]: https://github.com/candidosales/tatu/compare/v0.12.0...HEAD
[0.12.0]: https://github.com/candidosales/tatu/compare/v0.11.1...v0.12.0
[0.7.1]: https://github.com/candidosales/tatu/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/candidosales/tatu/compare/v0.6.9...v0.7.0
[0.6.9]: https://github.com/candidosales/tatu/compare/v0.6.8...v0.6.9
[0.6.8]: https://github.com/candidosales/tatu/compare/v0.6.7...v0.6.8
[0.6.7]: https://github.com/candidosales/tatu/compare/v0.6.6...v0.6.7
[0.6.6]: https://github.com/candidosales/tatu/compare/v0.6.5...v0.6.6
[0.6.5]: https://github.com/candidosales/tatu/compare/v0.6.4...v0.6.5
[0.6.4]: https://github.com/candidosales/tatu/compare/v0.6.3...v0.6.4
[0.6.3]: https://github.com/candidosales/tatu/compare/v0.6.2...v0.6.3
[0.6.2]: https://github.com/candidosales/tatu/compare/v0.6.1...v0.6.2
[0.6.1]: https://github.com/candidosales/tatu/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/candidosales/tatu/compare/v0.5.4...v0.6.0
[0.5.4]: https://github.com/candidosales/tatu/compare/v0.5.3...v0.5.4
[0.5.3]: https://github.com/candidosales/tatu/compare/v0.5.2...v0.5.3
[0.5.2]: https://github.com/candidosales/tatu/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/candidosales/tatu/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/candidosales/tatu/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/candidosales/tatu/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/candidosales/tatu/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/candidosales/tatu/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/candidosales/tatu/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/candidosales/tatu/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/candidosales/tatu/releases/tag/v0.1.0
