use loco_rs::prelude::*;

use crate::{
    data::{caddy, settings::Settings},
    models::apps,
};

pub struct CaddySync;

#[async_trait]
impl Task for CaddySync {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "caddy:sync".to_string(),
            detail: "Write the Caddyfile from the apps table and reload Caddy.\nUsage:\ncargo loco task caddy:sync".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, _vars: &task::Vars) -> Result<()> {
        let settings = Settings::from_ctx(ctx)?;
        let all = apps::Model::all(&ctx.db).await?;
        caddy::apply(&settings, &caddy::render(ctx, &settings, &all)).await?;
        println!("{}", settings.caddyfile.display());
        Ok(())
    }
}
