use loco_rs::prelude::*;

pub use super::_entities::github::{self, ActiveModel, Entity, Model};

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}

impl Model {
    /// The GitHub App, once created.
    ///
    /// # Errors
    /// On database errors.
    pub async fn current(db: &DatabaseConnection) -> ModelResult<Option<Self>> {
        Ok(Entity::find().one(db).await?)
    }

    /// Replaces any earlier app: Tatu talks to one GitHub App.
    ///
    /// # Errors
    /// On database errors.
    pub async fn replace(
        db: &DatabaseConnection,
        app_id: i64,
        slug: String,
        pem: String,
        webhook_secret: String,
    ) -> ModelResult<Self> {
        Entity::delete_many().exec(db).await?;
        Ok(ActiveModel {
            app_id: ActiveValue::set(app_id),
            slug: ActiveValue::set(slug),
            pem: ActiveValue::set(pem),
            webhook_secret: ActiveValue::set(webhook_secret),
            ..Default::default()
        }
        .insert(db)
        .await?)
    }

    /// # Errors
    /// On database errors.
    pub async fn installed(
        self,
        db: &DatabaseConnection,
        installation_id: i64,
    ) -> ModelResult<Self> {
        let mut am = self.into_active_model();
        am.installation_id = ActiveValue::set(Some(installation_id));
        Ok(am.update(db).await?)
    }
}
