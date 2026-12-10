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
    /// The Caddyfile Tatu writes. Caddy runs with `--config` pointing at it.
    pub caddyfile: PathBuf,
    /// Caddy site address that exposes `/hooks/*`, like `tatu.example.com`.
    pub hooks_site: String,
    /// Caddy global options, written verbatim into the Caddyfile's first
    /// block, like `email ops@example.com` or `http_port 8080`.
    pub caddy_global: Option<String>,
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
    pub fn log_file(&self, deployment_id: i64) -> PathBuf {
        self.logs_dir.join(format!("{deployment_id}.log"))
    }
}
