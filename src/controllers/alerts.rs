use axum::http::StatusCode;
use loco_rs::prelude::*;

use crate::{
    data::{alerts, settings::Settings},
    dtos::alerts::AlertsPatch,
    models::{alerts as model, users},
};

type Signed = CurrentUser<users::Model>;

#[debug_handler]
async fn show(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    format::json(alerts::view(&ctx.db, &Settings::from_ctx(&ctx)?).await?)
}

#[debug_handler]
async fn update(
    _: Signed,
    State(ctx): State<AppContext>,
    Json(patch): Json<AlertsPatch>,
) -> Result<Response> {
    let settings = Settings::from_ctx(&ctx)?;
    let before = model::Model::config(&ctx.db, &settings)
        .await?
        .webhook_secret;
    let after = model::Model::save(&ctx.db, &settings, patch)
        .await?
        .webhook_secret;
    let mut view = alerts::view(&ctx.db, &settings).await?;
    // The secret goes out once, in the reply to the save that made it.
    if after != before {
        view.webhook_secret = after;
    }
    format::json(view)
}

#[debug_handler]
async fn test(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    alerts::test(&ctx, &Settings::from_ctx(&ctx)?).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/alerts")
        .add("/", get(show))
        .add("/", put(update))
        .add("/test", post(test))
}
