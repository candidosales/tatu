---
name: tatu-release
description: "Use this skill whenever the user wants to put out a new version of Tatu, the self-hosted Rust deploy panel, or any step of that pipeline: choosing the next SemVer, moving CHANGELOG \"Unreleased\" entries into a version, bumping Cargo.toml, committing and pushing a vX.Y.Z tag, waiting on the release.yaml GitHub workflow, or installing the new tarball on the production panel server. It also applies to bare requests in the Tatu repo such as \"bump to 0.8.0\", \"create tag v0.6.9\", \"wait for the release build\" or \"manda pra produção\", even when the user names only one step. Do not use it for other projects' releases or release notes (Expo/mobile apps, other repos), for deploying or migrating apps *through* Tatu, for OS package upgrades, or for running e2e tests or reading or explaining install.sh when nothing is being released."
---

# Release Tatu

Releases come from tags. Pushing `vX.Y.Z` runs `.github/workflows/release.yaml`, which builds `tatu-x86_64.tar.gz` (binary, `web/`, `deploy/`, `config/production.yaml`) plus its `.sha256`, `tatu_X.Y.Z_amd64.deb` (built by `deploy/build-deb.sh`) plus its `.sha256`, and `install.sh`, and publishes a GitHub release with generated notes.

## 1. Pick the version

SemVer, from what changed since the last tag (`git log $(git describe --tags --abbrev=0)..`):

- patch: fixes and visual tweaks
- minor: a new feature or a new screen
- major: only when an upgrade needs manual steps on the server

## 2. Checks

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
(cd frontend && pnpm build)
```

Run the `e2e/` scripts that cover what changed (for example `e2e/run.sh` for deploy flows, `e2e/security.sh` for the server page). Each writes its artifact to `e2e/artifacts/`. Stop on any failure: a release with a red check is not a release.

## 3. Bump, changelog, commit, tag

1. `CHANGELOG.md` (Keep a Changelog): move `## [Unreleased]` entries under `## [X.Y.Z] - YYYY-MM-DD`, leaving an empty `## [Unreleased]` on top. Write entries for a user of the panel, in plain declarative sentences.
2. `version = "X.Y.Z"` in `Cargo.toml`, then `cargo build` so `Cargo.lock` follows.
   Also set the release badge in `README.md` to `badge/release-vX.Y.Z-6b9a5b`. The repo is private, so shields.io cannot read the version on its own.
3. Run `git status --short` first. The tree often holds unrelated work in progress (other features, design drafts). Show the user what would go into the release and stage only that; `git add -A` would sweep everything in. Then commit, tag, push both:

```sh
git add CHANGELOG.md Cargo.toml Cargo.lock README.md <files of the fix, if uncommitted>
git commit -m "Release vX.Y.Z: <one-line summary>"
git tag -a vX.Y.Z -m vX.Y.Z
git push && git push origin vX.Y.Z
```

No attribution lines in the commit.

## 4. Wait for the build

```sh
RUN=$(gh run list --workflow release.yaml -L1 --json databaseId -q '.[0].databaseId')
gh run watch "$RUN" --exit-status
gh release view vX.Y.Z --json assets -q '.assets[].name'
```

Tag builds can only read main's cache, which CI's `warm-release` job fills on each push to main. A slow tag build after a dependency change is the cold cache, not a failure.

If the build fails: fix it, delete the tag locally and remotely (`git push --delete origin vX.Y.Z && git tag -d vX.Y.Z`), commit the fix, and tag again.

## 5. Upgrade production

Ask the user before touching the server; the panel restarts. The server's address is not in this repo, so ask the user for it if it isn't already in the conversation.

```sh
D=$(mktemp -d) && cd "$D"
gh release download vX.Y.Z -R candidosales/tatu -p 'tatu-x86_64.tar.gz*'
shasum -a 256 -c tatu-x86_64.tar.gz.sha256
scp -q tatu-x86_64.tar.gz tatu-x86_64.tar.gz.sha256 root@<server>:/root/
ssh root@<server> 'set -e
  cd /root && sha256sum -c tatu-x86_64.tar.gz.sha256
  cp /srv/tatu/tatu.sqlite /srv/tatu/tatu.sqlite.bak-<previous-version>
  rm -rf /root/tatu && tar xzf tatu-x86_64.tar.gz && cd /root/tatu
  ./deploy/install.sh >/tmp/tatu-install.log 2>&1 || { tail -20 /tmp/tatu-install.log; exit 1; }
  sleep 3; systemctl is-active tatu caddy tatu-root.socket; curl -s 127.0.0.1:5150/_ping'
```

`install.sh` is idempotent: it keeps `tatu.env`, the database, keys and apps. The SQLite backup is there so a bad migration can be undone by stopping `tatu`, copying it back and installing the previous tarball.

## 6. Verify and report

- `_ping` answers and the three units are `active`.
- Open the panel through the tunnel (`ssh -L 5150:127.0.0.1:5150 root@<server>`) and check the screen the release changed.
- Report: version, release URL, build time, server upgrade result. Name the SQLite backup file left on the server.
