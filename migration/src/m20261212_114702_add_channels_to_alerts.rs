use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        add_column(m, "alerts", "slack_url", ColType::StringNull).await?;
        add_column(m, "alerts", "webhook_url", ColType::StringNull).await?;
        add_column(m, "alerts", "webhook_secret", ColType::StringNull).await?;
        Ok(())
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        remove_column(m, "alerts", "slack_url").await?;
        remove_column(m, "alerts", "webhook_url").await?;
        remove_column(m, "alerts", "webhook_secret").await?;
        Ok(())
    }
}
