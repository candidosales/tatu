use loco_rs::prelude::*;

use crate::{
    data::settings::Settings,
    models::{apps, deployments},
};

pub struct Deploy;

#[async_trait]
impl Task for Deploy {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "deploy".to_string(),
            detail: "Deploy an app now, in the foreground.\nUsage:\ncargo loco task deploy slug:robotnews".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, vars: &task::Vars) -> Result<()> {
        let slug = vars
            .cli_arg("slug")
            .map_err(|_| Error::string("slug is mandatory"))?;
        let app = apps::Model::find_by_slug(&ctx.db, slug).await?;
        // The server's DEPLOY_LOCK does not reach this process.
        if deployments::Model::active_for(&ctx.db, app.id).await? {
            return Err(Error::string(
                "a deploy is already queued or running for this app",
            ));
        }
        let d = deployments::Model::enqueue(&ctx.db, app.id, deployments::Trigger::Manual).await?;
        let d = deployments::Model::run(&ctx.db, &Settings::from_ctx(ctx)?, d.id).await?;
        println!(
            "deployment {} {} {}",
            d.id,
            d.status().as_str(),
            d.commit.unwrap_or_default()
        );
        Ok(())
    }
}
