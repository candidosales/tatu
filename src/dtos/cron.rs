use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::models::{_entities::cron_runs, cron_jobs};

/// Runs listed with each job, for its squares.
pub const RECENT: u64 = 14;

/// What the panel and MCP send to create or change a job.
#[derive(Debug, Deserialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct CronParams {
    pub title: String,
    /// Starts with `/`; called on the app's port.
    pub path: String,
    /// Five-field crontab, like `20 7 * * *`.
    pub schedule: String,
    /// IANA name, like `America/Toronto`.
    pub timezone: String,
    pub enabled: bool,
}

/// An app's jobs and where they are called.
#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct CronJobs {
    /// `127.0.0.1:<port>`; empty while the app has no port.
    pub target: Option<String>,
    pub jobs: Vec<CronJob>,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct CronJob {
    #[ts(type = "number")]
    pub id: i64,
    pub title: String,
    pub path: String,
    pub schedule: String,
    pub timezone: String,
    pub enabled: bool,
    /// The next 3 runs, RFC 3339 in the job's timezone.
    pub next: Vec<String>,
    /// Newest first; only the newest carries its body.
    pub runs: Vec<CronRun>,
}

impl CronJob {
    #[must_use]
    pub fn new(job: cron_jobs::Model, runs: Vec<cron_runs::Model>) -> Self {
        Self {
            next: job.when().map_or_default(|w| w.next(3)),
            runs: runs
                .into_iter()
                .enumerate()
                .map(|(i, r)| CronRun::new(r, i == 0))
                .collect(),
            id: job.id,
            title: job.title,
            path: job.path,
            schedule: job.schedule,
            timezone: job.timezone,
            enabled: job.enabled,
        }
    }
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct CronRun {
    #[ts(type = "number")]
    pub id: i64,
    /// HTTP status; empty when the call got no answer.
    #[ts(type = "number | null")]
    pub status: Option<i64>,
    pub ok: bool,
    #[ts(type = "number")]
    pub ms: i64,
    /// The start of the response, or why there was none.
    pub body: Option<String>,
    /// `schedule` or `manual`.
    pub trigger: String,
    pub created_at: String,
}

impl CronRun {
    #[must_use]
    pub fn new(r: cron_runs::Model, with_body: bool) -> Self {
        Self {
            id: r.id,
            status: r.status,
            ok: r.ok,
            ms: r.ms,
            body: with_body.then_some(r.body),
            trigger: r.trigger,
            created_at: r.created_at.to_rfc3339(),
        }
    }
}

/// The next runs of a schedule being typed.
#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct CronPreview {
    pub next: Vec<String>,
}
