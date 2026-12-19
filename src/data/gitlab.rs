//! The GitLab connection. The user creates an OAuth application on GitLab and
//! authorizes it once; Tatu keeps the tokens fresh, lists projects, adds a
//! push webhook per app and clones over https with the access token.
use std::sync::LazyLock;

use loco_rs::prelude::*;
use regex::Regex;
use serde::{de::DeserializeOwned, Deserialize};

use super::github::Repo;
use crate::models::gitlab::{self, Tokens};

/// gitlab.com or a self-hosted GitLab over https. Plain http only on
/// loopback, for the E2E's fake GitLab.
pub static BASE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(https://[A-Za-z0-9.-]+|http://127\.0\.0\.1:[0-9]+)$").expect("valid regex")
});

/// `group/project`, with any number of subgroups.
pub static REPO_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[A-Za-z0-9_][A-Za-z0-9_.-]{0,99}(/[A-Za-z0-9_][A-Za-z0-9_.-]{0,99}){1,20}$")
        .expect("valid regex")
});

/// Scopes Tatu asks for. `api` creates webhooks; `read_repository` clones.
pub const SCOPES: &str = "api read_repository";

/// Renew the access token when it has less than this left.
const REFRESH_MARGIN_SECS: i64 = 300;

fn unreachable(e: impl std::fmt::Display) -> Error {
    Error::BadRequest(format!("gitlab_unreachable: {e}"))
}

async fn send<T: DeserializeOwned>(req: reqwest::RequestBuilder) -> Result<T> {
    let res = req
        .header("user-agent", "tatu")
        // Deploys and app removal call GitLab under `DEPLOY_LOCK`.
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(unreachable)?;
    let status = res.status();
    if !status.is_success() {
        let body = res.text().await.unwrap_or_default();
        return Err(Error::BadRequest(format!(
            "GitLab respondeu {status}: {body}"
        )));
    }
    res.json()
        .await
        .map_err(|e| Error::BadRequest(format!("gitlab_bad_response: {e}")))
}

