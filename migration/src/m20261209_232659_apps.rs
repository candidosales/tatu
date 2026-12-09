use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        create_table(
            m,
            "apps",
            &[
                ("id", ColType::PkAuto),
                ("slug", ColType::StringUniq),
                ("repo_url", ColType::String),
                ("branch", ColType::String),
                ("domain", ColType::StringNull),
                ("port", ColType::BigIntegerNull),
                ("https", ColType::Boolean),
                ("webhook_secret", ColType::String),
            ],
            &[],
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        drop_table(m, "apps").await
    }
}
