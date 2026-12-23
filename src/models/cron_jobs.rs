use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use croner::{
    parser::{CronParser, Seconds, Year},
    Cron,
};
use jiff::{tz::TimeZone, Timestamp};
use loco_rs::prelude::*;

pub use super::_entities::cron_jobs::{self, ActiveModel, Entity, Model};
use super::{_entities::cron_runs, apps};
use crate::{data::runtime, dtos::cron::CronParams};

/// Runs kept per job.
const KEEP: usize = 50;
/// Bytes of a response kept with its run.
const BODY: usize = 2048;
/// A call that takes longer fails.
const TIMEOUT: Duration = Duration::from_secs(600);

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}

/// What started a run.
#[derive(Debug, Clone, Copy)]
pub enum Trigger {
    Schedule,
    Manual,
}

/// A crontab and the timezone it is read in, checked.
pub struct When {
    cron: Cron,
    tz: TimeZone,
}

impl When {
    /// # Errors
    /// `cron.bad_schedule` or `cron.bad_timezone`.
    pub fn parse(schedule: &str, timezone: &str) -> std::result::Result<Self, String> {
        let cron = CronParser::builder()
            .seconds(Seconds::Disallowed)
            .year(Year::Disallowed)
            .build()
            .parse(schedule)
            .map_err(|_| "cron.bad_schedule".to_string())?;
        let tz = TimeZone::get(timezone).map_err(|_| "cron.bad_timezone".to_string())?;
        Ok(Self { cron, tz })
    }

    /// Whether the job is due in the minute starting at `minute`.
    #[must_use]
    pub fn due(&self, minute: DateTime<Utc>) -> bool {
        Timestamp::from_second(minute.timestamp()).is_ok_and(|t| {
            self.cron
                .is_time_matching(&t.to_zoned_datetime(self.tz.clone()))
                .unwrap_or(false)
        })
    }

    /// The first run after `t`.
    #[must_use]
    pub fn after(&self, t: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let t = Timestamp::from_second(t.timestamp()).ok()?;
        let next = self
            .cron
            .iter_after(t.to_zoned_datetime(self.tz.clone()))
            .next()?;
        DateTime::from_timestamp(next.timestamp().as_second(), 0)
    }

    /// The next `n` runs after now, in RFC 3339 with the job's offset.
    #[must_use]
    pub fn next(&self, n: usize) -> Vec<String> {
        self.cron
            .iter_after(Timestamp::now().to_zoned_datetime(self.tz.clone()))
            .take(n)
            .map(|t| t.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string())
            .collect()
    }
}

