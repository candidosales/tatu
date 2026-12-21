use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        // The one row of backup settings the panel saves. The age identity
        // lives in `<keys_dir>/_backup.age`, not here, so a copy of the
        // panel database cannot open the backups.
        create_table(
            m,
            "backups",
            &[
                ("id", ColType::PkAuto),
                ("endpoint", ColType::StringNull),
                ("bucket", ColType::StringNull),
                ("access_key", ColType::StringNull),
                ("secret_key", ColType::StringNull),
                // `HH:MM` in `tz`.
                ("at", ColType::String),
                ("tz", ColType::String),
                ("keep", ColType::BigInteger),
                // Comma-separated targets left out: app slugs, `_panel`.
                ("off", ColType::Text),
            ],
            &[],
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        drop_table(m, "backups").await
    }
}
