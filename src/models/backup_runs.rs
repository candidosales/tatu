use loco_rs::prelude::*;
use sea_orm::QueryTrait;

pub use super::_entities::backup_runs::{self, ActiveModel, Entity, Model};

/// Runs kept per target.
const KEEP: u64 = 20;
/// What a started run says until it ends, and for good if tatu dies first.
const INTERRUPTED: &str = "interrupted: tatu stopped during the run";

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}

impl Model {
    /// The target's newest run that is not still going.
    ///
    /// # Errors
    /// On database errors.
    pub async fn latest(db: &DatabaseConnection, target: &str) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(backup_runs::Column::Target.eq(target))
            .apply_if(super::backups::running().then_some(INTERRUPTED), |q, v| {
                q.filter(backup_runs::Column::Body.ne(v))
            })
            .order_by_desc(backup_runs::Column::Id)
            .one(db)
            .await?)
    }

    /// Saves a run as started and drops the target's runs past the newest `KEEP`.
    ///
    /// # Errors
    /// On database errors.
    pub async fn start(db: &DatabaseConnection, target: &str, trigger: &str) -> ModelResult<Self> {
        let run = ActiveModel {
            target: ActiveValue::set(target.into()),
            ok: ActiveValue::set(false),
            bytes: ActiveValue::set(0),
            ms: ActiveValue::set(0),
            body: ActiveValue::set(INTERRUPTED.into()),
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

    /// Saves how the run ended.
    ///
    /// # Errors
    /// On database errors.
    pub async fn finish(
        self,
        db: &DatabaseConnection,
        ms: i64,
        out: std::result::Result<(String, i64), String>,
    ) -> ModelResult<Self> {
        let (ok, body, bytes) = match out {
            Ok((key, bytes)) => (true, key, bytes),
            Err(e) => (false, e, 0),
        };
        let mut run = self.into_active_model();
        run.ok = ActiveValue::set(ok);
        run.body = ActiveValue::set(body);
        run.bytes = ActiveValue::set(bytes);
        run.ms = ActiveValue::set(ms);
        Ok(run.update(db).await?)
    }
}
