use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        // One call of a cron job. Only the newest few per job are kept.
        create_table(
            m,
            "cron_runs",
            &[
                ("id", ColType::PkAuto),
                // HTTP status; empty when the request never got an answer.
                ("status", ColType::BigIntegerNull),
                ("ok", ColType::Boolean),
                ("ms", ColType::BigInteger),
                // The start of the response, or the error when there was none.
                ("body", ColType::Text),
                // `schedule` or `manual`.
                ("trigger", ColType::String),
            ],
            &[("cron_job", "")],
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        drop_table(m, "cron_runs").await
    }
}
