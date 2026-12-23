//! Email alerts: a loop that watches the host and the apps, and mails the
//! developer when something breaks and again when it recovers.
use std::{
    collections::HashMap,
    fmt::Write,
    sync::{LazyLock, Mutex},
    time::Duration,
};

use chrono::{DateTime, Utc};
use futures_util::StreamExt;
use loco_rs::prelude::*;

use crate::{
    data::{
        alert_mail::{lasted, when, Letter},
        runtime, server,
        settings::{MailProvider, Settings},
    },
    dtos,
    models::{
        alerts::{self, Config},
        apps, backup_runs, backups, cron_jobs,
    },
};

/// CPU or memory has to stay over its limit this many checks in a row.
const SUSTAIN: u32 = 5;
/// Log lines in a mail.
const TAIL: usize = 8;

/// Something broken right now.
#[derive(Debug, Clone)]
pub struct Firing {
    /// One of `alerts::RULES`.
    pub rule: &'static str,
    /// What broke, for the panel: an app slug, `docker_down`, `container:port`.
    pub what: String,
    /// Stable id across checks.
    pub key: String,
    /// "loja down"
    pub title: String,
    /// "loja back"
    pub back: String,
    pub rows: Vec<(&'static str, String)>,
    pub fix: Option<String>,
    /// `(label, panel path)` of the mail's button.
    pub button: (&'static str, String),
    /// `(slug, service)` whose last log lines go in the mail.
    pub logs: Option<(String, String)>,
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

/// The server's name and the panel's address, for mail text and links.
#[derive(Clone)]
pub struct Place {
    host: String,
    url: String,
}

impl Place {
    pub async fn new(ctx: &AppContext) -> Self {
        Self {
            host: server::output("hostname", &[])
                .await
                .unwrap_or_else(|| "server".into()),
            url: ctx.config.server.host.trim_end_matches('/').to_string(),
        }
    }

    fn letter(&self, rule: &'static str) -> Letter {
        let name = match rule {
            "cpu" => "CPU",
            "memory" => "Memory",
            "disk" => "Disk",
            "services" => "Docker and Caddy",
            "apps" => "Apps",
            "deploy" => "Deploy",
            "ports" => "Open ports",
            "cron" => "Cron",
            "backup" => "Backups",
            _ => "",
        };
        Letter {
            event: "down",
            rule,
            key: String::new(),
            subject: String::new(),
            preheader: String::new(),
            ok: false,
            pill: "Down",
            title: String::new(),
            rows: vec![],
            log: vec![],
            fix: None,
            button: None,
            why: format!("Sent because the {name} alert is on"),
            settings_url: format!("{}/server/alerts", self.url),
        }
    }

    fn alert(&self, f: &Firing, since: DateTime<Utc>, log: Vec<String>) -> Letter {
        let mut rows = f.rows.clone();
        rows.push(("Server", self.host.clone()));
        // The inbox shows the time; the gray line says what the subject does not.
        let preheader = f
            .fix
            .iter()
            .map(String::as_str)
            .chain(rows.iter().map(|r| r.1.as_str()))
            .collect::<Vec<_>>()
            .join(" · ");
        rows.insert(rows.len() - 1, ("Since", when(since)));
        Letter {
            key: f.key.clone(),
            subject: format!("{} {}", icon(f.rule), f.title),
            preheader,
            title: f.title.clone(),
            rows,
            log,
            fix: f.fix.clone(),
            button: Some((f.button.0, format!("{}{}", self.url, f.button.1))),
            ..self.letter(f.rule)
        }
    }

    fn resolved(&self, f: &Firing, since: DateTime<Utc>, now: DateTime<Utc>) -> Letter {
        let span = format!("{} to {}", since.format("%H:%M"), when(now));
        let took = lasted(since, now);
        Letter {
            event: "resolved",
            key: f.key.clone(),
            subject: format!("✅ {} · {took}", f.back),
            preheader: format!(
                "down {}–{} UTC · {}",
                since.format("%H:%M"),
                now.format("%H:%M"),
                self.host
            ),
            ok: true,
            pill: "Resolved",
            title: f.back.clone(),
            rows: vec![
                ("Lasted", took),
                ("From", span),
                ("Server", self.host.clone()),
            ],
            button: Some((f.button.0, format!("{}{}", self.url, f.button.1))),
            ..self.letter(f.rule)
        }
    }
}

/// The subject's first character: how bad, before reading a word.
/// 🔴 something is down, ❌ an action failed and what ran before still runs,
/// ⚠️ near a limit, 🔓 exposed. Every resolution is ✅.
fn icon(rule: &str) -> &'static str {
    match rule {
        "deploy" | "cron" | "backup" => "❌",
        "cpu" | "memory" | "disk" => "⚠️",
        "ports" => "🔓",
        _ => "🔴",
    }
}

/// The deploy's error: the last line before the rollback that says "error",
/// else the last line before the rollback.
fn error_line<'a>(lines: &[&'a str]) -> Option<&'a str> {
    let failed: Vec<&str> = lines
        .iter()
        .take_while(|l| !l.starts_with("rolling back to "))
        .map(|l| l.trim())
        .collect();
    failed
        .iter()
        .rev()
        .find(|l| l.to_lowercase().contains("error"))
        .or(failed.last())
        .copied()
}

