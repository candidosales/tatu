//! The GitHub App. Tatu creates it once through GitHub's manifest flow; the
//! user installs it on the repos Tatu may read. Clones use installation tokens
//! that expire in an hour, and every push arrives on one webhook.
use std::sync::LazyLock;

use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use loco_rs::prelude::*;
use regex::Regex;
use ring::{
    rand::SystemRandom,
    signature::{RsaKeyPair, RSA_PKCS1_SHA256},
};
use serde::{de::DeserializeOwned, Deserialize};

use super::settings::Settings;
use crate::models::{apps, github};

/// `owner/name`, as GitHub spells a repository.
pub static REPO_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[A-Za-z0-9_.-]{1,100}/[A-Za-z0-9_.-]{1,100}$").expect("valid regex")
});

#[derive(Deserialize)]
pub struct Created {
    pub id: i64,
    pub slug: String,
    pub pem: String,
    pub webhook_secret: String,
}

#[derive(Deserialize, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Repo {
    pub full_name: String,
    pub default_branch: String,
    pub private: bool,
    pub pushed_at: Option<String>,
}

enum Auth<'a> {
    None,
    App(&'a github::Model),
    Token(&'a str),
}

async fn call<T: DeserializeOwned>(
    settings: &Settings,
    method: reqwest::Method,
    path: &str,
    auth: Auth<'_>,
) -> Result<T> {
    let url = format!("{}{path}", settings.github_api.trim_end_matches('/'));
    let mut req = reqwest::Client::new()
        .request(method, url)
        .header("user-agent", "tatu")
        .header("accept", "application/vnd.github+json")
        .header("x-github-api-version", "2022-11-28");
    req = match auth {
        Auth::None => req,
        Auth::App(app) => req.bearer_auth(jwt(app)?),
        Auth::Token(t) => req.bearer_auth(t),
    };
    let res = req
        .send()
        .await
        .map_err(|e| Error::BadRequest(format!("github_unreachable: {e}")))?;
    let status = res.status();
    if !status.is_success() {
        let body = res.text().await.unwrap_or_default();
        return Err(Error::BadRequest(format!(
            "GitHub respondeu {status}: {body}"
        )));
    }
    res.json()
        .await
        .map_err(|e| Error::BadRequest(format!("github_bad_response: {e}")))
}

/// The JWT that authenticates as the app itself, valid for 9 minutes.
fn jwt(app: &github::Model) -> Result<String> {
    let b64: String = app
        .pem
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .collect();
    let der = STANDARD
        .decode(b64.trim())
        .map_err(|_| Error::string("chave do GitHub App ilegível"))?;
    // GitHub hands out PKCS#1; PKCS#8 also works.
    let key = RsaKeyPair::from_der(&der)
        .or_else(|_| RsaKeyPair::from_pkcs8(&der))
        .map_err(|_| Error::string("chave do GitHub App ilegível"))?;
    let now = chrono::Utc::now().timestamp();
    let msg = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256","typ":"JWT"}"#),
        URL_SAFE_NO_PAD.encode(
            serde_json::json!({ "iat": now - 60, "exp": now + 540, "iss": app.app_id }).to_string()
        )
    );
    let mut sig = vec![0; key.public().modulus_len()];
    key.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        msg.as_bytes(),
        &mut sig,
    )
    .map_err(|_| Error::string("falha ao assinar o JWT do GitHub App"))?;
    Ok(format!("{msg}.{}", URL_SAFE_NO_PAD.encode(sig)))
}

/// Trades the code GitHub returns after "Create GitHub App" for the app's keys.
///
/// # Errors
/// When GitHub refuses the code.
pub async fn convert(settings: &Settings, code: &str) -> Result<Created> {
    call(
        settings,
        reqwest::Method::POST,
        &format!("/app-manifests/{code}/conversions"),
        Auth::None,
    )
    .await
}

/// Confirms the installation belongs to this app before Tatu stores it.
///
/// # Errors
/// When GitHub does not know it.
pub async fn check_installation(settings: &Settings, app: &github::Model, id: i64) -> Result<()> {
    call::<serde_json::Value>(
        settings,
        reqwest::Method::GET,
        &format!("/app/installations/{id}"),
        Auth::App(app),
    )
    .await
    .map(|_| ())
}

