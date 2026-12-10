use loco_rs::schema::*;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        // One row: the GitLab OAuth application the user created and its tokens.
        create_table(
            m,
            "gitlabs",
            &[
                ("id", ColType::PkAuto),
                ("base_url", ColType::String),
                ("client_id", ColType::String),
                ("secret", ColType::String),
                ("redirect_uri", ColType::String),
                ("state", ColType::StringNull),
                ("access_token", ColType::StringNull),
                ("refresh_token", ColType::StringNull),
                ("expires_at", ColType::TimestampWithTimeZoneNull),
                ("username", ColType::StringNull),
            ],
            &[],
        )
        .await?;
        // `group/project` when the app clones through the GitLab connection.
        add_column(m, "apps", "gitlab_repo", ColType::StringNull).await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        remove_column(m, "apps", "gitlab_repo").await?;
        drop_table(m, "gitlabs").await
    }
}