/// Where alerts go: email, Slack, a webhook, any of them.
pub struct Outbox {
    mail: Option<Mail>,
    slack: Option<String>,
    /// `(url, signing secret)`
    webhook: Option<(String, String)>,
}

struct Mail {
    url: String,
    key: String,
    from: String,
    to: String,
}

impl Outbox {
    /// `None` while no channel is set. `cfg` passed `Config::check`.
    #[must_use]
    pub fn new(cfg: &Config, settings: &Settings) -> Option<Self> {
        let api = settings.alerts.as_ref().and_then(|a| a.api.as_deref());
        let mail = cfg.recipient.as_ref().and_then(|to| {
            let url = match cfg.provider {
                MailProvider::Resend => api.unwrap_or("https://api.resend.com/emails").into(),
                MailProvider::Cloudflare => format!(
                    "{}/accounts/{}/email/sending/send",
                    api.unwrap_or("https://api.cloudflare.com/client/v4"),
                    cfg.cloudflare_account.as_deref()?
                ),
            };
            Some(Mail {
                url,
                key: cfg.api_key.clone()?,
                from: format!("Tatu <{}>", cfg.sender.as_deref()?),
                to: to.clone(),
            })
        });
        let webhook = cfg.webhook_url.clone().zip(cfg.webhook_secret.clone());
        (mail.is_some() || cfg.slack_url.is_some() || webhook.is_some()).then(|| Self {
            mail,
            slack: cfg.slack_url.clone(),
            webhook,
        })
    }

    /// Sends to every channel; one failing does not stop the others.
    ///
    /// # Errors
    /// Each refusing channel with its status and message, one per line.
    pub async fn send(&self, l: &Letter) -> std::result::Result<(), String> {
        let http = reqwest::Client::new();
        let post = |url: &str| http.post(url).timeout(Duration::from_secs(15));
        let mut tries = vec![];
        if let Some(m) = &self.mail {
            // Resend and Cloudflare take the same body.
            let body = serde_json::json!({
                "from": m.from, "to": m.to, "subject": l.subject,
                "text": l.text(), "html": l.html(),
            });
            tries.push(("email", post(&m.url).bearer_auth(&m.key).json(&body)));
        }
        if let Some(url) = &self.slack {
            tries.push(("slack", post(url).json(&l.slack())));
        }
        if let Some((url, secret)) = &self.webhook {
            let body = l.json(Utc::now()).to_string();
            let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());
            let sig = ring::hmac::sign(&key, body.as_bytes())
                .as_ref()
                .iter()
                .fold(String::new(), |mut h, b| {
                    let _ = write!(h, "{b:02x}");
                    h
                });
            tries.push((
                "webhook",
                post(url)
                    .header("Content-Type", "application/json")
                    .header("X-Tatu-Event", l.event)
                    .header("X-Tatu-Signature", format!("sha256={sig}"))
                    .body(body),
            ));
        }
        let mut errors = vec![];
        for (channel, req) in tries {
            let err = match req.send().await {
                Ok(res) if res.status().is_success() => None,
                Ok(res) => Some(format!(
                    "{} {}",
                    res.status(),
                    res.text().await.unwrap_or_default()
                )),
                // the Slack URL is a credential; reqwest puts it in the message
                Err(e) => Some(e.without_url().to_string()),
            };
            match err {
                None => tracing::info!(channel, subject = l.subject, "alert sent"),
                Some(e) => {
                    tracing::error!(channel, subject = l.subject, error = %e, "alert not sent");
                    errors.push(format!("{channel}: {e}"));
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("\n"))
        }
    }
}

