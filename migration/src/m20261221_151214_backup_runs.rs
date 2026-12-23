use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        // One backup of one target. Only the newest few per target are kept.
        create_table(
            m,
            "backup_runs",
            &[
                ("id", ColType::PkAuto),
                // An app slug, or `_panel` for tatu.sqlite.
                ("target", ColType::String),
                ("ok", ColType::Boolean),
                ("bytes", ColType::BigInteger),
                ("ms", ColType::BigInteger),
                // The object key when `ok`, else the error.
                ("body", ColType::Text),
                // `schedule` or `manual`.
                ("trigger", ColType::String),
            ],
            &[],
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        drop_table(m, "backup_runs").await
    }
}
