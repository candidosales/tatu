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

/// Streams `apt-get upgrade` as plain text; the last line is its exit code.
/// Leaving the page does not stop apt: `tatu-root` keeps running.
#[debug_handler]
async fn upgrade(_: Signed, State(ctx): State<AppContext>) -> Result<Response> {
    let s = security::upgrade(&Settings::from_ctx(&ctx)?).await?;
    let chunks = futures_util::stream::unfold(s, |mut s| async move {
        let mut buf = vec![0; 4096];
        match tokio::io::AsyncReadExt::read(&mut s, &mut buf).await {
            Ok(0) | Err(_) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok::<_, std::io::Error>(buf), s))
            }
        }
    });
    Ok(Response::builder()
        .header("content-type", "text/plain; charset=utf-8")
        .header("x-content-type-options", "nosniff")
        .body(axum::body::Body::from_stream(chunks))?)
}

pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api/server/security")
        .add("/", get(show))
        .add("/", post(act))
        .add("/upgrade", post(upgrade))
}
