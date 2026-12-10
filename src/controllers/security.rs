use axum::http::StatusCode;
use loco_rs::prelude::*;

use crate::{
    data::{security, settings::Settings},
    models::users,
};

type Signed = CurrentUser<users::Model>;

#[debug_handler]
async fn show(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    format::json(security::status(&Settings::from_ctx(&ctx)?).await?)
}

#[debug_handler]
async fn act(
    _: Signed,
    State(ctx): State<AppContext>,
    Json(action): Json<security::Action>,
) -> Result<Response> {
    security::run(&Settings::from_ctx(&ctx)?, &action).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/server/security")
        .add("/", get(show))
        .add("/", post(act))
}