/// Sends a deploy failure when the `deploy` rule is on. Never fails the caller.
pub async fn deploy_failed(ctx: &AppContext, settings: &Settings, slug: &str, id: i64) {
    let Ok(cfg) = alerts::Model::config(&ctx.db, settings).await else {
        return;
    };
    let (true, Some(out)) = (cfg.on("deploy"), Outbox::new(&cfg, settings)) else {
        return;
    };
    let place = Place::new(ctx).await;
    let log = tokio::fs::read_to_string(settings.log_file(id))
        .await
        .unwrap_or_default();
    let lines: Vec<&str> = log.lines().filter(|l| !l.trim().is_empty()).collect();
    let title = format!("{slug} deploy failed");
    let _ = out
        .send(&Letter {
            event: "deploy_failed",
            key: format!("deploy {slug}"),
            subject: format!("{} {title}", icon("deploy")),
            preheader: format!("#{id} · {}", error_line(&lines).unwrap_or(&place.host)),
            pill: "Failed",
            title,
            rows: vec![
                ("Deployment", format!("#{id}")),
                ("At", when(Utc::now())),
                ("Server", place.host.clone()),
            ],
            log: lines[lines.len().saturating_sub(TAIL)..]
                .iter()
                .map(|l| (*l).to_string())
                .collect(),
            button: Some(("Open deploys", format!("{}/apps/{slug}", place.url))),
            ..place.letter("deploy")
        })
        .await;
}

/// Starts the watcher. It runs with mail off too, so the panel shows the state.
///
/// # Errors
/// When the `alerts:` block of the config is incomplete, so a typo fails the boot.
pub fn start(ctx: &AppContext) -> Result<()> {
    let settings = Settings::from_ctx(ctx)?;
    if let Some(a) = &settings.alerts {
        Config {
            recipient: a.to.clone(),
            sender: a.from.clone(),
            provider: a.provider,
            api_key: a.api_key.clone(),
            cloudflare_account: a.cloudflare_account.clone(),
            slack_url: a.slack_url.clone(),
            webhook_url: a.webhook_url.clone(),
            webhook_secret: a.webhook_secret.clone(),
            cpu_pct: a.cpu_pct,
            mem_pct: a.mem_pct,
            off: vec![],
        }
        .check()
        .map_err(|e| Error::string(&format!("alerts settings: {e}")))?;
    }
    let ctx = ctx.clone();
    tokio::spawn(async move {
        let place = Place::new(&ctx).await;
        watch(ctx.db, settings, place).await;
    });
    Ok(())
}

