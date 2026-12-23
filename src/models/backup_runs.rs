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
    /// The target's newest run that is not still going. While the last copy
    /// tested did not load, that run: newer copies prove nothing until one does.
    ///
    /// # Errors
    /// On database errors.
    pub async fn latest(db: &DatabaseConnection, target: &str) -> ModelResult<Option<Self>> {
        let newest = Entity::find()
            .filter(backup_runs::Column::Target.eq(target))
            .apply_if(super::backups::running().then_some(INTERRUPTED), |q, v| {
                q.filter(backup_runs::Column::Body.ne(v))
            })
            .order_by_desc(backup_runs::Column::Id)
            .one(db)
            .await?;
        if newest.as_ref().is_some_and(|r| r.ok) {
            let test = Self::last_test(db, target).await?;
            if let Some(failed) = test.filter(|r| r.tested == Some(false)) {
                return Ok(Some(failed));
            }
        }
        Ok(newest)
    }

    /// The target's newest run whose copy was loaded to test it.
    ///
    /// # Errors
    /// On database errors.
    pub async fn last_test(db: &DatabaseConnection, target: &str) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(backup_runs::Column::Target.eq(target))
            .filter(backup_runs::Column::Tested.is_not_null())
            .order_by_desc(backup_runs::Column::Id)
            .one(db)
            .await?)
    }

    /// The size of the good copy before this one, when this one is under half of it.
    ///
    /// # Errors
    /// On database errors.
    pub async fn shrunk_from(&self, db: &DatabaseConnection) -> ModelResult<Option<i64>> {
        if !self.ok {
            return Ok(None);
        }
        Ok(Entity::find()
            .filter(backup_runs::Column::Target.eq(&self.target))
            .filter(backup_runs::Column::Ok.eq(true))
            .filter(backup_runs::Column::Id.lt(self.id))
            .order_by_desc(backup_runs::Column::Id)
            .one(db)
            .await?
            .map(|r| r.bytes)
            .filter(|before| self.bytes < before / 2))
    }

    /// Saves how loading the copy went. A copy that does not load is a failed backup.
    ///
    /// # Errors
    /// On database errors.
    pub async fn test(self, db: &DatabaseConnection, error: Option<String>) -> ModelResult<Self> {
        let mut run = self.into_active_model();
        run.tested = ActiveValue::set(Some(error.is_none()));
        if let Some(e) = error {
            run.ok = ActiveValue::set(false);
            run.body = ActiveValue::set(format!("restore test: {e}"));
        }
        Ok(run.update(db).await?)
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
