//! Sign-in in two steps: password, then a one-time code from an authenticator app.
//! Between them the session holds only `pending` (the user's pid), never a user id.
use axum::http::StatusCode;
use loco_rs::prelude::*;
use serde::Deserialize;
use serde_json::json;

use crate::{data::totp, models::users};

/// Wrong codes allowed before the password has to be typed again.
const TRIES: u8 = 5;

#[derive(Deserialize)]
struct SignIn {
    email: String,
    password: String,
}

#[derive(Deserialize)]
struct Code {
    code: String,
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
    let session = session.renew().insert("pending", &user.pid.to_string())?;
    if user.totp_secret.is_some() {
        return Ok((session, Json(json!({ "step": "code" }))).into_response());
    }
    // First sign-in: the secret waits in the session until a code proves the app has it.
    let secret = totp::new_secret();
    let body = json!({ "step": "enroll", "secret": secret, "qr": totp::qr(&user.email, &secret) });
    Ok((session.insert("enroll", &secret)?, Json(body)).into_response())
}

#[debug_handler]
async fn code(
    State(ctx): State<AppContext>,
    session: Session,
    Json(params): Json<Code>,
) -> Result<Response> {
    let Some(pid) = session.get::<String>("pending") else {
        return unauthorized("sign in first");
    };
    let user = users::Model::find_by_pid(&ctx.db, &pid).await?;
    let Some(secret) = user.totp_secret.clone().or_else(|| session.get("enroll")) else {
        return unauthorized("sign in first");
    };
    if user
        .confirm_totp(&ctx.db, &secret, params.code.trim())
        .await?
        .is_some()
    {
        return Ok((session.renew().set_user_id(pid), StatusCode::NO_CONTENT).into_response());
    }
    let tries = session.get::<u8>("tries").unwrap_or(0) + 1;
    if tries >= TRIES {
        let body = json!({ "error": "unauthorized", "description": "too_many_tries" });
        return Ok((StatusCode::UNAUTHORIZED, session.clear(), Json(body)).into_response());
    }
    let body = json!({ "error": "Bad Request", "description": "bad_code" });
    Ok((
        StatusCode::BAD_REQUEST,
        session.insert("tries", &tries)?,
        Json(body),
    )
        .into_response())
}

#[debug_handler(state = AppContext)]
async fn destroy(session: Session) -> Result<Response> {
    Ok((session.clear(), StatusCode::NO_CONTENT).into_response())
}

#[debug_handler(state = AppContext)]
async fn show(CurrentUser(user): CurrentUser<users::Model>) -> Result<Response> {
    format::json(json!({ "email": user.email, "api_key": user.api_key }))
}

/// New MCP token for the signed-in user.
#[debug_handler]
async fn rotate_key(
    State(ctx): State<AppContext>,
    CurrentUser(user): CurrentUser<users::Model>,
) -> Result<Response> {
    let user = user.into_active_model().rotate_api_key(&ctx.db).await?;
    format::json(json!({ "email": user.email, "api_key": user.api_key }))
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/session")
        .add("/", post(create))
        .add("/totp", post(code))
        .add("/key", post(rotate_key))
        .add("/", get(show))
        .add("/", delete(destroy))
}
