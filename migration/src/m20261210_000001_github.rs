use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        // One row: the GitHub App Tatu created through the manifest flow.
        create_table(
            m,
            "githubs",
            &[
                ("id", ColType::PkAuto),
                ("app_id", ColType::BigInteger),
                ("slug", ColType::String),
                ("pem", ColType::Text),
                ("webhook_secret", ColType::String),
                ("installation_id", ColType::BigIntegerNull),
            ],
            &[],
        )
        .await?;
        // `owner/name` when the app clones through the GitHub App instead of a deploy key.
        add_column(m, "apps", "github_repo", ColType::StringNull).await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        remove_column(m, "apps", "github_repo").await?;
        drop_table(m, "githubs").await
    }
}
