use loco_rs::prelude::*;

use crate::models::apps;

pub struct AppCreate;

#[async_trait]
impl Task for AppCreate {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "app:create".to_string(),
            detail: "Create an app and print its webhook secret once.\nUsage:\ncargo loco task app:create slug:robotnews repo:git@github.com:me/robotnews.git branch:main".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, vars: &task::Vars) -> Result<()> {
        let arg = |k: &str| {
            vars.cli_arg(k)
                .map(ToOwned::to_owned)
                .map_err(|_| Error::string(&format!("{k} is mandatory")))
        };
        let params = apps::CreateParams {
            slug: arg("slug")?,
            repo_url: arg("repo")?,
            branch: arg("branch")?,
        };
        let app = apps::Model::create(&ctx.db, &params).await?;
        println!("webhook: POST /hooks/{}", app.slug);
        println!("secret: {}", app.webhook_secret);
        Ok(())
    }
}
