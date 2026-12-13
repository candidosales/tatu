use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        // A GET to one of an app's paths on a crontab schedule.
        create_table(
            m,
            "cron_jobs",
            &[
                ("id", ColType::PkAuto),
                ("title", ColType::String),
                // Called on 127.0.0.1 at the app's port, like `/scrape?x=1`.
                ("path", ColType::String),
                // Five-field crontab, read in `timezone` (IANA name).
                ("schedule", ColType::String),
                ("timezone", ColType::String),
                ("enabled", ColType::Boolean),
            ],
            &[("app", "")],
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        drop_table(m, "cron_jobs").await
    }
}
