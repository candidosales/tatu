use axum::http::StatusCode;
use loco_rs::prelude::*;
use serde::Deserialize;

use crate::models::users;

#[derive(Deserialize)]
struct SignIn {
    email: String,
    password: String,
}

#[debug_handler]
async fn create(
    State(ctx): State<AppContext>,
    session: Session,
    Json(params): Json<SignIn>,
) -> Result<Response> {
    let user = users::Model::find_by_email(&ctx.db, &params.email)
        .await
        .ok()
        .filter(|u| u.verify_password(&params.password));
    let Some(user) = user else {
        return unauthorized("invalid credentials");
    };
    Ok((
        session.renew().set_user_id(user.pid.to_string()),
        StatusCode::NO_CONTENT,
    )
        .into_response())
}

#[debug_handler(state = AppContext)]
async fn destroy(session: Session) -> Result<Response> {
    Ok((session.clear(), StatusCode::NO_CONTENT).into_response())
}

#[debug_handler(state = AppContext)]
async fn show(CurrentUser(user): CurrentUser<users::Model>) -> Result<Response> {
    format::json(serde_json::json!({ "email": user.email }))
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/session")
        .add("/", post(create))
        .add("/", get(show))
        .add("/", delete(destroy))
}
