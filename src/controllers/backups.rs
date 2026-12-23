use axum::http::{header, StatusCode};
use loco_rs::prelude::*;

use crate::{
    data::settings::Settings,
    dtos::backups::{BackupRun, Backups, BackupsPatch, Target},
    models::{backup_runs, backups as model, users},
};

type Signed = CurrentUser<users::Model>;

async fn view(db: &DatabaseConnection, m: model::Model) -> Result<Backups> {
    let mut targets = Vec::new();
    for (key, engine) in model::Model::targets(db).await? {
        let last = match backup_runs::Model::latest(db, &key).await? {
            Some(r) => Some(BackupRun {
                shrunk_from: r.shrunk_from(db).await?,
                ok: r.ok,
                bytes: r.bytes,
                at: r.created_at.to_rfc3339(),
                body: r.body,
            }),
            None => None,
        };
        let tested = backup_runs::Model::last_test(db, &key)
            .await?
            .filter(|r| r.tested == Some(true))
            .map(|r| r.created_at.to_rfc3339());
        targets.push(Target {
            on: m.on(&key),
            key,
            engine,
            last,
            tested,
        });
    }
    let next = m
        .store()
        .ok()
        .and(m.when().ok())
        .and_then(|w| w.next(1).pop());
    Ok(Backups {
        secret_hint: m.secret_key.as_deref().map(|s| {
            s.chars()
                .skip(s.chars().count().saturating_sub(4))
                .collect()
        }),
        endpoint: m.endpoint.unwrap_or_default(),
        bucket: m.bucket.unwrap_or_default(),
        access_key: m.access_key.unwrap_or_default(),
        at: m.at,
        tz: m.tz,
        keep: m.keep,
        next,
        running: model::running(),
        targets,
    })
}

#[debug_handler]
async fn show(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    format::json(view(&ctx.db, model::Model::current(&ctx.db).await?).await?)
}

#[debug_handler]
async fn update(
    _: Signed,
    State(ctx): State<AppContext>,
    Json(patch): Json<BackupsPatch>,
) -> Result<Response> {
    let m = model::Model::save(&ctx.db, patch).await?;
    // Made now, so the panel can offer it before the first run.
    model::ensure_identity(&Settings::from_ctx(&ctx)?)?;
    format::json(view(&ctx.db, m).await?)
}

/// Tries the fields on the form, saved or not.
#[debug_handler]
async fn test(
    _: Signed,
    State(ctx): State<AppContext>,
    Json(patch): Json<BackupsPatch>,
) -> Result<Response> {
    model::Model::current(&ctx.db)
        .await?
        .apply(patch)?
        .test()
        .await
        .map_err(Error::BadRequest)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[debug_handler]
async fn run(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    let settings = Settings::from_ctx(&ctx)?;
    tokio::spawn(async move {
        if let Err(e) = model::Model::run_all(&ctx.db, &settings, "manual").await {
            tracing::error!(error = %e, "backup run stopped");
        }
    });
    Ok(StatusCode::ACCEPTED.into_response())
}

#[debug_handler]
async fn key(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    let settings = Settings::from_ctx(&ctx)?;
    model::identity(&settings)?;
    let body = std::fs::read_to_string(model::key_path(&settings))?;
    Ok((
        [
            (header::CONTENT_TYPE, "text/plain"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"tatu-backup.key\"",
            ),
        ],
        body,
    )
        .into_response())
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/backups")
        .add("/", get(show))
        .add("/", put(update))
        .add("/test", post(test))
        .add("/run", post(run))
        .add("/key", get(key))
}
