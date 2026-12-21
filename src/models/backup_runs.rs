use loco_rs::prelude::*;

pub use super::_entities::backup_runs::{self, ActiveModel, Entity, Model};

/// Runs kept per target.
const KEEP: u64 = 20;

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}

impl Model {
    /// The target's newest run.
    ///
    /// # Errors
    /// On database errors.
    pub async fn latest(db: &DatabaseConnection, target: &str) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(backup_runs::Column::Target.eq(target))
            .order_by_desc(backup_runs::Column::Id)
            .one(db)
            .await?)
    }

    /// Saves a run and drops the target's runs past the newest `KEEP`.
    ///
    /// # Errors
    /// On database errors.
    pub async fn record(
        db: &DatabaseConnection,
        target: &str,
        trigger: &str,
        ms: i64,
        out: std::result::Result<(String, i64), String>,
    ) -> ModelResult<Self> {
        let (ok, body, bytes) = match out {
            Ok((key, bytes)) => (true, key, bytes),
            Err(e) => (false, e, 0),
        };
        let run = ActiveModel {
            target: ActiveValue::set(target.into()),
            ok: ActiveValue::set(ok),
            bytes: ActiveValue::set(bytes),
            ms: ActiveValue::set(ms),
            body: ActiveValue::set(body),
            trigger: ActiveValue::set(trigger.into()),
            ..Default::default()
        }
        .insert(db)
        .await?;
        // SQLite takes no OFFSET without LIMIT: find the oldest kept run, drop what is older.
        if let Some(edge) = Entity::find()
            .filter(backup_runs::Column::Target.eq(target))
            .order_by_desc(backup_runs::Column::Id)
            .offset(KEEP - 1)
            .limit(1)
            .one(db)
            .await?
        {
            Entity::delete_many()
                .filter(backup_runs::Column::Target.eq(target))
                .filter(backup_runs::Column::Id.lt(edge.id))
                .exec(db)
                .await?;
        }
        Ok(run)
    }
}
