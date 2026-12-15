//! Connecting the GitHub App: GitHub's manifest flow creates it, the user
//! installs it on their repos, and new apps pick a repo from the list.
use std::sync::LazyLock;

use axum::response::Redirect;
use loco_rs::{hash, prelude::*};
use regex::Regex;
use serde::Deserialize;

use crate::{
    data::{github, settings::Settings},
    dtos::{apps::App, github::GitHub},
    models::{apps, deployments, github as gh, source::Source, users},
};

type Signed = CurrentUser<users::Model>;

pub static ORIGIN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^https?://[A-Za-z0-9.-]+(:[0-9]+)?$").expect("valid regex"));
static CODE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{1,100}$").expect("valid regex"));

async fn connected(ctx: &AppContext) -> Result<gh::Model> {
    gh::Model::current(&ctx.db)
        .await?
        .filter(|g| g.installation_id.is_some())
        .ok_or_else(|| Error::BadRequest("github_not_connected".into()))
}

#[debug_handler]
async fn show(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    let settings = Settings::from_ctx(&ctx)?;
    let app = gh::Model::current(&ctx.db).await?;
    let connected = app.as_ref().is_some_and(|a| a.installation_id.is_some());
    let summary = match &app {
        Some(a) if connected => github::summary(&settings, a).await.ok(),
        _ => None,
    };
    let (account, repos) = summary.unzip();
    format::json(GitHub {
        connected,
        account,
        repos,
        manage_url: app.map(|a| {
            format!(
                "{}/apps/{}/installations/new",
                settings.github_web.trim_end_matches('/'),
                a.slug
            )
        }),
    })
}

#[derive(Deserialize)]
struct ManifestQuery {
    origin: String,
}

/// The form the browser posts to GitHub to create the app. `origin` is where
/// the browser reaches Tatu, so GitHub can send it back.
#[debug_handler]
async fn manifest(
    _: Signed,
    State(ctx): State<AppContext>,
    session: Session,
    Query(q): Query<ManifestQuery>,
) -> Result<Response> {
    if !ORIGIN_RE.is_match(&q.origin) {
        return Err(Error::BadRequest("bad_origin".into()));
    }
    let settings = Settings::from_ctx(&ctx)?;
    let manifest = serde_json::json!({
        "name": format!("tatu-{}", hash::random_string(6).to_lowercase()),
        "url": settings.github_hook_url(),
        "hook_attributes": { "url": settings.github_hook_url() },
        "redirect_url": format!("{}/api/github/created", q.origin),
        "setup_url": format!("{}/api/github/installed", q.origin),
        "setup_on_update": true,
        "public": false,
        "default_permissions": { "contents": "read", "metadata": "read" },
        "default_events": ["push"],
    });
    // GitHub hands `state` back to /created, which proves this browser started the flow.
    let state = hash::random_string(32);
    let body = serde_json::json!({
        "action": format!("{}/settings/apps/new?state={state}", settings.github_web.trim_end_matches('/')),
        "manifest": manifest.to_string(),
    });
    Ok((session.insert(GH_STATE, &state)?, Json(body)).into_response())
}

#[derive(Deserialize)]
struct CreatedQuery {
    code: String,
    state: String,
}

const GH_STATE: &str = "github_state";

/// GitHub sends the browser here after "Create GitHub App".
#[debug_handler]
async fn created(
    _: Signed,
    State(ctx): State<AppContext>,
    session: Session,
    Query(q): Query<CreatedQuery>,
) -> Result<Response> {
    if session.get::<String>(GH_STATE).as_deref() != Some(q.state.as_str()) {
        return Err(Error::BadRequest("bad_state".into()));
    }
    let session = session.remove(GH_STATE);
    if !CODE_RE.is_match(&q.code) {
        return Err(Error::BadRequest("bad_code".into()));
    }
    let settings = Settings::from_ctx(&ctx)?;
    let c = github::convert(&settings, &q.code).await?;
    let app = gh::Model::replace(&ctx.db, c.id, c.slug, c.pem, c.webhook_secret).await?;
    let install = format!(
        "{}/apps/{}/installations/new",
        settings.github_web.trim_end_matches('/'),
        app.slug
    );
    Ok((session, Redirect::to(&install)).into_response())
}

#[derive(Deserialize)]
struct InstalledQuery {
    installation_id: i64,
}

/// GitHub sends the browser here after the user picks repos.
#[debug_handler]
async fn installed(
    _: Signed,
    State(ctx): State<AppContext>,
    Query(q): Query<InstalledQuery>,
) -> Result<Response> {
    let settings = Settings::from_ctx(&ctx)?;
    let app = gh::Model::current(&ctx.db)
        .await?
        .ok_or_else(|| Error::BadRequest("crie o GitHub App antes".into()))?;
    github::check_installation(&settings, &app, q.installation_id).await?;
    app.installed(&ctx.db, q.installation_id).await?;
    Ok(Redirect::to("/new").into_response())
}

#[debug_handler]
async fn repos(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    let settings = Settings::from_ctx(&ctx)?;
    let token = github::token(&settings, &connected(&ctx).await?).await?;
    format::json(github::repos(&settings, &token).await?)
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
    if !github::REPO_RE.is_match(&q.repo) {
        return Err(Error::BadRequest("bad_repo".into()));
    }
    let settings = Settings::from_ctx(&ctx)?;
    let token = github::token(&settings, &connected(&ctx).await?).await?;
    format::json(github::branches(&settings, &token, &q.repo).await?)
}

/// Moves a deploy-key app to the GitHub App. Its deploy key is deleted here;
/// the key and webhook on GitHub stop mattering and can be removed there.
#[debug_handler]
async fn migrate(
    _: Signed,
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
) -> Result<Response> {
    let settings = Settings::from_ctx(&ctx)?;
    let app = apps::Model::find_by_slug(&ctx.db, &slug).await?;
    let name = app
        .github_name()
        .ok_or_else(|| Error::BadRequest("repo_not_github".into()))?;
    let token = github::token(&settings, &connected(&ctx).await?).await?;
    let repo = github::repos(&settings, &token)
        .await?
        .into_iter()
        .find(|r| r.full_name.eq_ignore_ascii_case(&name))
        .ok_or_else(|| Error::BadRequest(format!("github_no_access: {name}")))?;
    let app = app
        .set_source(
            &ctx.db,
            &settings,
            Source::GitHub {
                repo: repo.full_name,
            },
        )
        .await?;
    let recent = deployments::Model::recent_for_app(&ctx.db, app.id, 10).await?;
    format::json(App::new(&settings, app, recent))
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/github", get(show))
        .add("/github/manifest", get(manifest))
        .add("/github/created", get(created))
        .add("/github/installed", get(installed))
        .add("/github/repos", get(repos))
        .add("/github/branches", get(branches))
        .add("/apps/{slug}/github", post(migrate))
}
