use std::path::PathBuf;

use loco_rs::prelude::*;
use serde::Deserialize;

/// Tatu's own settings, from the `settings:` block in `config/<env>.yaml`.
#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    /// Each app is cloned into `<apps_dir>/<slug>`.
    pub apps_dir: PathBuf,
    /// Each deployment writes its output to `<logs_dir>/<id>.log`.
    pub logs_dir: PathBuf,
    /// Each app's environment lives in `<env_dir>/<slug>.env`, outside the git checkout.
    pub env_dir: PathBuf,
    /// Each app's SSH deploy key is `<keys_dir>/<slug>` (private) and `<slug>.pub`.
    pub keys_dir: PathBuf,
    /// The Caddyfile Tatu writes. Caddy runs with `--config` pointing at it.
    pub caddyfile: PathBuf,
    /// Caddy site address that exposes `/hooks/*`, like `tatu.example.com`.
    pub hooks_site: String,
    /// Caddy global options, written verbatim into the Caddyfile's first
    /// block, like `email ops@example.com` or `http_port 8080`.
    pub caddy_global: Option<String>,
    /// Unix socket of `tatu-root`, which runs the server page's root actions.
    pub root_socket: PathBuf,
}

impl Settings {
    /// # Errors
    /// When the `settings:` block is missing or malformed.
    pub fn from_ctx(ctx: &AppContext) -> Result<Self> {
        ctx.config.settings::<Self>()
    }

    #[must_use]
    pub fn env_file(&self, slug: &str) -> PathBuf {
        self.env_dir.join(format!("{slug}.env"))
    }

    #[must_use]
    pub fn key_file(&self, slug: &str) -> PathBuf {
        self.keys_dir.join(slug)
    }

    /// What GitHub's webhook form calls "Payload URL".
    #[must_use]
    pub fn webhook_url(&self, slug: &str) -> String {
        let site = self.hooks_site.trim_end_matches('/');
        let scheme = if site.contains("://") { "" } else { "https://" };
        format!("{scheme}{site}/hooks/{slug}")
    }

    #[must_use]
    pub fn log_file(&self, deployment_id: i64) -> PathBuf {
        self.logs_dir.join(format!("{deployment_id}.log"))
    }
}
