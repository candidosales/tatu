//! MCP server at `/mcp` (streamable HTTP, stateless, JSON responses) for coding agents.
//! Lives in the server process so a deploy shares `DEPLOY_LOCK` with webhook deploys.
//! Auth: `Authorization: Bearer <users.api_key>`. No tool reads or writes `.env`.
#![allow(clippy::unused_async_trait_impl)] // in rmcp's generated `ServerHandler`
use axum::{
    extract::Request,
    http::{header::AUTHORIZATION, StatusCode},
    middleware::{self, Next},
    routing::any_service,
};
use futures_util::StreamExt;
use loco_rs::prelude::*;
use rmcp::{
    handler::server::wrapper::Parameters,
    schemars::{self, JsonSchema},
    tool, tool_router,
    transport::streamable_http_server::{
        session::never::NeverSessionManager, StreamableHttpServerConfig, StreamableHttpService,
    },
};
use serde::Deserialize;
use std::sync::Arc;

use crate::{
    data::{runtime, settings::Settings},
    dtos::{
        apps::{App, Deployment, Service},
        cron::{CronJob, CronRun, RECENT},
    },
    models::{apps, cron_jobs, deployments, users},
};

/// Bytes of a deployment log returned: the end, where failures show.
const LOG_TAIL: usize = 32 * 1024;

#[derive(Clone)]
struct Tatu {
    ctx: AppContext,
}

#[derive(Deserialize, JsonSchema)]
struct Slug {
    /// App slug, as in `list_apps`.
    slug: String,
}

#[derive(Deserialize, JsonSchema)]
struct DeploymentId {
    /// Deployment id, from `deploy` or `app_status`.
    id: i64,
}

#[derive(Deserialize, JsonSchema)]
struct CronJobId {
    /// Job id, from `list_cron_jobs`.
    id: i64,
}

#[derive(Deserialize, JsonSchema)]
struct ContainerLogs {
    /// App slug, as in `list_apps`.
    slug: String,
    /// Lines from the end of each service's output (default 200).
    tail: Option<u32>,
}

type Out = std::result::Result<String, String>;

fn json<T: serde::Serialize>(v: &T) -> Out {
    serde_json::to_string_pretty(v).map_err(|e| e.to_string())
}

#[tool_router(server_handler)]
impl Tatu {
    #[tool(description = "Apps on this server with their latest deployment.")]
    async fn list_apps(&self) -> Out {
        let settings = Settings::from_ctx(&self.ctx).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for app in apps::Model::all(&self.ctx.db)
            .await
            .map_err(|e| e.to_string())?
        {
            let recent = deployments::Model::recent_for_app(&self.ctx.db, app.id, 1)
                .await
                .map_err(|e| e.to_string())?;
            out.push(App::for_agent(&settings, app, recent));
        }
        json(&out)
    }

    #[tool(description = "One app: settings, last 10 deployments and its services.")]
    async fn app_status(&self, Parameters(Slug { slug }): Parameters<Slug>) -> Out {
        let settings = Settings::from_ctx(&self.ctx).map_err(|e| e.to_string())?;
        let app = apps::Model::find_by_slug(&self.ctx.db, &slug)
            .await
            .map_err(|_| format!("no app named {slug}"))?;
        let recent = deployments::Model::recent_for_app(&self.ctx.db, app.id, 10)
            .await
            .map_err(|e| e.to_string())?;
        let services: Vec<Service> = runtime::services(&slug)
            .await
            .into_iter()
            .map(Service::from)
            .collect();
        Ok(format!(
            "{}\n\n{}",
            json(&App::for_agent(&settings, app, recent))?,
            json(&services)?
        ))
    }

