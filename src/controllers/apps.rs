use std::{convert::Infallible, io::Write, os::unix::fs::OpenOptionsExt, time::Duration};

use axum::{
    http::StatusCode,
    response::sse::{Event, KeepAlive, Sse},
};
use futures_util::StreamExt;
use loco_rs::prelude::*;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use crate::{
    data::{caddy, keys, runtime, server, settings::Settings},
    dtos::{
        apps::{App, Deployment, Template, Volume, VolumeMount},
        server::{CloneCheck, Key},
    },
    models::{apps, deployments, users},
};

const RECENT_DEPLOYMENTS: u64 = 10;

type Signed = CurrentUser<users::Model>;

#[debug_handler]
async fn list(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    let settings = Settings::from_ctx(&ctx)?;
    let mut out = Vec::new();
    for app in apps::Model::all(&ctx.db).await? {
        let recent =
            deployments::Model::recent_for_app(&ctx.db, app.id, RECENT_DEPLOYMENTS).await?;
        out.push(App::new(&settings, app, recent));
    }
    format::json(out)
}

#[debug_handler]
async fn templates(_: Signed, State(_ctx): State<AppContext>) -> Result<Response> {
    let list = crate::data::templates::list()?;
    format::json(
        list.into_iter()
            .map(|(id, m)| Template {
                id: id.to_string(),
                name: m.name,
                version: m.version,
            })
            .collect::<Vec<_>>(),
    )
}

#[debug_handler]
async fn create(
    _: Signed,
    State(ctx): State<AppContext>,
    Json(params): Json<apps::CreateParams>,
) -> Result<Response> {
    let app = apps::Model::create(&ctx, params).await?;
    format::render()
        .status(StatusCode::CREATED)
        .json(App::created(&Settings::from_ctx(&ctx)?, app))
}

#[debug_handler]
async fn key_show(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    format::json(Key {
        public_key: keys::public(&Settings::from_ctx(&ctx)?, &app.slug),
    })
}

/// Replaces the deploy key. The old one stops working once removed from GitHub.
#[debug_handler]
async fn key_create(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let key = keys::generate(&Settings::from_ctx(&ctx)?, &app.slug).await?;
    format::json(Key {
        public_key: Some(key),
    })
}

#[debug_handler]
async fn clone_check(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let settings = Settings::from_ctx(&ctx)?;
    let git_env = app.source().git_env(&ctx.db, &settings).await?;
    let (ok, message) = match keys::check_clone(&settings, &app, git_env).await {
        Ok(commit) => (true, commit),
        Err(e) => (false, e),
    };
    format::json(CloneCheck { ok, message })
}

/// Issues a new webhook secret, shown once. Pushes signed with the old one get 401.
#[debug_handler]
async fn secret_create(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let app = app.rotate_secret(&ctx.db).await?;
    format::json(serde_json::json!({ "webhook_secret": app.webhook_secret }))
}

/// The current webhook secret, fetched only when the user clicks to reveal it.
#[debug_handler]
async fn secret_show(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    format::json(serde_json::json!({ "webhook_secret": app.webhook_secret }))
}

#[derive(serde::Deserialize)]
struct LogsQuery {
    service: Option<String>,
}

/// Streams the app's container output, or one service's with `?service=`: the last 300 lines, then follows.
/// Each line reads `service-1  | <RFC 3339 time> <message>`.
#[debug_handler]
async fn app_logs(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
    Query(q): Query<LogsQuery>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let stream = runtime::logs(&app.slug, q.service.as_deref(), 300, true)?.map(|line| {
        Event::default()
            .json_data(line + "\n")
            .map_err(|e| Error::string(&e.to_string()))
    });
    Ok(Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response())
}

#[debug_handler]
async fn server_checks(_: Signed, State(_ctx): State<AppContext>) -> Result<Response> {
    format::json(server::run().await)
}

#[debug_handler]
async fn version(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    format::json(server::version(&ctx.cache).await)
}

#[debug_handler]
async fn deploy(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let d = deployments::Model::start(&ctx, app.id, deployments::Trigger::Manual).await?;
    format::render()
        .status(StatusCode::ACCEPTED)
        .json(Deployment::from(d))
}

#[debug_handler]
async fn env_show(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let path = Settings::from_ctx(&ctx)?.env_file(&app.slug);
    let body = match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        other => other?,
    };
    format::text(&body)
}

