use std::sync::LazyLock;

use loco_rs::{hash, prelude::*};
use regex::Regex;
use serde::Deserialize;

pub use super::_entities::apps::{self, ActiveModel, Entity, Model};
pub type Apps = Entity;

const WEBHOOK_SECRET_LENGTH: usize = 40;

// Slugs name directories and compose projects.
static SLUG_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9-]{0,62}$").expect("valid regex"));
// Never starts with `-`, so git cannot read it as an option.
static BRANCH_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_][A-Za-z0-9._/-]{0,199}$").expect("valid regex"));
// https, scp-style ssh, or an absolute local path. Rejects `ext::` and other
// git transports that run commands. Plain http only on loopback, for the E2E's fake GitHub.
static REPO_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(https://[A-Za-z0-9.-]+/[A-Za-z0-9._/-]+|http://127\.0\.0\.1:[0-9]+/[A-Za-z0-9._/-]+|git@[A-Za-z0-9.-]+:[A-Za-z0-9._/-]+|/[A-Za-z0-9._/-]+)$",
    )
    .expect("valid regex")
});
// Lowercase hostname with at least one dot. Nothing else can reach the
// generated Caddyfile, so braces, spaces and newlines cannot inject config.
static DOMAIN_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,63}$").expect("valid regex")
});

#[derive(Debug, Validate, Deserialize)]
pub struct Validator {
    #[validate(regex(path = *SLUG_RE, message = "lowercase letters, digits and dashes"))]
    pub slug: String,
    #[validate(regex(path = *REPO_RE, message = "https URL, git@host:path, or absolute path"))]
    pub repo_url: String,
    #[validate(regex(path = *BRANCH_RE, message = "invalid branch name"))]
    pub branch: String,
    #[validate(length(max = 253), regex(path = *DOMAIN_RE, message = "lowercase domain, like app.example.com"))]
    pub domain: Option<String>,
    #[validate(range(min = 1, max = 65535, message = "1 to 65535"))]
    pub port: Option<i64>,
    #[validate(regex(path = *crate::data::github::REPO_RE, message = "owner/name"))]
    pub github_repo: Option<String>,
    #[validate(regex(path = *crate::data::gitlab::REPO_RE, message = "group/project"))]
    pub gitlab_repo: Option<String>,
}

impl Validatable for ActiveModel {
    fn validator(&self) -> Box<dyn Validate> {
        Box::new(Validator {
            slug: self.slug.as_ref().to_owned(),
            repo_url: self.repo_url.as_ref().to_owned(),
            branch: self.branch.as_ref().to_owned(),
            domain: self.domain.try_as_ref().cloned().flatten(),
            port: self.port.try_as_ref().copied().flatten(),
            github_repo: self.github_repo.try_as_ref().cloned().flatten(),
            gitlab_repo: self.gitlab_repo.try_as_ref().cloned().flatten(),
        })
    }
}

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(self, _db: &C, insert: bool) -> std::result::Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        self.validate()?;
        let mut this = self;
        if insert {
            this.webhook_secret = ActiveValue::Set(hash::random_string(WEBHOOK_SECRET_LENGTH));
        } else if this.updated_at.is_unchanged() {
            this.updated_at = ActiveValue::Set(chrono::Utc::now().into());
        }
        Ok(this)
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateParams {
    pub slug: String,
    /// Filled from `github_repo` or `gitlab_repo` when the app clones through a connection.
    #[serde(default)]
    pub repo_url: String,
    pub branch: String,
    pub github_repo: Option<String>,
    pub gitlab_repo: Option<String>,
}

impl Model {
    /// # Errors
    /// When validation fails or the slug is taken.
    pub async fn create(db: &DatabaseConnection, params: &CreateParams) -> ModelResult<Self> {
        Ok(ActiveModel {
            slug: ActiveValue::set(params.slug.clone()),
            repo_url: ActiveValue::set(params.repo_url.clone()),
            branch: ActiveValue::set(params.branch.clone()),
            github_repo: ActiveValue::set(params.github_repo.clone()),
            gitlab_repo: ActiveValue::set(params.gitlab_repo.clone()),
            https: ActiveValue::set(true),
            // Replaced in `before_save`.
            webhook_secret: ActiveValue::set(String::new()),
            ..Default::default()
        }
        .insert(db)
        .await?)
    }

    /// # Errors
    /// On database errors.
    pub async fn rotate_secret(self, db: &DatabaseConnection) -> ModelResult<Self> {
        let mut am = self.into_active_model();
        am.webhook_secret = ActiveValue::Set(hash::random_string(WEBHOOK_SECRET_LENGTH));
        Ok(am.update(db).await?)
    }

    /// Moves the app from its deploy key to the GitHub App.
    ///
    /// # Errors
    /// On database errors.
    pub async fn use_github(
        self,
        db: &DatabaseConnection,
        repo: String,
        repo_url: String,
    ) -> ModelResult<Self> {
        let mut am = self.into_active_model();
        am.github_repo = ActiveValue::Set(Some(repo));
        am.repo_url = ActiveValue::Set(repo_url);
        Ok(am.update(db).await?)
    }

    /// `owner/name` when `repo_url` points at GitHub.
    #[must_use]
    pub fn github_name(&self) -> Option<String> {
        static RE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"github\.com[:/]([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+?)(\.git)?/?$")
                .expect("valid regex")
        });
        RE.captures(&self.repo_url).map(|c| c[1].to_string())
    }

    /// # Errors
    /// `ModelError::EntityNotFound` when the id does not exist.
    pub async fn find_by_id(db: &DatabaseConnection, id: i64) -> ModelResult<Self> {
        apps::Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or_else(|| ModelError::EntityNotFound)
    }

    /// # Errors
    /// On database errors.
    pub async fn all(db: &DatabaseConnection) -> ModelResult<Vec<Self>> {
        Ok(apps::Entity::find()
            .order_by_asc(apps::Column::Slug)
            .all(db)
            .await?)
    }

    /// # Errors
    /// `ModelError::EntityNotFound` when no app has this slug.
    pub async fn find_by_slug(db: &DatabaseConnection, slug: &str) -> ModelResult<Self> {
        apps::Entity::find()
            .filter(
                model::query::condition()
                    .eq(apps::Column::Slug, slug)
                    .build(),
            )
            .one(db)
            .await?
            .ok_or_else(|| ModelError::EntityNotFound)
    }
}
