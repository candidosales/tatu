//! Where an App's code comes from: a deploy key, the GitHub App, the GitLab
//! connection, or a database template shipped in tatu. Every difference
//! between them lives here.
use std::{io::Write, os::unix::fs::OpenOptionsExt};

use loco_rs::prelude::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    data::{github as github_api, gitlab as gitlab_api, keys, settings::Settings},
    models::{apps, deployments, github, gitlab},
};

/// Stored as the app's `github_repo` / `gitlab_repo` / `template` columns; at most one is set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub enum Source {
    /// Clones `repo_url` over SSH with the app's own key.
    #[default]
    DeployKey,
    /// `owner/name`, cloned with a GitHub App installation token.
    #[serde(rename = "github")]
    GitHub { repo: String },
    /// `group/project`, cloned with the GitLab OAuth token.
    #[serde(rename = "gitlab")]
    GitLab { repo: String },
    /// A database from `src/templates/`, by id (`postgres`, `redis`…). No git.
    Template { name: String },
}

/// Which webhook a push arrived on.
pub enum Via<'a> {
    /// The GitHub App's single webhook, naming the pushed repo.
    GitHubApp { repo: &'a str },
    /// The app's own `/hooks/{slug}`.
    AppHook,
}

impl Source {
    /// `(github_repo, gitlab_repo, template)` as stored.
    #[must_use]
    pub fn columns(&self) -> (Option<String>, Option<String>, Option<String>) {
        match self {
            Self::DeployKey => (None, None, None),
            Self::GitHub { repo } => (Some(repo.clone()), None, None),
            Self::GitLab { repo } => (None, Some(repo.clone()), None),
            Self::Template { name } => (None, None, Some(name.clone())),
        }
    }

    /// The URL to clone, or `None` for a deploy key, whose URL the user
    /// gives, and for a template, which has none.
    ///
    /// # Errors
    /// `gitlab_not_connected`, or on database errors.
    pub async fn clone_url(
        &self,
        db: &DatabaseConnection,
        settings: &Settings,
    ) -> Result<Option<String>> {
        Ok(match self {
            Self::DeployKey | Self::Template { .. } => None,
            Self::GitHub { repo } => Some(settings.github_clone_url(repo)),
            Self::GitLab { repo } => {
                let g = gitlab::Model::current(db)
                    .await?
                    .ok_or_else(|| Error::BadRequest("gitlab_not_connected".into()))?;
                Some(gitlab_api::clone_url(&g.base_url, repo))
            }
        })
    }

    /// What git needs to reach the repo: a token for the GitHub App and
    /// GitLab, nothing for a deploy key (`GIT_SSH_COMMAND` picks the key).
    ///
    /// # Errors
    /// When the app's git host is not connected or no token can be had.
    pub async fn git_env(
        &self,
        db: &DatabaseConnection,
        settings: &Settings,
    ) -> Result<Vec<(String, String)>> {
        match self {
            Self::DeployKey | Self::Template { .. } => Ok(vec![]),
            Self::GitHub { .. } => {
                let gh = github::Model::current(db)
                    .await?
                    .ok_or_else(|| Error::BadRequest("github_not_connected".into()))?;
                Ok(github_api::git_auth_env(
                    &settings.github_web,
                    "x-access-token",
                    &github_api::token(settings, &gh).await?,
                ))
            }
            Self::GitLab { .. } => {
                let (g, token) = gitlab_api::connected(db).await?;
                Ok(github_api::git_auth_env(&g.base_url, "oauth2", &token))
            }
        }
    }

    /// Readies a just-created app: a deploy key app gets its key, which the
    /// user adds to the repo before the first deploy; a template gets its
    /// `.env` with fresh passwords and starts at once; a connected app gets
    /// its GitLab webhook if needed and deploys at once. When the webhook is
    /// refused the app is deleted, so nothing half-made stays.
    ///
    /// # Errors
    /// When `ssh-keygen` fails, GitLab refuses the webhook, or the queue fails.
    pub async fn provision(
        &self,
        ctx: &AppContext,
        settings: &Settings,
        app: &apps::Model,
    ) -> Result<()> {
        match self {
            Self::DeployKey => {
                keys::generate(settings, &app.slug).await?;
                return Ok(());
            }
            Self::GitHub { .. } => {}
            Self::Template { name } => {
                let env = crate::data::templates::meta(name)?.env(&app.slug)?;
                std::fs::create_dir_all(&settings.env_dir)?;
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(settings.env_file(&app.slug))?
                    .write_all(env.as_bytes())?;
            }
            Self::GitLab { repo } => {
                let added = async {
                    let (g, token) = gitlab_api::connected(&ctx.db).await?;
                    let url = settings.webhook_url(&app.slug);
                    gitlab_api::add_hook(&g.base_url, &token, repo, &url, &app.webhook_secret).await
                };
                if let Err(e) = added.await {
                    app.clone().delete(&ctx.db).await?;
                    return Err(e);
                }
            }
        }
        deployments::Model::start(ctx, app.id, deployments::Trigger::Manual).await?;
        Ok(())
    }

    /// Undoes `provision` when the app is deleted or changes source: the
    /// deploy key files, or the GitLab webhook. A GitLab that is disconnected,
    /// down or refuses leaves its webhook for the user to remove there, so a
    /// delete that already stopped the app is never blocked halfway.
    ///
    /// # Errors
    /// When a file cannot be removed.
    pub async fn release(
        &self,
        db: &DatabaseConnection,
        settings: &Settings,
        slug: &str,
    ) -> Result<()> {
        match self {
            Self::DeployKey => keys::remove(settings, slug),
            Self::GitHub { .. } | Self::Template { .. } => Ok(()),
            Self::GitLab { repo } => {
                let connected = gitlab::Model::current(db)
                    .await?
                    .is_some_and(|g| g.refresh_token.is_some());
                if !connected {
                    return Ok(());
                }
                let removed = match gitlab_api::connected(db).await {
                    Ok((g, token)) => {
                        let url = settings.webhook_url(slug);
                        gitlab_api::remove_hook(&g.base_url, &token, repo, &url).await
                    }
                    Err(e) => Err(e),
                };
                if let Err(e) = removed {
                    tracing::warn!(slug, error = %e, "gitlab webhook left behind");
                }
                Ok(())
            }
        }
    }

    /// Whether a push on this webhook is meant for an app with this source.
    /// GitHub App apps take pushes only from the GitHub App's webhook, so a
    /// leftover per-app hook does not deploy them twice.
    #[must_use]
    pub fn accepts(&self, via: &Via) -> bool {
        match (self, via) {
            (Self::GitHub { repo }, Via::GitHubApp { repo: pushed }) => {
                repo.eq_ignore_ascii_case(pushed)
            }
            (Self::GitHub { .. } | Self::Template { .. }, Via::AppHook)
            | (_, Via::GitHubApp { .. }) => false,
            (_, Via::AppHook) => true,
        }
    }
}
