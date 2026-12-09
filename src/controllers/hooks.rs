use axum::{body::Bytes, http::HeaderMap};
use loco_rs::{
    config::{SignatureEncoding, Webhook, WebhookScheme},
    controller::extractor::webhook,
    prelude::*,
};
use serde::Deserialize;

use crate::{
    models::{apps, deployments},
    workers::deploy::{DeployWorker, DeployWorkerArgs},
};

#[derive(Deserialize)]
struct Push {
    #[serde(rename = "ref")]
    git_ref: String,
}

/// GitHub webhook. The payload only triggers a deploy of the app's configured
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
    let config = Webhook {
        secret: app.webhook_secret.clone(),
        scheme: WebhookScheme::Hmac,
        header: None,
        prefix: None,
        encoding: SignatureEncoding::Hex,
        tolerance_secs: 300,
    };
    webhook::verify(&config, &headers, &body, chrono::Utc::now().timestamp())
        .map_err(|_| Error::Unauthorized(String::new()))?;

    match headers.get("x-github-event").and_then(|v| v.to_str().ok()) {
        Some("push") => {}
        _ => return format::json(serde_json::json!({ "ignored": "event" })),
    }
    let push: Push = serde_json::from_slice(&body).map_err(|_| Error::BadRequest(String::new()))?;
    if push.git_ref != format!("refs/heads/{}", app.branch) {
        return format::json(serde_json::json!({ "ignored": "branch" }));
    }

    let d = deployments::Model::enqueue(&ctx.db, app.id, deployments::TRIGGER_PUSH).await?;
    DeployWorker::perform_later(
        &ctx,
        DeployWorkerArgs {
            deployment_id: d.id,
        },
    )
    .await?;
    format::render()
        .status(axum::http::StatusCode::ACCEPTED)
        .json(serde_json::json!({ "deployment_id": d.id }))
}

pub fn routes() -> Routes {
    Routes::new().prefix("/hooks").add("/{slug}", post(github))
}
