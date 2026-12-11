use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        // One row: the alert settings saved from the panel. Without it the
        // `alerts:` block from the config applies.
        create_table(
            m,
            "alerts",
            &[
                ("id", ColType::PkAuto),
                ("recipient", ColType::StringNull),
                ("sender", ColType::StringNull),
                ("provider", ColType::String),
                ("api_key", ColType::StringNull),
                ("cloudflare_account", ColType::StringNull),
                ("cpu_pct", ColType::Integer),
                ("mem_pct", ColType::Integer),
                // Comma-separated rules that send no mail, like `ports,cpu`.
                ("off", ColType::String),
            ],
            &[],
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        drop_table(m, "alerts").await
    }
}
