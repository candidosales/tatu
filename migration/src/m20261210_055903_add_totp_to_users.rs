use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        add_column(m, "users", "totp_secret", ColType::StringNull).await?;
        add_column(m, "users", "totp_last_step", ColType::BigIntegerNull).await?;
        Ok(())
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        remove_column(m, "users", "totp_secret").await?;
        remove_column(m, "users", "totp_last_step").await?;
        Ok(())
    }
}
