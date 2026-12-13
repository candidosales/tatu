use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Alerts {
    pub recipient: String,
    pub sender: String,
    /// `resend` or `cloudflare`.
    pub provider: &'static str,
    /// The stored key's last 4 characters; the key itself never leaves the server.
    pub key_hint: Option<String>,
    pub cloudflare_account: String,
    /// The Slack URL's last 4 characters; the URL can post to the channel, so it stays here.
    pub slack_hint: Option<String>,
    pub webhook_url: String,
    /// Only in the reply to the save that set a new webhook URL.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub webhook_secret: Option<String>,
    pub cpu_pct: i32,
    pub mem_pct: i32,
    pub every_secs: u32,
    pub rules: Vec<Rule>,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Rule {
    /// One of `cpu`, `memory`, `disk`, `services`, `apps`, `deploy`, `ports`, `cron`.
    pub key: &'static str,
    pub on: bool,
    /// Current percent, for `cpu`, `memory` and `disk`.
    pub now: Option<i32>,
    /// What breaks the rule right now: app slugs, `docker_down`, `container:port`…
    pub firing: Vec<String>,
}

/// Only the fields sent change. A blank `api_key` keeps the stored one; a
/// blank `slack_url` or `webhook_url` removes it.
#[derive(Deserialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct AlertsPatch {
    #[ts(optional)]
    pub recipient: Option<String>,
    #[ts(optional)]
    pub sender: Option<String>,
    #[ts(optional)]
    pub provider: Option<String>,
    #[ts(optional)]
    pub api_key: Option<String>,
    #[ts(optional)]
    pub cloudflare_account: Option<String>,
    #[ts(optional)]
    pub slack_url: Option<String>,
    #[ts(optional)]
    pub webhook_url: Option<String>,
    #[ts(optional)]
    pub cpu_pct: Option<i32>,
    #[ts(optional)]
    pub mem_pct: Option<i32>,
    #[ts(optional)]
    pub off: Option<Vec<String>>,
}