async fn watch(db: DatabaseConnection, settings: Settings, place: Place) {
    let every = settings.alerts.as_ref().map_or(60, |a| a.every_secs);
    // ponytail: what was mailed lives in memory, so a restart re-sends an alert still firing.
    let mut sent: HashMap<String, (Firing, DateTime<Utc>)> = HashMap::new();
    let mut since: HashMap<String, DateTime<Utc>> = HashMap::new();
    let mut probe = Probe {
        prev_cpu: cpu_times().await,
        over: HashMap::new(),
    };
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
        let live = probe.run(&db, &cfg).await;
        let now = Utc::now();
        since.retain(|k, _| live.firing.iter().any(|f| &f.key == k));
        for f in &live.firing {
            since.entry(f.key.clone()).or_insert(now);
        }

        let on: Vec<&Firing> = live.firing.iter().filter(|f| cfg.on(f.rule)).collect();
        if let Some(out) = Outbox::new(&cfg, &settings) {
            for f in &on {
                if !sent.contains_key(&f.key) {
                    let log = match &f.logs {
                        Some((slug, service)) => tail(slug, service).await,
                        None => vec![],
                    };
                    let _ = out.send(&place.alert(f, since[&f.key], log)).await;
                }
            }
            for (key, (f, t0)) in &sent {
                if cfg.on(f.rule) && !on.iter().any(|x| &x.key == key) {
                    let _ = out.send(&place.resolved(f, *t0, now)).await;
                }
            }
            sent = on
                .iter()
                .map(|f| (f.key.clone(), ((*f).clone(), since[&f.key])))
                .collect();
        } else {
            sent.clear();
        }
        if let Ok(mut l) = LIVE.lock() {
            *l = live;
        }
    }
}

/// What the watcher carries between checks.
struct Probe {
    prev_cpu: Option<(f64, f64)>,
    over: HashMap<&'static str, u32>,
}

impl Probe {
    async fn run(&mut self, db: &DatabaseConnection, cfg: &Config) -> Live {
        let mut live = Live::default();
        let cpu = cpu_times().await;
        live.cpu = match (self.prev_cpu, cpu) {
            (Some((t0, i0)), Some((t1, i1))) if t1 > t0 => {
                Some(pct(100.0 * (1.0 - (i1 - i0) / (t1 - t0))))
            }
            _ => None,
        };
        self.prev_cpu = cpu;
        live.memory = mem_pct().await;
        for (rule, name, now, limit) in [
            ("cpu", "CPU", live.cpu, cfg.cpu_pct),
            ("memory", "Memory", live.memory, cfg.mem_pct),
        ] {
            let n = self.over.entry(rule).or_default();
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
                    title: format!("{name} {}%", now.unwrap_or_default()),
                    back: format!("{name} under {limit}%"),
                    rows: vec![
                        ("Now", format!("{}%", now.unwrap_or_default())),
                        ("Limit", format!("{limit}% for {SUSTAIN} checks")),
                    ],
                    fix: None,
                    button: ("Open server", "/server".into()),
                    logs: None,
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
            let arg = |i: usize| c.args.get(i).cloned().unwrap_or_default();
            let (rule, what, title, back, rows) = match c.code {
                "disk_full" => (
                    "disk",
                    String::new(),
                    format!("Disk {}% full", arg(0)),
                    "Disk has room again".into(),
                    vec![("Used", arg(1))],
                ),
                "port_open" => (
                    "ports",
                    c.args.join(":"),
                    format!("Port {} open", arg(1)),
                    format!("Port {} closed", arg(1)),
                    vec![("Container", arg(0))],
                ),
                code => {
                    let name = if code == "docker_down" {
                        "Docker"
                    } else {
                        "Caddy"
                    };
                    (
                        "services",
                        code.to_string(),
                        format!("{name} down"),
                        format!("{name} back"),
                        vec![],
                    )
                }
            };
            live.firing.push(Firing {
                rule,
                what,
                // The disk percent moves; one key keeps it one alert.
                key: if rule == "disk" {
                    rule.into()
                } else {
                    format!("{} {}", c.code, c.args.join(" "))
                        .trim_end()
                        .to_string()
                },
                title,
                back,
                rows,
                fix: c.fix,
                button: ("Open server", "/server".into()),
                logs: None,
            });
        }

        live.firing.extend(apps_down(db).await);
        live.firing.extend(cron_failing(db).await);
        live.firing.extend(backup_failing(db).await);
        live
    }
}

