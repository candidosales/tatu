//! Calls each enabled job's path when its crontab matches the minute.
use std::time::Duration;

use chrono::{DurationRound, TimeDelta, Utc};
use loco_rs::prelude::*;

use crate::models::cron_jobs::{self, Trigger};

pub fn start(ctx: &AppContext) {
    let db = ctx.db.clone();
    tokio::spawn(async move {
        loop {
            let now = Utc::now();
            let minute =
                now.duration_trunc(TimeDelta::minutes(1)).unwrap_or(now) + TimeDelta::minutes(1);
            tokio::time::sleep((minute - now).to_std().unwrap_or(Duration::ZERO)).await;
            // ponytail: minutes missed while tatu restarts are skipped, and a
            // run still going when its next minute comes starts a second one.
            for job in cron_jobs::Model::enabled(&db).await.unwrap_or_default() {
                if !job.when().is_ok_and(|w| w.due(minute)) {
                    continue;
                }
                let db = db.clone();
                tokio::spawn(async move {
                    if let Err(e) = job.run(&db, Trigger::Schedule).await {
                        tracing::error!(job = job.id, error = %e, "cron run not saved");
                    }
                });
            }
        }
    });
}
