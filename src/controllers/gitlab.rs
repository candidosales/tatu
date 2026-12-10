//! Connecting GitLab: the user creates an OAuth application on GitLab, pastes
//! its ID and secret, and authorizes it. New apps pick a project from the list.
use axum::response::Redirect;
use loco_rs::{hash, prelude::*};
use serde::Deserialize;

use super::github::ORIGIN_RE;
use crate::{
    data::gitlab,
    dtos::gitlab::GitLab,
    models::{gitlab as gl, users},
};

type Signed = CurrentUser<users::Model>;

#[debug_handler]
async fn show(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    let g = gl::Model::current(&ctx.db)
        .await?
        .filter(|g| g.refresh_token.is_some());
    format::json(GitLab {
        connected: g.is_some(),
        username: g.as_ref().and_then(|g| g.username.clone()),
        base_url: g.map(|g| g.base_url),
    })
}

#[derive(Deserialize)]
struct ConnectParams {
    base_url: String,
    client_id: String,
    secret: String,
    /// Where the browser reaches Tatu, so GitLab can send it back.
    origin: String,
}

/// Saves the application and returns GitLab's authorize page.
#[debug_handler]
async fn connect(
    _: Signed,
    State(ctx): State<AppContext>,
    Json(p): Json<ConnectParams>,
) -> Result<Response> {
    let base_url = p.base_url.trim().trim_end_matches('/').to_string();
    if !gitlab::BASE_RE.is_match(&base_url) {
        return Err(Error::BadRequest("bad_gitlab_url".into()));
    }
    if !ORIGIN_RE.is_match(&p.origin) {
        return Err(Error::BadRequest("bad_origin".into()));
    }
    let (client_id, secret) = (p.client_id.trim(), p.secret.trim());
    if client_id.is_empty() || secret.is_empty() {
        return Err(Error::BadRequest("gitlab_missing_keys".into()));
    }
    let g = gl::Model::replace(
        &ctx.db,
        base_url,
        client_id.into(),
        secret.into(),
        format!("{}/api/gitlab/callback", p.origin),
        hash::random_string(32),
    )
    .await?;
    format::json(serde_json::json!({ "authorize_url": gitlab::authorize_url(&g) }))
}

#[derive(Deserialize)]
struct CallbackQuery {
    code: String,
    state: String,
}

/// GitLab sends the browser here after "Authorize". `state` proves this
/// browser started the flow, so a forged link cannot connect another account.
#[debug_handler]
async fn callback(
    _: Signed,
    State(ctx): State<AppContext>,
    Query(q): Query<CallbackQuery>,
) -> Result<Response> {
    let g = gl::Model::current(&ctx.db)
        .await?
        .filter(|g| g.state.as_deref() == Some(q.state.as_str()))
        .ok_or_else(|| Error::BadRequest("bad_state".into()))?;
    let t = gitlab::exchange(&g, &q.code).await?;
    let user = gitlab::username(&g.base_url, &t.access).await?;
    g.save_tokens(&ctx.db, t, Some(user)).await?;
    Ok(Redirect::to("/novo?git=gitlab").into_response())
}

#[debug_handler]
async fn disconnect(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    gl::Model::disconnect(&ctx.db).await?;
    format::empty()
}

#[debug_handler]
async fn repos(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    let (g, token) = gitlab::connected(&ctx.db).await?;
    format::json(gitlab::repos(&g.base_url, &token).await?)
}

#[derive(Deserialize)]
struct BranchesQuery {
    repo: String,
}

#[debug_handler]
async fn branches(
    _: Signed,
    State(ctx): State<AppContext>,
    Query(q): Query<BranchesQuery>,
) -> Result<Response> {
    if !gitlab::REPO_RE.is_match(&q.repo) {
        return Err(Error::BadRequest("bad_repo".into()));
    }
    let (g, token) = gitlab::connected(&ctx.db).await?;
    format::json(gitlab::branches(&g.base_url, &token, &q.repo).await?)
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/gitlab", get(show))
        .add("/gitlab", post(connect))
        .add("/gitlab", delete(disconnect))
        .add("/gitlab/callback", get(callback))
        .add("/gitlab/repos", get(repos))
        .add("/gitlab/branches", get(branches))
}
