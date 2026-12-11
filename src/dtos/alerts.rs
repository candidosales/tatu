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
    pub cpu_pct: i32,
    pub mem_pct: i32,
    pub every_secs: u32,
    pub rules: Vec<Rule>,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Rule {
    /// One of `cpu`, `memory`, `disk`, `services`, `apps`, `deploy`, `ports`.
    pub key: &'static str,
    pub on: bool,
    /// Current percent, for `cpu`, `memory` and `disk`.
    pub now: Option<i32>,
    /// What breaks the rule right now: app slugs, `docker_down`, `container:port`…
    pub firing: Vec<String>,
}

/// Only the fields sent change. A blank `api_key` keeps the stored one.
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
    pub cpu_pct: Option<i32>,
    #[ts(optional)]
    pub mem_pct: Option<i32>,
    #[ts(optional)]
    pub off: Option<Vec<String>>,
}
