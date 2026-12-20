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
    /// GitHub's REST API. Only the E2E points it elsewhere.
    #[serde(default = "github_api")]
    pub github_api: String,
    /// GitHub's web host: clone URLs and the app's install page.
    #[serde(default = "github_web")]
    pub github_web: String,
    /// Alerts. Off while there is no channel.
    #[serde(default)]
    pub alerts: Option<Alerts>,
}

/// The `alerts:` block: where alerts go and the limits.
#[derive(Debug, Clone, Deserialize)]
pub struct Alerts {
    pub to: Option<String>,
    pub from: Option<String>,
    #[serde(default)]
    pub provider: MailProvider,
    pub api_key: Option<String>,
    /// Required with the `cloudflare` provider.
    pub cloudflare_account: Option<String>,
    /// The provider's API base. Only the E2E points it elsewhere.
    pub api: Option<String>,
    /// A Slack incoming webhook; Discord takes the same with `/slack` appended.
    pub slack_url: Option<String>,
    pub webhook_url: Option<String>,
    /// Signs webhook bodies. Required with `webhook_url`.
    pub webhook_secret: Option<String>,
    #[serde(default = "ninety")]
    pub cpu_pct: i32,
    #[serde(default = "ninety")]
    pub mem_pct: i32,
    /// Seconds between checks.
    #[serde(default = "sixty")]
    pub every_secs: u32,
}

impl Default for Alerts {
    fn default() -> Self {
        Self {
            to: None,
            from: None,
            provider: MailProvider::Resend,
            api_key: None,
            cloudflare_account: None,
            api: None,
            slack_url: None,
            webhook_url: None,
            webhook_secret: None,
            cpu_pct: ninety(),
            mem_pct: ninety(),
            every_secs: sixty(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MailProvider {
    #[default]
    Resend,
    Cloudflare,
}

const fn ninety() -> i32 {
    90
}

const fn sixty() -> u32 {
    60
}

fn github_api() -> String {
    "https://api.github.com".into()
}

fn github_web() -> String {
    "https://github.com".into()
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

    /// The Compose file Tatu writes for a repo with only a Dockerfile. It sits
    /// next to the checkout, so `git reset --hard` leaves it alone.
    #[must_use]
    pub fn generated_compose(&self, slug: &str) -> PathBuf {
        self.apps_dir.join(format!("{slug}.compose.json"))
    }

    /// The Compose override a rollback writes to start pinned images.
    #[must_use]
    pub fn pinned_compose(&self, slug: &str) -> PathBuf {
        self.apps_dir.join(format!("{slug}.pinned.json"))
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

    /// Where the GitHub App sends every push.
    #[must_use]
    pub fn github_hook_url(&self) -> String {
        self.webhook_url("_github")
    }

    /// Clone URL of a GitHub repo, `owner/name`.
    #[must_use]
    pub fn github_clone_url(&self, repo: &str) -> String {
        format!("{}/{repo}.git", self.github_web.trim_end_matches('/'))
    }

    #[must_use]
    pub fn log_file(&self, deployment_id: i64) -> PathBuf {
        self.logs_dir.join(format!("{deployment_id}.log"))
    }
}
