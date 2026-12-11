use loco_rs::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    data::{alerts, settings::Settings},
    models::{apps, deployments},
};

pub struct DeployWorker {
    pub ctx: AppContext,
}

#[derive(Deserialize, Debug, Serialize)]
pub struct DeployWorkerArgs {
    pub deployment_id: i64,
}

#[async_trait]
impl BackgroundWorker<DeployWorkerArgs> for DeployWorker {
    fn build(ctx: &AppContext) -> Self {
        Self { ctx: ctx.clone() }
    }

    async fn perform(&self, args: DeployWorkerArgs) -> Result<()> {
        let settings = Settings::from_ctx(&self.ctx)?;
        let d = deployments::Model::run(&self.ctx.db, &settings, args.deployment_id).await?;
        tracing::info!(deployment_id = d.id, status = d.status, "deploy finished");
        if d.status == deployments::FAILED {
            let app = apps::Model::find_by_id(&self.ctx.db, d.app_id).await?;
            let text = format!(
                "deployment {} failed\nlog: {}",
                d.id,
                settings.log_file(d.id).display()
            );
            alerts::deploy_failed(&self.ctx.db, &settings, &app.slug, &text).await;
        }
        Ok(())
    }
}

impl DeployWorker {
    /// Record a queued deployment and hand it to the worker.
    ///
    /// # Errors
    /// On database or queue errors.
    pub async fn enqueue(
        ctx: &AppContext,
        app_id: i64,
        trigger: &str,
    ) -> Result<deployments::Model> {
        let d = deployments::Model::enqueue(&ctx.db, app_id, trigger).await?;
        Self::perform_later(
            ctx,
            DeployWorkerArgs {
                deployment_id: d.id,
            },
        )
        .await?;
        Ok(d)
    }
}