/// GitLab's page where the user authorizes the application.
#[must_use]
pub fn authorize_url(g: &gitlab::Model) -> String {
    let query: String = form_urlencoded::Serializer::new(String::new())
        .append_pair("client_id", &g.client_id)
        .append_pair("redirect_uri", &g.redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("state", g.state.as_deref().unwrap_or_default())
        .append_pair("scope", SCOPES)
        .finish();
    format!("{}/oauth/authorize?{query}", g.base_url)
}

async fn token_call(g: &gitlab::Model, grant: serde_json::Value) -> Result<Tokens> {
    #[derive(Deserialize)]
    struct Res {
        access_token: String,
        refresh_token: String,
        expires_in: i64,
    }
    let mut body = serde_json::json!({
        "client_id": g.client_id,
        "client_secret": g.secret,
        "redirect_uri": g.redirect_uri,
    });
    body.as_object_mut()
        .expect("object")
        .extend(grant.as_object().expect("object").clone());
    let r: Res = send(
        reqwest::Client::new()
            .post(format!("{}/oauth/token", g.base_url))
            .json(&body),
    )
    .await?;
    Ok(Tokens {
        access: r.access_token,
        refresh: r.refresh_token,
        expires_at: chrono::Utc::now() + chrono::Duration::seconds(r.expires_in),
    })
}

/// Trades the code GitLab returns after "Authorize" for tokens.
///
/// # Errors
/// When GitLab refuses the code.
pub async fn exchange(g: &gitlab::Model, code: &str) -> Result<Tokens> {
    token_call(
        g,
        serde_json::json!({ "grant_type": "authorization_code", "code": code }),
    )
    .await
}

async fn get<T: DeserializeOwned>(base: &str, token: &str, path: &str) -> Result<T> {
    send(
        reqwest::Client::new()
            .get(format!("{base}/api/v4{path}"))
            .bearer_auth(token),
    )
    .await
}

/// The username the token belongs to.
///
/// # Errors
/// When GitLab refuses the token.
pub async fn username(base: &str, token: &str) -> Result<String> {
    #[derive(Deserialize)]
    struct User {
        username: String,
    }
    Ok(get::<User>(base, token, "/user").await?.username)
}

/// The connection with an access token good for at least a few minutes,
/// renewed first when it is about to expire.
///
/// # Errors
/// When GitLab is not connected or refuses the refresh token.
pub async fn connected(db: &DatabaseConnection) -> Result<(gitlab::Model, String)> {
    let g = gitlab::Model::current(db)
        .await?
        .filter(|g| g.refresh_token.is_some())
        .ok_or_else(|| Error::BadRequest("gitlab_not_connected".into()))?;
    let fresh = g
        .expires_at
        .is_some_and(|t| t.timestamp() - chrono::Utc::now().timestamp() > REFRESH_MARGIN_SECS);
    if let (true, Some(access)) = (fresh, g.access_token.clone()) {
        return Ok((g, access));
    }
    // ponytail: two deploys refreshing in the same instant lose the connection; add a mutex if it happens.
    let t = token_call(
        &g,
        serde_json::json!({ "grant_type": "refresh_token", "refresh_token": g.refresh_token }),
    )
    .await?;
    let access = t.access.clone();
    Ok((g.save_tokens(db, t, None).await?, access))
}

fn project(repo: &str) -> String {
    form_urlencoded::byte_serialize(repo.as_bytes()).collect()
}

/// Every project the user is a member of, most recently active first.
///
/// # Errors
/// When GitLab refuses.
pub async fn repos(base: &str, token: &str) -> Result<Vec<Repo>> {
    #[derive(Deserialize)]
    struct Project {
        path_with_namespace: String,
        default_branch: Option<String>,
        visibility: String,
        last_activity_at: Option<String>,
    }
    let mut out = Vec::new();
    // ponytail: stops at 1000 projects.
    for page in 1..=10 {
        let p: Vec<Project> = get(
            base,
            token,
            &format!("/projects?membership=true&simple=true&order_by=last_activity_at&per_page=100&page={page}"),
        )
        .await?;
        let last = p.len() < 100;
        out.extend(p.into_iter().map(|p| Repo {
            full_name: p.path_with_namespace,
            default_branch: p.default_branch.unwrap_or_else(|| "main".into()),
            private: p.visibility != "public",
            pushed_at: p.last_activity_at,
        }));
        if last {
            break;
        }
    }
    Ok(out)
}

/// # Errors
/// When GitLab refuses.
pub async fn branches(base: &str, token: &str, repo: &str) -> Result<Vec<String>> {
    #[derive(Deserialize)]
    struct Branch {
        name: String,
    }
    let b: Vec<Branch> = get(
        base,
        token,
        &format!(
            "/projects/{}/repository/branches?per_page=100",
            project(repo)
        ),
    )
    .await?;
    Ok(b.into_iter().map(|b| b.name).collect())
}

/// Adds the app's push webhook to its project. GitLab sends the app's secret
/// back in `X-Gitlab-Token`.
///
/// # Errors
/// When GitLab refuses, e.g. the user is not a maintainer of the project.
pub async fn add_hook(base: &str, token: &str, repo: &str, url: &str, secret: &str) -> Result<()> {
    send::<serde_json::Value>(
        reqwest::Client::new()
            .post(format!("{base}/api/v4/projects/{}/hooks", project(repo)))
            .bearer_auth(token)
            .json(&serde_json::json!({
                "url": url,
                "token": secret,
                "push_events": true,
                "enable_ssl_verification": true,
            })),
    )
    .await
    .map(|_| ())
}

#[must_use]
pub fn clone_url(base: &str, repo: &str) -> String {
    format!("{base}/{repo}.git")
}

/// Removes the app's push webhook from its project. A webhook already gone is fine.
///
/// # Errors
/// When GitLab refuses.
pub async fn remove_hook(base: &str, token: &str, repo: &str, url: &str) -> Result<()> {
    #[derive(Deserialize)]
    struct Hook {
        id: i64,
        url: String,
    }
    let hooks: Vec<Hook> = get(
        base,
        token,
        &format!("/projects/{}/hooks?per_page=100", project(repo)),
    )
    .await?;
    for h in hooks.into_iter().filter(|h| h.url == url) {
        let res = reqwest::Client::new()
            .delete(format!(
                "{base}/api/v4/projects/{}/hooks/{}",
                project(repo),
                h.id
            ))
            .bearer_auth(token)
            .header("user-agent", "tatu")
            .timeout(std::time::Duration::from_secs(30))
            .send()
            .await
            .map_err(unreachable)?;
        if !res.status().is_success() && res.status() != reqwest::StatusCode::NOT_FOUND {
            return Err(Error::BadRequest(format!(
                "GitLab respondeu {}: {}",
                res.status(),
                res.text().await.unwrap_or_default()
            )));
        }
    }
    Ok(())
}