/// Apps with a crashed or restarting container, or none running.
async fn apps_down(db: &DatabaseConnection) -> Vec<Firing> {
    let mut down = Vec::new();
    for app in apps::Model::all(db).await.unwrap_or_default() {
        let all = runtime::services(&app.slug).await;
        // A one-shot service exits 0 by design; the app is down when one
        // crashed, one restarts, or nothing runs at all.
        let none_running = !all.is_empty() && all.iter().all(|c| c.state != "running");
        let bad: Vec<&runtime::Container> = all
            .iter()
            .filter(|c| none_running || c.exit_code.is_some() || c.state == "restarting")
            .collect();
        let Some(first) = bad.first() else {
            continue;
        };
        let slug = &app.slug;
        down.push(Firing {
            rule: "apps",
            what: slug.clone(),
            key: format!("app {slug}"),
            title: format!("{slug} down"),
            back: format!("{slug} back"),
            rows: bad
                .iter()
                .map(|c| {
                    let code = c
                        .exit_code
                        .map_or_else(String::new, |e| format!(" (code {e})"));
                    ("Service", format!("{} · {}{code}", c.service, c.state))
                })
                .collect(),
            fix: None,
            button: ("Open logs", format!("/apps/{slug}/logs")),
            logs: Some((slug.clone(), first.service.clone())),
        });
    }
    down
}

/// Enabled cron jobs whose latest run failed.
async fn cron_failing(db: &DatabaseConnection) -> Vec<Firing> {
    let mut out = Vec::new();
    for job in cron_jobs::Model::enabled(db).await.unwrap_or_default() {
        let Some(run) = job
            .runs(db, 1)
            .await
            .ok()
            .and_then(|r| r.into_iter().next())
        else {
            continue;
        };
        if run.ok {
            continue;
        }
        let Ok(Some(app)) = apps::Entity::find_by_id(job.app_id).one(db).await else {
            continue;
        };
        let slug = app.slug;
        let tail: String = run.body.chars().take(300).collect();
        out.push(Firing {
            rule: "cron",
            what: slug.clone(),
            key: format!("cron {}", job.id),
            title: format!("{slug}: {} failed", job.title),
            back: format!("{slug}: {} works again", job.title),
            rows: vec![
                (
                    "Status",
                    run.status
                        .map_or_else(|| "no answer".into(), |s| s.to_string()),
                ),
                ("Path", job.path),
                ("Response", tail),
            ],
            fix: None,
            button: ("Open cron", format!("/apps/{slug}/cron")),
            logs: None,
        });
    }
    out
}

/// Backed-up databases whose latest copy failed or lost over half its size.
async fn backup_failing(db: &DatabaseConnection) -> Vec<Firing> {
    let Ok(b) = backups::Model::current(db).await else {
        return vec![];
    };
    let mut out = Vec::new();
    for (target, _) in backups::Model::targets(db).await.unwrap_or_default() {
        if !b.on(&target) {
            continue;
        }
        let Ok(Some(run)) = backup_runs::Model::latest(db, &target).await else {
            continue;
        };
        let name = if target == backups::PANEL {
            "tatu"
        } else {
            &target
        };
        let (key, title, back, rows) = if !run.ok {
            (
                format!("backup {target}"),
                format!("{name}: backup failed"),
                format!("{name}: backup works again"),
                vec![("Error", run.body.chars().take(300).collect())],
            )
        } else if let Ok(Some(before)) = run.shrunk_from(db).await {
            (
                format!("backup size {target}"),
                format!("{name}: backup lost over half its size"),
                format!("{name}: backup size is steady again"),
                vec![("Before", kb(before)), ("Now", kb(run.bytes))],
            )
        } else {
            continue;
        };
        out.push(Firing {
            rule: "backup",
            what: target.clone(),
            key,
            title,
            back,
            rows,
            fix: None,
            button: ("Open backups", "/server/backups".into()),
            logs: None,
        });
    }
    out
}

fn kb(bytes: i64) -> String {
    format!("{} kB", (bytes + 999) / 1000)
}