/// The account the app is installed on and how many repos it reads.
///
/// # Errors
/// When the app is not installed or GitHub refuses.
pub async fn summary(settings: &Settings, app: &github::Model) -> Result<(String, u32)> {
    #[derive(Deserialize)]
    struct Account {
        login: String,
    }
    #[derive(Deserialize)]
    struct Installation {
        account: Account,
    }
    #[derive(Deserialize)]
    struct Count {
        total_count: u32,
    }
    let id = app
        .installation_id
        .ok_or_else(|| Error::BadRequest("github_not_installed".into()))?;
    let i: Installation = call(
        settings,
        reqwest::Method::GET,
        &format!("/app/installations/{id}"),
        Auth::App(app),
    )
    .await?;
    let c: Count = call(
        settings,
        reqwest::Method::GET,
        "/installation/repositories?per_page=1",
        Auth::Token(&token(settings, app).await?),
    )
    .await?;
    Ok((i.account.login, c.total_count))
}

/// A token that reads the installed repos for one hour.
///
/// # Errors
/// When the app is not installed or GitHub refuses.
pub async fn token(settings: &Settings, app: &github::Model) -> Result<String> {
    #[derive(Deserialize)]
    struct Token {
        token: String,
    }
    let id = app
        .installation_id
        .ok_or_else(|| Error::BadRequest("github_not_installed".into()))?;
    let t: Token = call(
        settings,
        reqwest::Method::POST,
        &format!("/app/installations/{id}/access_tokens"),
        Auth::App(app),
    )
    .await?;
    Ok(t.token)
}

/// Every repo the installation can read, most recently pushed first.
///
/// # Errors
/// When GitHub refuses.
pub async fn repos(settings: &Settings, token: &str) -> Result<Vec<Repo>> {
    #[derive(Deserialize)]
    struct Page {
        repositories: Vec<Repo>,
    }
    let mut out = Vec::new();
    // ponytail: stops at 1000 repos.
    for page in 1..=10 {
        let p: Page = call(
            settings,
            reqwest::Method::GET,
            &format!("/installation/repositories?per_page=100&page={page}"),
            Auth::Token(token),
        )
        .await?;
        let last = p.repositories.len() < 100;
        out.extend(p.repositories);
        if last {
            break;
        }
    }
    out.sort_by(|a, b| b.pushed_at.cmp(&a.pushed_at));
    Ok(out)
}

/// # Errors
/// When GitHub refuses.
pub async fn branches(settings: &Settings, token: &str, repo: &str) -> Result<Vec<String>> {
    #[derive(Deserialize)]
    struct Branch {
        name: String,
    }
    let b: Vec<Branch> = call(
        settings,
        reqwest::Method::GET,
        &format!("/repos/{repo}/branches?per_page=100"),
        Auth::Token(token),
    )
    .await?;
    Ok(b.into_iter().map(|b| b.name).collect())
}

/// Environment that makes git send `user:token` to `host`, and only there.
/// Keeps the token out of argv, logs and `.git/config`.
#[must_use]
pub fn git_auth_env(host: &str, user: &str, token: &str) -> Vec<(String, String)> {
    let basic = STANDARD.encode(format!("{user}:{token}"));
    vec![
        ("GIT_CONFIG_COUNT".into(), "1".into()),
        (
            "GIT_CONFIG_KEY_0".into(),
            format!("http.{}/.extraheader", host.trim_end_matches('/')),
        ),
        (
            "GIT_CONFIG_VALUE_0".into(),
            format!("Authorization: Basic {basic}"),
        ),
    ]
}

/// What git needs to reach the app's repo: a token for GitHub App and GitLab
/// apps, nothing for deploy-key apps.
///
/// # Errors
/// When the app uses the GitHub App or GitLab and no token can be had.
pub async fn git_env_for(
    db: &DatabaseConnection,
    settings: &Settings,
    app: &apps::Model,
) -> Result<Vec<(String, String)>> {
    if app.gitlab_repo.is_some() {
        return super::gitlab::git_env_for(db, app).await;
    }
    if app.github_repo.is_none() {
        return Ok(vec![]);
    }
    let gh = github::Model::current(db)
        .await?
        .ok_or_else(|| Error::BadRequest("github_not_connected".into()))?;
    Ok(git_auth_env(
        &settings.github_web,
        "x-access-token",
        &token(settings, &gh).await?,
    ))
}