/// Replaces the app's `.env`. Takes effect on the next deploy.
#[debug_handler]
async fn env_update(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
    body: String,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let settings = Settings::from_ctx(&ctx)?;
    std::fs::create_dir_all(&settings.env_dir)?;
    let path = settings.env_file(&app.slug);
    // Write a 0600 sibling and rename it over, so a crash never leaves half a file.
    let tmp = path.with_extension("env.tmp");
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?;
    file.write_all(body.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&tmp, &path)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Streams a deployment's log as it is written. Each `message` event carries
/// a JSON string chunk; a final `end` event carries the status.
#[debug_handler]
async fn log(_: Signed, State(ctx): State<AppContext>, Path(id): Path<i64>) -> Result<Response> {
    deployments::Model::find_by_id(&ctx.db, id).await?;
    let path = Settings::from_ctx(&ctx)?.log_file(id);

    let stream = futures_util::stream::unfold(Some(0u64), move |offset| {
        let (ctx, path) = (ctx.clone(), path.clone());
        async move {
            let mut offset = offset?;
            loop {
                // Status first: once finished, the file holds every byte.
                let finished = deployments::Model::find_by_id(&ctx.db, id)
                    .await
                    .ok()
                    .filter(|d| d.status().is_finished());
                let chunk = read_from(&path, offset).await;
                // Hold back a UTF-8 sequence cut at the end of the chunk.
                let valid = match std::str::from_utf8(&chunk) {
                    Ok(s) => s.len(),
                    Err(e) if e.error_len().is_none() => e.valid_up_to(),
                    Err(_) => chunk.len(),
                };
                if valid > 0 {
                    offset += valid as u64;
                    let text = String::from_utf8_lossy(&chunk[..valid]);
                    let event = Event::default().json_data(text).ok()?;
                    return Some((Ok::<_, Infallible>(event), Some(offset)));
                }
                if let Some(d) = finished {
                    return Some((
                        Ok(Event::default().event("end").data(d.status().as_str())),
                        None,
                    ));
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
        }
    });
    Ok(Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response())
}

/// Up to 64 KiB of `path` from `offset`; empty when the file does not exist yet.
async fn read_from(path: &std::path::Path, offset: u64) -> Vec<u8> {
    let mut buf = Vec::new();
    if let Ok(mut file) = tokio::fs::File::open(path).await {
        if file.seek(std::io::SeekFrom::Start(offset)).await.is_ok() {
            let _ = file.take(64 * 1024).read_to_end(&mut buf).await;
        }
    }
    buf
}

#[derive(Debug, serde::Deserialize)]
struct DomainParams {
    domain: Option<String>,
    port: Option<i64>,
    https: bool,
}

/// Sets or clears the app's public domain, then reloads Caddy. Nothing is
/// saved when Caddy refuses the new config.
#[debug_handler]
async fn domain_update(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
    Json(params): Json<DomainParams>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let domain = params.domain.filter(|d| !d.is_empty());
    let port = match (&domain, params.port) {
        (None, _) => None,
        (Some(_), None) => return Err(Error::BadRequest("port is required".into())),
        (Some(_), Some(p)) if caddy::is_reserved_port(&ctx, p) => {
            return Err(Error::BadRequest(format!("port_reserved: {p}")));
        }
        (Some(_), p) => p,
    };
    let mut am = app.clone().into_active_model();
    am.domain = ActiveValue::Set(domain);
    am.port = ActiveValue::Set(port);
    am.https = ActiveValue::Set(params.https);
    am.validate()?;

    let settings = Settings::from_ctx(&ctx)?;
    let mut all = apps::Model::all(&ctx.db).await?;
    for a in &mut all {
        if a.id == app.id {
            a.domain.clone_from(am.domain.as_ref());
            a.port = *am.port.as_ref();
            a.https = params.https;
        }
    }
    caddy::apply(&settings, &caddy::render(&ctx, &settings, &all)).await?;
    am.update(&ctx.db).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(serde::Deserialize)]
struct RemoveParams {
    #[serde(default)]
    volumes: bool,
}

#[debug_handler]
async fn remove(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
    Json(params): Json<RemoveParams>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    app.remove(&ctx, &Settings::from_ctx(&ctx)?, params.volumes)
        .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(serde::Deserialize)]
struct VolumesParams {
    /// Also measure each volume: docker walks every volume, which takes seconds.
    #[serde(default)]
    size: bool,
}

/// The app's volumes and server folders, each with the services that mount it.
#[debug_handler]
async fn volumes(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
    Query(params): Query<VolumesParams>,
) -> Result<Response> {
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let checkout = Settings::from_ctx(&ctx)?.apps_dir.join(&app.slug);
    let sizes = if params.size {
        runtime::volume_sizes().await
    } else {
        std::collections::HashMap::new()
    };
    let prefix = format!("{}_", app.slug);
    let mut all: Vec<Volume> = Vec::new();
    for c in runtime::services(&app.slug).await {
        for m in c.mounts {
            let (name, bind, size) = match m.kind.as_str() {
                "volume" => {
                    let full = m.name.unwrap_or_default();
                    let size = sizes.get(&full).cloned();
                    let name = match full.strip_prefix(&prefix) {
                        Some(short) => short.to_string(),
                        // An anonymous volume is named by a 64-hex id.
                        None if full.len() == 64 => full[..12].to_string(),
                        None => full,
                    };
                    (name, false, size)
                }
                "bind" => {
                    let name = std::path::Path::new(&m.source)
                        .strip_prefix(&checkout)
                        .map_or(m.source.clone(), |p| format!("./{}", p.display()));
                    (name, true, None)
                }
                _ => continue,
            };
            let mount = VolumeMount {
                service: c.service.clone(),
                path: m.destination,
                read_only: !m.rw,
            };
            match all.iter_mut().find(|v| v.name == name && v.bind == bind) {
                // An old container of the same service mounts the same path.
                Some(v) if v.mounts.contains(&mount) => {}
                Some(v) => v.mounts.push(mount),
                None => all.push(Volume {
                    name,
                    bind,
                    size,
                    mounts: vec![mount],
                }),
            }
        }
    }
    all.sort_by(|a, b| (a.bind, &a.name).cmp(&(b.bind, &b.name)));
    format::json(all)
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/apps", get(list))
        .add("/apps", post(create))
        .add("/templates", get(templates))
        .add("/apps/{slug}", delete(remove))
        .add("/apps/{slug}/deploy", post(deploy))
        .add("/apps/{slug}/env", get(env_show))
        .add("/apps/{slug}/env", put(env_update))
        .add("/apps/{slug}/domain", put(domain_update))
        .add("/apps/{slug}/key", get(key_show))
        .add("/apps/{slug}/key", post(key_create))
        .add("/apps/{slug}/check", post(clone_check))
        .add("/apps/{slug}/secret", get(secret_show))
        .add("/apps/{slug}/secret", post(secret_create))
        .add("/apps/{slug}/logs", get(app_logs))
        .add("/apps/{slug}/volumes", get(volumes))
        .add("/server", get(server_checks))
        .add("/version", get(version))
        .add("/deployments/{id}/log", get(log))
}