    #[tool(
        description = "Pull the app's branch and rebuild it. Returns the deployment; follow it with `deployment_log`."
    )]
    async fn deploy(&self, Parameters(Slug { slug }): Parameters<Slug>) -> Out {
        let app = apps::Model::find_by_slug(&self.ctx.db, &slug)
            .await
            .map_err(|_| format!("no app named {slug}"))?;
        let d = deployments::Model::start(&self.ctx, app.id, deployments::Trigger::Mcp)
            .await
            .map_err(|e| e.to_string())?;
        json(&Deployment::from(d))
    }

    #[tool(description = "A deployment's status and the end of its build log.")]
    async fn deployment_log(
        &self,
        Parameters(DeploymentId { id }): Parameters<DeploymentId>,
    ) -> Out {
        let d = deployments::Model::find_by_id(&self.ctx.db, id)
            .await
            .map_err(|_| format!("no deployment {id}"))?;
        let path = Settings::from_ctx(&self.ctx)
            .map_err(|e| e.to_string())?
            .log_file(id);
        let log = tokio::fs::read(path).await.unwrap_or_default();
        let log = String::from_utf8_lossy(&log[log.len().saturating_sub(LOG_TAIL)..]);
        Ok(format!("{}\n\n{log}", json(&Deployment::from(d))?))
    }

    #[tool(description = "Recent output of the app's running containers.")]
    async fn container_logs(&self, Parameters(p): Parameters<ContainerLogs>) -> Out {
        apps::Model::find_by_slug(&self.ctx.db, &p.slug)
            .await
            .map_err(|_| format!("no app named {}", p.slug))?;
        let lines: Vec<String> = runtime::logs(&p.slug, None, p.tail.unwrap_or(200), false)
            .map_err(|e| e.to_string())?
            .collect()
            .await;
        Ok(lines.join("\n"))
    }

    #[tool(description = "The app's cron jobs with their next and last runs.")]
    async fn list_cron_jobs(&self, Parameters(Slug { slug }): Parameters<Slug>) -> Out {
        let app = apps::Model::find_by_slug(&self.ctx.db, &slug)
            .await
            .map_err(|_| format!("no app named {slug}"))?;
        let mut out = Vec::new();
        for job in cron_jobs::Model::for_app(&self.ctx.db, app.id)
            .await
            .map_err(|e| e.to_string())?
        {
            let runs = job
                .runs(&self.ctx.db, RECENT)
                .await
                .map_err(|e| e.to_string())?;
            out.push(CronJob::new(job, runs));
        }
        json(&out)
    }

    #[tool(
        description = "Run a cron job now. Returns the run, or a note if it takes over 30 s; it is saved either way."
    )]
    async fn run_cron_job(&self, Parameters(CronJobId { id }): Parameters<CronJobId>) -> Out {
        let job = cron_jobs::Model::find_by_id(&self.ctx.db, id)
            .await
            .map_err(|_| format!("no cron job {id}"))?;
        let db = self.ctx.db.clone();
        // Spawned, so a slow app keeps running and its run is saved after the reply.
        let run = tokio::spawn(async move { job.run(&db, cron_jobs::Trigger::Manual).await });
        match tokio::time::timeout(std::time::Duration::from_secs(30), run).await {
            Ok(done) => json(&CronRun::new(
                done.map_err(|e| e.to_string())?
                    .map_err(|e| e.to_string())?,
                true,
            )),
            Err(_) => Ok("still running after 30 s; see list_cron_jobs for the result".into()),
        }
    }
}

async fn bearer(State(ctx): State<AppContext>, req: Request, next: Next) -> Response {
    let key = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    match key {
        Some(key) if users::Model::find_by_api_key(&ctx.db, key).await.is_ok() => {
            next.run(req).await
        }
        _ => StatusCode::UNAUTHORIZED.into_response(),
    }
}

pub fn routes(ctx: &AppContext) -> Routes {
    let tatu = Tatu { ctx: ctx.clone() };
    let service = StreamableHttpService::new(
        move || Ok(tatu.clone()),
        Arc::new(NeverSessionManager::default()),
        StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_json_response(true),
    );
    Routes::new().add(
        "/mcp",
        any_service(service).layer(middleware::from_fn_with_state(ctx.clone(), bearer)),
    )
}
