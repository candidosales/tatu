//! Email alerts: a loop that watches the host and the apps, and mails the
//! developer when something breaks and again when it recovers.
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::Duration,
};

use loco_rs::prelude::*;

use crate::{
    data::{
        runtime, server,
        settings::{MailProvider, Settings},
    },
    dtos,
    models::{
        alerts::{self, Config},
        apps,
    },
};

/// CPU or memory has to stay over its limit this many checks in a row.
const SUSTAIN: u32 = 5;

/// Something broken right now.
#[derive(Debug, Clone)]
pub struct Firing {
    /// One of `alerts::RULES`.
    pub rule: &'static str,
    /// What broke, for the panel: an app slug, `docker_down`, `container:port`.
    pub what: String,
    /// Stable id, also the mail subject.
    pub key: String,
    pub text: String,
}

/// The last check, for the panel.
#[derive(Debug, Clone, Default)]
pub struct Live {
    pub cpu: Option<i32>,
    pub memory: Option<i32>,
    pub disk: Option<i32>,
    pub firing: Vec<Firing>,
}

static LIVE: LazyLock<Mutex<Live>> = LazyLock::new(Mutex::default);

/// Where alerts go and how.
pub struct Mail {
    url: String,
    key: String,
    from: String,
    to: String,
}

impl Mail {
    /// `None` while there is no recipient. `cfg` passed `Config::check`.
    #[must_use]
    pub fn new(cfg: &Config, settings: &Settings) -> Option<Self> {
        let api = settings.alerts.as_ref().and_then(|a| a.api.as_deref());
        let url = match cfg.provider {
            MailProvider::Resend => api.unwrap_or("https://api.resend.com/emails").into(),
            MailProvider::Cloudflare => format!(
                "{}/accounts/{}/email/sending/send",
                api.unwrap_or("https://api.cloudflare.com/client/v4"),
                cfg.cloudflare_account.as_deref()?
            ),
        };
        Some(Self {
            url,
            key: cfg.api_key.clone()?,
            from: cfg.sender.clone()?,
            to: cfg.recipient.clone()?,
        })
    }

    /// Resend and Cloudflare take the same body.
    ///
    /// # Errors
    /// The provider's status and message when it refuses the mail.
    pub async fn send(&self, subject: &str, text: &str) -> std::result::Result<(), String> {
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
            .map_err(|e| e.to_string())?;
        if res.status().is_success() {
            tracing::info!(subject, "alert sent");
            return Ok(());
        }
        let msg = format!("{} {}", res.status(), res.text().await.unwrap_or_default());
        tracing::error!(subject, error = %msg, "alert not sent");
        Err(msg)
    }
}

/// Mails a deploy failure when the `deploy` rule is on. Never fails the caller.
pub async fn deploy_failed(db: &DatabaseConnection, settings: &Settings, slug: &str, text: &str) {
    let Ok(cfg) = alerts::Model::config(db, settings).await else {
        return;
    };
    if let (true, Some(mail)) = (cfg.on("deploy"), Mail::new(&cfg, settings)) {
        let _ = mail
            .send(&format!("[tatu] deploy failed: {slug}"), text)
            .await;
    }
}

/// Starts the watcher. It runs with mail off too, so the panel shows the state.
///
/// # Errors
/// When the `alerts:` block of the config is incomplete, so a typo fails the boot.
pub fn start(ctx: &AppContext) -> Result<()> {
    let settings = Settings::from_ctx(ctx)?;
    let db = ctx.db.clone();
    if let Some(a) = &settings.alerts {
        Config {
            recipient: a.to.clone(),
            sender: a.from.clone(),
            provider: a.provider,
            api_key: a.api_key.clone(),
            cloudflare_account: a.cloudflare_account.clone(),
            cpu_pct: a.cpu_pct,
            mem_pct: a.mem_pct,
            off: vec![],
        }
        .check()
        .map_err(|e| Error::string(&format!("alerts settings: {e}")))?;
    }
    tokio::spawn(async move { watch(db, settings).await });
    Ok(())
}

