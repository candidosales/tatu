pub use super::_entities::cron_runs::{ActiveModel, Entity, Model};

#[async_trait::async_trait]
impl sea_orm::ActiveModelBehavior for ActiveModel {}