/// The service's last log lines, without compose's prefix and timestamps.
async fn tail(slug: &str, service: &str) -> Vec<String> {
    let Ok(lines) = runtime::logs(slug, Some(service), 50, false) else {
        return vec![];
    };
    let read = lines
        .map(|l| {
            let l = l
                .split_once(" | ")
                .map_or(l.as_str(), |(_, r)| r)
                .trim_start();
            l.split_once(' ')
                .filter(|(t, _)| DateTime::parse_from_rfc3339(t).is_ok())
                .map_or(l, |(_, r)| r)
                .to_string()
        })
        .collect::<Vec<_>>();
    let all = tokio::time::timeout(Duration::from_secs(5), read)
        .await
        .unwrap_or_default();
    all[all.len().saturating_sub(TAIL)..].to_vec()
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

/// A line of `/proc/meminfo` in kB; `None` off Linux.
pub async fn meminfo(key: &str) -> Option<f64> {
    tokio::fs::read_to_string("/proc/meminfo")
        .await
        .ok()?
        .lines()
        .find(|l| l.starts_with(key))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

/// Used memory.
async fn mem_pct() -> Option<i32> {
    let free = meminfo("MemAvailable:").await? / meminfo("MemTotal:").await?;
    Some(pct(100.0 * (1.0 - free)))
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
    let last4 = |k: &str| {
        let n = k.chars().count().saturating_sub(4);
        k.chars().skip(n).collect::<String>()
    };
    let key_hint = cfg.api_key.as_deref().map(last4);
    Ok(dtos::alerts::Alerts {
        recipient: cfg.recipient.unwrap_or_default(),
        sender: cfg.sender.unwrap_or_default(),
        provider: match cfg.provider {
            MailProvider::Resend => "resend",
            MailProvider::Cloudflare => "cloudflare",
        },
        key_hint,
        cloudflare_account: cfg.cloudflare_account.unwrap_or_default(),
        slack_hint: cfg.slack_url.as_deref().map(last4),
        webhook_url: cfg.webhook_url.unwrap_or_default(),
        webhook_secret: None,
        cpu_pct: cfg.cpu_pct,
        mem_pct: cfg.mem_pct,
        every_secs: settings.alerts.as_ref().map_or(60, |a| a.every_secs),
        rules,
    })
}

/// Sends a test to every channel in force.
///
/// # Errors
/// `BadRequest` when no channel is set, or listing the channels that refused it.
pub async fn test(ctx: &AppContext, settings: &Settings) -> Result<()> {
    let cfg = alerts::Model::config(&ctx.db, settings).await?;
    let out = Outbox::new(&cfg, settings)
        .ok_or_else(|| Error::BadRequest("alerts.need_channel".into()))?;
    let place = Place::new(ctx).await;
    out.send(&Letter {
        event: "test",
        subject: "📬 Tatu alerts reach this inbox".into(),
        preheader: format!("test from {}", place.host),
        ok: true,
        pill: "Test",
        title: "Alerts reach this inbox".into(),
        rows: vec![("Server", place.host.clone()), ("At", when(Utc::now()))],
        why: "Sent from the Alerts page".into(),
        ..place.letter("")
    })
    .await
    .map_err(Error::BadRequest)
}

#[cfg(test)]
mod tests {
    use super::error_line;

    #[test]
    fn deploy_error_line() {
        // the rollback's own lines and Docker's noise after the error are not the error
        let log = [
            "#8 [2/2] RUN exit 1",
            "#8 ERROR: process \"/bin/sh -c exit 1\" did not complete successfully: exit code: 1",
            "View build details: docker-desktop://dashboard/build/x",
            "step failed: exit status: 1",
            "rolling back to 423c21d",
            "error: none here, rollback ok",
            "rollback to 423c21d: ok",
        ];
        assert_eq!(
            error_line(&log),
            Some("#8 ERROR: process \"/bin/sh -c exit 1\" did not complete successfully: exit code: 1")
        );
        // no line says error: the last one before the rollback
        assert_eq!(
            error_line(&[
                "web crashed after start: exited (exit 137)",
                "rolling back to abc"
            ]),
            Some("web crashed after start: exited (exit 137)")
        );
        assert_eq!(error_line(&[]), None);
    }
}