async fn watch(db: DatabaseConnection, settings: Settings) {
    let every = settings.alerts.as_ref().map_or(60, |a| a.every_secs);
    // ponytail: what was mailed lives in memory, so a restart re-sends an alert still firing.
    let mut sent: HashMap<String, &'static str> = HashMap::new();
    let mut over: HashMap<&str, u32> = HashMap::new();
    let mut prev_cpu = cpu_times().await;
    let mut tick = tokio::time::interval(Duration::from_secs(u64::from(every)));
    loop {
        tick.tick().await;
        let cfg = match alerts::Model::config(&db, &settings).await {
            Ok(c) => c,
            Err(e) => {
                tracing::error!(error = %e, "alerts: cannot read settings");
                continue;
            }
        };
        let mut live = Live::default();

        let cpu = cpu_times().await;
        live.cpu = match (prev_cpu, cpu) {
            (Some((t0, i0)), Some((t1, i1))) if t1 > t0 => {
                Some(pct(100.0 * (1.0 - (i1 - i0) / (t1 - t0))))
            }
            _ => None,
        };
        prev_cpu = cpu;
        live.memory = mem_pct().await;
        for (rule, now, limit) in [
            ("cpu", live.cpu, cfg.cpu_pct),
            ("memory", live.memory, cfg.mem_pct),
        ] {
            let n = over.entry(rule).or_default();
            *n = if now.is_some_and(|p| p >= limit) {
                *n + 1
            } else {
                0
            };
            if *n >= SUSTAIN {
                live.firing.push(Firing {
                    rule,
                    what: String::new(),
                    key: rule.into(),
                    text: format!("{rule} at {}% (limit {limit}%)", now.unwrap_or_default()),
                });
            }
        }

        for c in server::run().await {
            if c.code.starts_with("disk") {
                live.disk = c.args.first().and_then(|p| p.parse().ok());
            }
            if c.level != "bad" {
                continue;
            }
            let (rule, what) = match c.code {
                "disk_full" => ("disk", String::new()),
                "port_open" => ("ports", c.args.join(":")),
                code => ("services", code.to_string()),
            };
            let key = format!("{} {}", c.code, c.args.join(" "))
                .trim_end()
                .to_string();
            let fix = c.fix.map_or_default(|f| format!("\nfix: {f}"));
            live.firing.push(Firing {
                rule,
                what,
                text: format!("{key}{fix}"),
                key,
            });
        }

        live.firing.extend(apps_down(&db).await);

        let now: Vec<&Firing> = live.firing.iter().filter(|f| cfg.on(f.rule)).collect();
        if let Some(mail) = Mail::new(&cfg, &settings) {
            for f in &now {
                if !sent.contains_key(&f.key) {
                    let _ = mail.send(&format!("[tatu] {}", f.key), &f.text).await;
                }
            }
            for (key, rule) in &sent {
                if cfg.on(rule) && !now.iter().any(|f| &f.key == key) {
                    let _ = mail
                        .send(&format!("[tatu] resolved: {key}"), "back to normal")
                        .await;
                }
            }
            sent = now.iter().map(|f| (f.key.clone(), f.rule)).collect();
        } else {
            sent.clear();
        }
        if let Ok(mut l) = LIVE.lock() {
            *l = live;
        }
    }
}

/// Apps with a crashed or restarting container, or none running.
async fn apps_down(db: &DatabaseConnection) -> Vec<Firing> {
    let mut down_apps = Vec::new();
    for app in apps::Model::all(db).await.unwrap_or_default() {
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
            down_apps.push(Firing {
                rule: "apps",
                what: app.slug.clone(),
                key: format!("app {}", app.slug),
                text: format!("app {} is not running\n{}", app.slug, down.join("\n")),
            });
        }
    }
    down_apps
}

#[allow(clippy::cast_possible_truncation)]
fn pct(v: f64) -> i32 {
    v.round().clamp(0.0, 100.0) as i32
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
async fn mem_pct() -> Option<i32> {
    let info = tokio::fs::read_to_string("/proc/meminfo").await.ok()?;
    let kb = |key: &str| {
        info.lines()
            .find(|l| l.starts_with(key))?
            .split_whitespace()
            .nth(1)?
            .parse::<f64>()
            .ok()
    };
    Some(pct(100.0 * (1.0 - kb("MemAvailable:")? / kb("MemTotal:")?)))
}

/// The panel's view: the settings in force plus the last check.
///
/// # Errors
/// On database errors.
pub async fn view(db: &DatabaseConnection, settings: &Settings) -> Result<dtos::alerts::Alerts> {
    let cfg = alerts::Model::config(db, settings).await?;
    let live = LIVE.lock().map_or_else(|_| Live::default(), |l| l.clone());
    let rules = alerts::RULES
        .iter()
        .map(|&key| dtos::alerts::Rule {
            key,
            on: cfg.on(key),
            now: match key {
                "cpu" => live.cpu,
                "memory" => live.memory,
                "disk" => live.disk,
                _ => None,
            },
            firing: live
                .firing
                .iter()
                .filter(|f| f.rule == key)
                .map(|f| f.what.clone())
                .collect(),
        })
        .collect();
    let key_hint = cfg.api_key.as_deref().map(|k| {
        let n = k.chars().count().saturating_sub(4);
        k.chars().skip(n).collect()
    });
    Ok(dtos::alerts::Alerts {
        recipient: cfg.recipient.unwrap_or_default(),
        sender: cfg.sender.unwrap_or_default(),
        provider: match cfg.provider {
            MailProvider::Resend => "resend",
            MailProvider::Cloudflare => "cloudflare",
        },
        key_hint,
        cloudflare_account: cfg.cloudflare_account.unwrap_or_default(),
        cpu_pct: cfg.cpu_pct,
        mem_pct: cfg.mem_pct,
        every_secs: settings.alerts.as_ref().map_or(60, |a| a.every_secs),
        rules,
    })
}

/// Sends a test mail with the settings in force.
///
/// # Errors
/// `BadRequest` when mail is off or the provider refuses it.
pub async fn test(db: &DatabaseConnection, settings: &Settings) -> Result<()> {
    let cfg = alerts::Model::config(db, settings).await?;
    let mail = Mail::new(&cfg, settings)
        .ok_or_else(|| Error::BadRequest("alerts.need_recipient".into()))?;
    mail.send("[tatu] test", "Alerts from Tatu reach this inbox.")
        .await
        .map_err(Error::BadRequest)
}
