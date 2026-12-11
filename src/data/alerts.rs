//! Email alerts: a loop that watches the host and the apps, and mails the
//! developer when something breaks and again when it recovers.
use std::{collections::HashMap, time::Duration};

use loco_rs::prelude::*;

use crate::{
    data::{
        runtime, server,
        settings::{Alerts, MailProvider, Settings},
    },
    models::apps,
};

/// CPU or memory has to stay over its limit this many checks in a row.
const SUSTAIN: u32 = 5;

/// Where alerts go and how, checked once at boot.
pub struct Mail {
    url: String,
    key: String,
    from: String,
    to: String,
}

impl Mail {
    /// `None` when alerts are off (no `to`).
    ///
    /// # Errors
    /// When `to` is set but the sender, the key or the Cloudflare account is missing.
    pub fn from_settings(settings: &Settings) -> Result<Option<Self>> {
        let Some(a) = &settings.alerts else {
            return Ok(None);
        };
        let Some(to) = a.to.clone() else {
            return Ok(None);
        };
        let need = |v: &Option<String>, name: &str| {
            v.clone()
                .ok_or_else(|| Error::string(&format!("alerts: {name} is required when to is set")))
        };
        let url = match a.provider {
            MailProvider::Resend => a
                .api
                .clone()
                .unwrap_or_else(|| "https://api.resend.com/emails".into()),
            MailProvider::Cloudflare => format!(
                "{}/accounts/{}/email/sending/send",
                a.api
                    .as_deref()
                    .unwrap_or("https://api.cloudflare.com/client/v4"),
                need(&a.cloudflare_account, "TATU_CF_ACCOUNT")?
            ),
        };
        Ok(Some(Self {
            url,
            key: need(&a.api_key, "TATU_MAIL_KEY")?,
            from: need(&a.from, "TATU_ALERT_FROM")?,
            to,
        }))
    }

    /// Resend and Cloudflare take the same body. A failure is logged, not raised:
    /// a mail outage must not stop a deploy or the watcher.
    pub async fn send(&self, subject: &str, text: &str) {
        let body = serde_json::json!({
            "from": self.from, "to": self.to, "subject": subject, "text": text,
        });
        let res = reqwest::Client::new()
            .post(&self.url)
            .bearer_auth(&self.key)
            .json(&body)
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status);
        match res {
            Ok(_) => tracing::info!(subject, "alert sent"),
            Err(e) => tracing::error!(subject, error = %e, "alert not sent"),
        }
    }
}

/// Starts the watcher when alerts are configured.
///
/// # Errors
/// When the alert settings are incomplete, so a typo fails the boot.
pub fn start(ctx: &AppContext) -> Result<()> {
    let settings = Settings::from_ctx(ctx)?;
    let Some(mail) = Mail::from_settings(&settings)? else {
        return Ok(());
    };
    let alerts = settings.alerts.clone().unwrap_or_default();
    let db = ctx.db.clone();
    tokio::spawn(async move { watch(db, mail, alerts).await });
    Ok(())
}

async fn watch(db: DatabaseConnection, mail: Mail, cfg: Alerts) {
    // ponytail: state lives in memory, so a restart re-sends an alert that is still firing.
    let mut firing: HashMap<String, String> = HashMap::new();
    let mut over: HashMap<&str, u32> = HashMap::new();
    let mut prev_cpu = cpu_times().await;
    let mut tick = tokio::time::interval(Duration::from_secs(cfg.every_secs));
    loop {
        tick.tick().await;
        let mut now: HashMap<String, String> = HashMap::new();

        let cpu = cpu_times().await;
        let cpu_pct = match (prev_cpu, cpu) {
            (Some((t0, i0)), Some((t1, i1))) if t1 > t0 => {
                Some(100.0 * (1.0 - (i1 - i0) / (t1 - t0)))
            }
            _ => None,
        };
        prev_cpu = cpu;
        for (name, pct, limit) in [
            ("cpu", cpu_pct, cfg.cpu_pct),
            ("memory", mem_pct().await, cfg.mem_pct),
        ] {
            let n = over.entry(name).or_default();
            *n = if pct.is_some_and(|p| p >= limit) {
                *n + 1
            } else {
                0
            };
            if *n >= SUSTAIN {
                now.insert(
                    name.into(),
                    format!(
                        "{name} at {:.0}% (limit {limit:.0}%)",
                        pct.unwrap_or_default()
                    ),
                );
            }
        }

        for c in server::run().await.into_iter().filter(|c| c.level == "bad") {
            let key = format!("{} {}", c.code, c.args.join(" "))
                .trim_end()
                .to_string();
            let fix = c.fix.map_or_default(|f| format!("\nfix: {f}"));
            now.insert(key.clone(), format!("{key}{fix}"));
        }

        for app in apps::Model::all(&db).await.unwrap_or_default() {
            let all = runtime::services(&app.slug).await;
            // A one-shot service exits 0 by design; the app is down when one
            // crashed, one restarts, or nothing runs at all.
            let crashed = |c: &runtime::Container| c.exit_code.is_some() || c.state == "restarting";
            let none_running = !all.is_empty() && all.iter().all(|c| c.state != "running");
            let down: Vec<String> = all
                .iter()
                .filter(|c| none_running || crashed(c))
                .map(|c| {
                    format!(
                        "{}: {} (exit {})",
                        c.service,
                        c.state,
                        c.exit_code.unwrap_or_default()
                    )
                })
                .collect();
            if !down.is_empty() {
                now.insert(
                    format!("app {}", app.slug),
                    format!("app {} is not running\n{}", app.slug, down.join("\n")),
                );
            }
        }

        for (key, text) in &now {
            if !firing.contains_key(key) {
                mail.send(&format!("[tatu] {key}"), text).await;
            }
        }
        for key in firing.keys().filter(|k| !now.contains_key(*k)) {
            mail.send(&format!("[tatu] resolved: {key}"), "back to normal")
                .await;
        }
        firing = now;
    }
}

/// `(total, idle)` jiffies from the first line of `/proc/stat`; `None` off Linux.
async fn cpu_times() -> Option<(f64, f64)> {
    let stat = tokio::fs::read_to_string("/proc/stat").await.ok()?;
    let n: Vec<f64> = stat
        .lines()
        .next()?
        .split_whitespace()
        .skip(1)
        .filter_map(|v| v.parse().ok())
        .collect();
    // idle + iowait count as idle.
    Some((n.iter().sum(), n.get(3)? + n.get(4).unwrap_or(&0.0)))
}

/// Used memory, from `MemTotal` and `MemAvailable`; `None` off Linux.
async fn mem_pct() -> Option<f64> {
    let info = tokio::fs::read_to_string("/proc/meminfo").await.ok()?;
    let kb = |key: &str| {
        info.lines()
            .find(|l| l.starts_with(key))?
            .split_whitespace()
            .nth(1)?
            .parse::<f64>()
            .ok()
    };
    Some(100.0 * (1.0 - kb("MemAvailable:")? / kb("MemTotal:")?))
}
