use axum::{body::Bytes, http::HeaderMap};
use loco_rs::{
    config::{SignatureEncoding, Webhook, WebhookScheme},
    controller::extractor::webhook,
    prelude::*,
};
use serde::Deserialize;

use crate::{
    models::{apps, deployments},
    workers::deploy::DeployWorker,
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
    let push: Push = serde_json::from_slice(&json).map_err(|_| Error::BadRequest(String::new()))?;
    if push.git_ref != format!("refs/heads/{}", app.branch) {
        return format::json(serde_json::json!({ "ignored": "branch" }));
    }

    let d = DeployWorker::enqueue(&ctx, app.id, deployments::TRIGGER_PUSH).await?;
    format::render()
        .status(axum::http::StatusCode::ACCEPTED)
        .json(serde_json::json!({ "deployment_id": d.id }))
}

pub fn routes() -> Routes {
    Routes::new().prefix("/hooks").add("/{slug}", post(github))
}
