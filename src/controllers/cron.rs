use axum::http::StatusCode;
use loco_rs::prelude::*;

use crate::{
    dtos::cron::{CronJob, CronJobs, CronParams, CronPreview, RECENT},
    models::{
        apps,
        cron_jobs::{self, Trigger, When},
        users,
    },
};

type Signed = CurrentUser<users::Model>;

#[debug_handler]
async fn list(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let mut jobs = Vec::new();
    for job in cron_jobs::Model::for_app(&ctx.db, app.id).await? {
        let runs = job.runs(&ctx.db, RECENT).await?;
        jobs.push(CronJob::new(job, runs));
    }
    format::json(CronJobs {
        target: cron_jobs::target(&app).await,
        jobs,
    })
}

#[debug_handler]
async fn create(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
    Json(params): Json<CronParams>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let job = cron_jobs::Model::create(&ctx.db, app.id, params).await?;
    format::render()
        .status(StatusCode::CREATED)
        .json(CronJob::new(job, vec![]))
}

#[debug_handler]
async fn update(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
    Json(params): Json<CronParams>,
) -> Result<Response> {
    let job = cron_jobs::Model::find_by_id(&ctx.db, id).await?;
    let job = job.update(&ctx.db, params).await?;
    let runs = job.runs(&ctx.db, RECENT).await?;
    format::json(CronJob::new(job, runs))
}

#[debug_handler]
async fn remove(_: Signed, State(ctx): State<AppContext>, Path(id): Path<i64>) -> Result<Response> {
    cron_jobs::Model::find_by_id(&ctx.db, id)
        .await?
        .remove(&ctx.db)
        .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Starts a run and answers at once; the run shows in the list when done.
#[debug_handler]
async fn run(_: Signed, State(ctx): State<AppContext>, Path(id): Path<i64>) -> Result<Response> {
    let job = cron_jobs::Model::find_by_id(&ctx.db, id).await?;
    tokio::spawn(async move {
        if let Err(e) = job.run(&ctx.db, Trigger::Manual).await {
            tracing::error!(job = job.id, error = %e, "cron run not saved");
        }
    });
    Ok(StatusCode::ACCEPTED.into_response())
}

#[derive(serde::Deserialize)]
struct PreviewQuery {
    schedule: String,
    timezone: String,
}

#[debug_handler]
async fn preview(
    _: Signed,
    State(_ctx): State<AppContext>,
    Query(q): Query<PreviewQuery>,
) -> Result<Response> {
    let when = When::parse(&q.schedule, &q.timezone).map_err(Error::BadRequest)?;
    format::json(CronPreview { next: when.next(3) })
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/apps/{slug}/cron", get(list))
        .add("/apps/{slug}/cron", post(create))
        .add("/cron/preview", get(preview))
        .add("/cron/{id}", put(update))
        .add("/cron/{id}", delete(remove))
        .add("/cron/{id}/run", post(run))
}
