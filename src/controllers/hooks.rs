use axum::{body::Bytes, http::HeaderMap};
use loco_rs::{
    config::{SignatureEncoding, Webhook, WebhookScheme},
    controller::extractor::webhook,
    prelude::*,
};
use serde::Deserialize;

use crate::{
    models::{apps, deployments, github},
    workers::deploy::DeployWorker,
};

#[derive(Deserialize)]
struct Push {
    #[serde(rename = "ref")]
    git_ref: String,
}

#[derive(Deserialize)]
struct AppPush {
    #[serde(rename = "ref")]
    git_ref: String,
    repository: Repository,
}

#[derive(Deserialize)]
struct Repository {
    full_name: String,
}

fn hmac(secret: &str) -> Webhook {
    Webhook {
        secret: secret.to_string(),
        scheme: WebhookScheme::Hmac,
        header: None,
        prefix: None,
        encoding: SignatureEncoding::Hex,
        tolerance_secs: 300,
    }
}

/// The GitHub App's webhook: one for every installed repo. Deploys each app
/// that follows the pushed repo and branch.
#[debug_handler]
async fn github_app(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response> {
    let app = github::Model::current(&ctx.db)
        .await?
        .ok_or_else(|| Error::Unauthorized(String::new()))?;
    webhook::verify(
        &hmac(&app.webhook_secret),
        &headers,
        &body,
        chrono::Utc::now().timestamp(),
    )
    .map_err(|_| Error::Unauthorized(String::new()))?;
    if headers.get("x-github-event").and_then(|v| v.to_str().ok()) != Some("push") {
        return format::json(serde_json::json!({ "ignored": "event" }));
    }
    let push: AppPush =
        serde_json::from_slice(&body).map_err(|_| Error::BadRequest(String::new()))?;
    let mut ids = Vec::new();
    for app in apps::Model::all(&ctx.db).await? {
        let follows = app
            .github_repo
            .as_deref()
            .is_some_and(|r| r.eq_ignore_ascii_case(&push.repository.full_name));
        if follows && push.git_ref == format!("refs/heads/{}", app.branch) {
            ids.push(
                DeployWorker::enqueue(&ctx, app.id, deployments::TRIGGER_PUSH)
                    .await?
                    .id,
            );
        }
    }
    format::render()
        .status(axum::http::StatusCode::ACCEPTED)
        .json(serde_json::json!({ "deployment_ids": ids }))
}

/// Per-app webhook, from GitHub (HMAC signature) or GitLab (`X-Gitlab-Token`).
/// The payload only triggers a deploy of the app's configured
/// repo and branch; nothing from the body reaches git or docker.
#[debug_handler]
async fn github(
    State(ctx): State<AppContext>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response> {
    // Unknown slug and bad signature answer the same, so slugs cannot be probed.
    let app = apps::Model::find_by_slug(&ctx.db, &slug)
        .await
        .map_err(|_| Error::Unauthorized(String::new()))?;
    let push: Push = if let Some(token) = headers.get("x-gitlab-token") {
        // GitLab sends the secret itself, not a signature. Comparing HMACs of
        // both keeps the comparison constant-time.
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, b"tatu-gitlab-token");
        ring::hmac::verify(
            &key,
            token.as_bytes(),
            ring::hmac::sign(&key, app.webhook_secret.as_bytes()).as_ref(),
        )
        .map_err(|_| Error::Unauthorized(String::new()))?;
        if headers.get("x-gitlab-event").and_then(|v| v.to_str().ok()) != Some("Push Hook") {
            return format::json(serde_json::json!({ "ignored": "event" }));
        }
        serde_json::from_slice(&body).map_err(|_| Error::BadRequest(String::new()))?
    } else {
        webhook::verify(
            &hmac(&app.webhook_secret),
            &headers,
            &body,
            chrono::Utc::now().timestamp(),
        )
        .map_err(|_| Error::Unauthorized(String::new()))?;
        // Its pushes arrive on the GitHub App's webhook; this one would deploy twice.
        if app.github_repo.is_some() {
            return format::json(serde_json::json!({ "ignored": "github app" }));
        }
        match headers.get("x-github-event").and_then(|v| v.to_str().ok()) {
            Some("push") => {}
            _ => return format::json(serde_json::json!({ "ignored": "event" })),
        }
        // GitHub defaults to form encoding: the JSON then sits in a `payload` field.
        let form = headers.get("content-type").is_some_and(|v| {
            v.as_bytes()
                .starts_with(b"application/x-www-form-urlencoded")
        });
        let json = if form {
            form_urlencoded::parse(&body)
                .find(|(k, _)| k == "payload")
                .map_or_else(Vec::new, |(_, v)| v.into_owned().into_bytes())
        } else {
            body.to_vec()
        };
        serde_json::from_slice(&json).map_err(|_| Error::BadRequest(String::new()))?
    };
    if push.git_ref != format!("refs/heads/{}", app.branch) {
        return format::json(serde_json::json!({ "ignored": "branch" }));
    }

    let d = DeployWorker::enqueue(&ctx, app.id, deployments::TRIGGER_PUSH).await?;
    format::render()
        .status(axum::http::StatusCode::ACCEPTED)
        .json(serde_json::json!({ "deployment_id": d.id }))
}

pub fn routes() -> Routes {
    // `_github` cannot be a slug, so it never shadows an app's hook.
    Routes::new()
        .prefix("/hooks")
        .add("/_github", post(github_app))
        .add("/{slug}", post(github))
}
