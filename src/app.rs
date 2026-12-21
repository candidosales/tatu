use async_trait::async_trait;
use axum::Router as AxumRouter;
use loco_rs::{
    app::{AppContext, Hooks, Initializer},
    bgworker::{BackgroundWorker, Queue},
    boot::{create_app, BootResult, StartMode},
    config::Config,
    controller::AppRoutes,
    db::{self, truncate_table},
    environment::Environment,
    task::Tasks,
    Result,
};
use migration::Migrator;
use std::path::Path;

#[allow(unused_imports)]
use crate::{controllers, models::_entities::users, tasks, workers::deploy::DeployWorker};

pub struct App;
#[async_trait]
impl Hooks for App {
    fn app_name() -> &'static str {
        env!("CARGO_CRATE_NAME")
    }

    fn app_version() -> String {
        format!(
            "{} ({})",
            env!("CARGO_PKG_VERSION"),
            option_env!("BUILD_SHA")
                .or(option_env!("GITHUB_SHA"))
                .unwrap_or("dev")
        )
    }

    async fn boot(
        mode: StartMode,
        environment: &Environment,
        config: Config,
    ) -> Result<BootResult> {
        Box::pin(create_app::<Self, Migrator>(mode, environment, config)).await
    }

    async fn initializers(_ctx: &AppContext) -> Result<Vec<Box<dyn Initializer>>> {
        Ok(vec![])
    }

    /// Runs when the server starts, never for CLI tasks.
    async fn after_routes(router: AxumRouter, ctx: &AppContext) -> Result<AxumRouter> {
        let settings = crate::data::settings::Settings::from_ctx(ctx)?;
        crate::models::deployments::Model::fail_interrupted(&ctx.db, &settings).await?;
        Ok(router)
    }

    async fn before_run(ctx: &AppContext) -> Result<()> {
        crate::data::cron::start(ctx)?;
        crate::data::alerts::start(ctx)
    }

    fn routes(ctx: &AppContext) -> AppRoutes {
        AppRoutes::with_default_routes() // controller routes below
            .add_route(controllers::hooks::routes())
            .add_route(controllers::session::routes())
            .add_route(controllers::terminal::routes())
            .add_route(controllers::apps::routes())
            .add_route(controllers::cron::routes())
            .add_route(controllers::security::routes())
            .add_route(controllers::alerts::routes())
            .add_route(controllers::backups::routes())
            .add_route(controllers::github::routes())
            .add_route(controllers::gitlab::routes())
            .add_route(controllers::mcp::routes(ctx))
    }
    async fn connect_workers(ctx: &AppContext, queue: &Queue) -> Result<()> {
        queue.register(DeployWorker::build(ctx)).await?;
        Ok(())
    }

    #[allow(unused_variables)]
    fn register_tasks(tasks: &mut Tasks) {
        tasks.register(tasks::user_totp_reset::UserTotpReset);
        // tasks-inject (do not remove)
        tasks.register(tasks::user_create::UserCreate);
        tasks.register(tasks::user_delete::UserDelete);
        tasks.register(tasks::app_create::AppCreate);
        tasks.register(tasks::deploy::Deploy);
        tasks.register(tasks::caddy_sync::CaddySync);
        tasks.register(tasks::backup_restore::BackupRestore);
    }
    async fn truncate(ctx: &AppContext) -> Result<()> {
        truncate_table(&ctx.db, users::Entity).await?;
        Ok(())
    }
    async fn seed(ctx: &AppContext, base: &Path) -> Result<()> {
        db::seed::<users::ActiveModel>(&ctx.db, &base.join("users.yaml").display().to_string())
            .await?;
        Ok(())
    }
}