impl Model {
    /// The app's jobs, oldest first.
    ///
    /// # Errors
    /// On database errors.
    pub async fn for_app(db: &DatabaseConnection, app_id: i64) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(cron_jobs::Column::AppId.eq(app_id))
            .order_by_asc(cron_jobs::Column::Id)
            .all(db)
            .await?)
    }

    /// # Errors
    /// On database errors.
    pub async fn enabled(db: &DatabaseConnection) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(cron_jobs::Column::Enabled.eq(true))
            .all(db)
            .await?)
    }

    /// # Errors
    /// `EntityNotFound` when no job has this id.
    pub async fn find_by_id(db: &DatabaseConnection, id: i64) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// # Errors
    /// `BadRequest` with a message code when the params are invalid.
    pub async fn create(db: &DatabaseConnection, app_id: i64, p: CronParams) -> Result<Self> {
        let p = check(p)?;
        Ok(ActiveModel {
            app_id: ActiveValue::set(app_id),
            title: ActiveValue::set(p.title),
            path: ActiveValue::set(p.path),
            schedule: ActiveValue::set(p.schedule),
            timezone: ActiveValue::set(p.timezone),
            enabled: ActiveValue::set(p.enabled),
            ..Default::default()
        }
        .insert(db)
        .await?)
    }

    /// # Errors
    /// `BadRequest` with a message code when the params are invalid.
    pub async fn update(self, db: &DatabaseConnection, p: CronParams) -> Result<Self> {
        let p = check(p)?;
        let mut am = self.into_active_model();
        am.title = ActiveValue::set(p.title);
        am.path = ActiveValue::set(p.path);
        am.schedule = ActiveValue::set(p.schedule);
        am.timezone = ActiveValue::set(p.timezone);
        am.enabled = ActiveValue::set(p.enabled);
        Ok(am.update(db).await?)
    }

    /// # Errors
    /// On database errors.
    pub async fn remove(self, db: &DatabaseConnection) -> ModelResult<()> {
        self.into_active_model().delete(db).await?;
        Ok(())
    }

    /// The saved schedule. Saves are checked, so this fails only on a row
    /// written outside the panel.
    ///
    /// # Errors
    /// The message code of what is wrong.
    pub fn when(&self) -> std::result::Result<When, String> {
        When::parse(&self.schedule, &self.timezone)
    }

    /// Newest first.
    ///
    /// # Errors
    /// On database errors.
    pub async fn runs(
        &self,
        db: &DatabaseConnection,
        n: u64,
    ) -> ModelResult<Vec<cron_runs::Model>> {
        Ok(cron_runs::Entity::find()
            .filter(cron_runs::Column::CronJobId.eq(self.id))
            .order_by_desc(cron_runs::Column::Id)
            .limit(n)
            .all(db)
            .await?)
    }

    /// Calls the path on the app's port, saves the run and drops the
    /// oldest past `KEEP`.
    ///
    /// # Errors
    /// On database errors. A failed call is a saved run, not an error.
    pub async fn run(
        &self,
        db: &DatabaseConnection,
        trigger: Trigger,
    ) -> ModelResult<cron_runs::Model> {
        let start = Instant::now();
        let (status, ok, body) = match self.target(db).await {
            None => (
                None,
                false,
                "no port: set one in the domain tab".to_string(),
            ),
            Some(base) => {
                let res = reqwest::Client::new()
                    .get(format!("http://{base}{}", self.path))
                    .timeout(TIMEOUT)
                    .send()
                    .await;
                match res {
                    Ok(r) => {
                        let status = r.status();
                        let bytes = r.bytes().await.unwrap_or_default();
                        let body =
                            String::from_utf8_lossy(&bytes[..bytes.len().min(BODY)]).into_owned();
                        (Some(i64::from(status.as_u16())), status.is_success(), body)
                    }
                    Err(e) => (None, false, e.without_url().to_string()),
                }
            }
        };
        let ms = i64::try_from(start.elapsed().as_millis()).unwrap_or(i64::MAX);
        tracing::info!(job = self.id, ?status, ms, "cron run");
        let run = cron_runs::ActiveModel {
            cron_job_id: ActiveValue::set(self.id),
            status: ActiveValue::set(status),
            ok: ActiveValue::set(ok),
            ms: ActiveValue::set(ms),
            body: ActiveValue::set(body),
            trigger: ActiveValue::set(
                match trigger {
                    Trigger::Schedule => "schedule",
                    Trigger::Manual => "manual",
                }
                .into(),
            ),
            ..Default::default()
        }
        .insert(db)
        .await?;
        let old: Vec<i64> = cron_runs::Entity::find()
            .filter(cron_runs::Column::CronJobId.eq(self.id))
            .order_by_desc(cron_runs::Column::Id)
            .all(db)
            .await?
            .into_iter()
            .skip(KEEP)
            .map(|r| r.id)
            .collect();
        if !old.is_empty() {
            cron_runs::Entity::delete_many()
                .filter(cron_runs::Column::Id.is_in(old))
                .exec(db)
                .await?;
        }
        Ok(run)
    }

    /// `127.0.0.1:<port>` of the job's app: its domain port, else the first
    /// port a container publishes.
    ///
    /// # Errors
    /// On database errors.
    pub async fn target(&self, db: &DatabaseConnection) -> Option<String> {
        let app = apps::Entity::find_by_id(self.app_id).one(db).await.ok()??;
        target(&app).await
    }
}

/// `127.0.0.1:<port>` where an app's jobs are called.
pub async fn target(app: &apps::Model) -> Option<String> {
    let port = match app.port {
        Some(p) => u16::try_from(p).ok(),
        None => runtime::services(&app.slug)
            .await
            .iter()
            .find_map(|c| c.port),
    };
    port.map(|p| format!("127.0.0.1:{p}"))
}

/// Trims the params and checks them once, at the door.
fn check(p: CronParams) -> Result<CronParams> {
    let bad = |code: &str| Error::BadRequest(code.into());
    let title = p.title.trim().to_string();
    let path = p.path.trim().to_string();
    let schedule = p.schedule.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() || title.len() > 200 {
        return Err(bad("cron.need_title"));
    }
    // A path, never a host: the call stays on 127.0.0.1.
    if !path.starts_with('/') || path.len() > 2000 || path.chars().any(char::is_whitespace) {
        return Err(bad("cron.bad_path"));
    }
    When::parse(&schedule, &p.timezone).map_err(Error::BadRequest)?;
    Ok(CronParams {
        title,
        path,
        schedule,
        ..p
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cron_uses_local_time_across_dst() -> std::result::Result<(), String> {
        let when = When::parse("0 9 * * *", "America/Toronto")?;
        for (utc, due) in [
            ("2026-03-07T14:00:00Z", true),
            ("2026-03-08T13:00:00Z", true),
            ("2026-03-08T14:00:00Z", false),
            ("2026-11-01T14:00:00Z", true),
        ] {
            let minute = utc.parse::<DateTime<Utc>>().map_err(|e| e.to_string())?;
            assert_eq!(when.due(minute), due);
        }
        assert!(When::parse("0 9 * * *", "Invalid/Zone").is_err());
        Ok(())
    }

    #[test]
    fn cron_preview_keeps_rfc3339_offset() -> std::result::Result<(), String> {
        let next = When::parse("0 9 * * *", "Asia/Kathmandu")?.next(2);
        assert_eq!(next.len(), 2);
        assert!(next
            .iter()
            .all(|t| t.ends_with("T09:00:00+05:45") && DateTime::parse_from_rfc3339(t).is_ok()));
        Ok(())
    }
}
