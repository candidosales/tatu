use loco_rs::prelude::*;

pub use super::_entities::gitlab::{self, ActiveModel, Entity, Model};

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}

/// What GitLab's `/oauth/token` hands back.
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

impl Model {
    /// The GitLab application, connected or still waiting for the user to authorize it.
    ///
    /// # Errors
    /// On database errors.
    pub async fn current(db: &DatabaseConnection) -> ModelResult<Option<Self>> {
        Ok(Entity::find().one(db).await?)
    }

    /// Replaces any earlier connection: Tatu talks to one GitLab.
    ///
    /// # Errors
    /// On database errors.
    pub async fn replace(
        db: &DatabaseConnection,
        base_url: String,
        client_id: String,
        secret: String,
        redirect_uri: String,
        state: String,
    ) -> ModelResult<Self> {
        Entity::delete_many().exec(db).await?;
        Ok(ActiveModel {
            base_url: ActiveValue::set(base_url),
            client_id: ActiveValue::set(client_id),
            secret: ActiveValue::set(secret),
            redirect_uri: ActiveValue::set(redirect_uri),
            state: ActiveValue::set(Some(state)),
            ..Default::default()
        }
        .insert(db)
        .await?)
    }

    /// Stores fresh tokens. GitLab rotates the refresh token on every use,
    /// so the old one is dead once this runs.
    ///
    /// # Errors
    /// On database errors.
    pub async fn save_tokens(
        self,
        db: &DatabaseConnection,
        t: Tokens,
        username: Option<String>,
    ) -> ModelResult<Self> {
        let mut am = self.into_active_model();
        am.state = ActiveValue::set(None);
        am.access_token = ActiveValue::set(Some(t.access));
        am.refresh_token = ActiveValue::set(Some(t.refresh));
        am.expires_at = ActiveValue::set(Some(t.expires_at.into()));
        if username.is_some() {
            am.username = ActiveValue::set(username);
        }
        Ok(am.update(db).await?)
    }

    /// # Errors
    /// On database errors.
    pub async fn disconnect(db: &DatabaseConnection) -> ModelResult<()> {
        Entity::delete_many().exec(db).await?;
        Ok(())
    }
}
