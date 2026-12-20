use std::sync::LazyLock;

use loco_rs::{hash, prelude::*};
use regex::Regex;
use serde::Deserialize;

use super::{deployments, source::Source};
use crate::data::settings::Settings;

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
    /// `None` for a template, which has no repo.
    #[validate(regex(path = *REPO_RE, message = "https URL, git@host:path, or absolute path"))]
    pub repo_url: Option<String>,
    #[validate(regex(path = *BRANCH_RE, message = "invalid branch name"))]
    pub branch: Option<String>,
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
        let git = !matches!(self.template.try_as_ref(), Some(Some(_)));
        Box::new(Validator {
            slug: self.slug.as_ref().to_owned(),
            repo_url: git.then(|| self.repo_url.as_ref().to_owned()),
            branch: git.then(|| self.branch.as_ref().to_owned()),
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
    /// Only for a deploy key; a connected source sets its own.
    #[serde(default)]
    pub repo_url: String,
    /// Empty for a template.
    #[serde(default)]
    pub branch: String,
    #[serde(default)]
    pub source: Source,
}

impl Model {
    /// Creates the app and readies its source (see `Source::provision`).
    ///
    /// # Errors
    /// `app_exists`, validation errors, or what `Source::provision` refuses.
    pub async fn create(ctx: &AppContext, params: CreateParams) -> Result<Self> {
        let settings = Settings::from_ctx(ctx)?;
        if Self::find_by_slug(&ctx.db, &params.slug).await.is_ok() {
            return Err(Error::BadRequest(format!("app_exists: {}", params.slug)));
        }
        let repo_url = match params.source.clone_url(&ctx.db, &settings).await? {
            Some(url) => url,
            None => params.repo_url,
        };
        if let Source::Template { name } = &params.source {
            crate::data::templates::compose(name)?;
        }
        let (github_repo, gitlab_repo, template) = params.source.columns();
        let app = ActiveModel {
            slug: ActiveValue::set(params.slug),
            repo_url: ActiveValue::set(repo_url),
            branch: ActiveValue::set(params.branch),
            github_repo: ActiveValue::set(github_repo),
            gitlab_repo: ActiveValue::set(gitlab_repo),
            template: ActiveValue::set(template),
            https: ActiveValue::set(true),
            // Replaced in `before_save`.
            webhook_secret: ActiveValue::set(String::new()),
            ..Default::default()
        }
        .insert(&ctx.db)
        .await?;
        if let Err(e) = params.source.provision(ctx, &settings, &app).await {
            // Undo the half-made app, so the slug is free to retry.
            let _ = params.source.release(&ctx.db, &settings, &app.slug).await;
            let _ = std::fs::remove_file(settings.env_file(&app.slug));
            deployments::Entity::delete_many()
                .filter(deployments::deployments::Column::AppId.eq(app.id))
                .exec(&ctx.db)
                .await?;
            app.delete(&ctx.db).await?;
            return Err(e);
        }
        Ok(app)
    }

    #[must_use]
    pub fn source(&self) -> Source {
        match (&self.github_repo, &self.gitlab_repo, &self.template) {
            (Some(repo), _, _) => Source::GitHub { repo: repo.clone() },
            (None, Some(repo), _) => Source::GitLab { repo: repo.clone() },
            (None, None, Some(name)) => Source::Template { name: name.clone() },
            (None, None, None) => Source::DeployKey,
        }
    }

    /// Moves the app to another source and releases the old one's leftovers.
    ///
    /// # Errors
    /// On database errors, or what `Source::release` refuses.
    pub async fn set_source(
        self,
        db: &DatabaseConnection,
        settings: &Settings,
        source: Source,
    ) -> Result<Self> {
        let old = self.source();
        let repo_url = source.clone_url(db, settings).await?;
        let (github_repo, gitlab_repo, template) = source.columns();
        let mut am = self.into_active_model();
        am.github_repo = ActiveValue::Set(github_repo);
        am.gitlab_repo = ActiveValue::Set(gitlab_repo);
        am.template = ActiveValue::Set(template);
        if let Some(url) = repo_url {
            am.repo_url = ActiveValue::Set(url);
        }
        let app = am.update(db).await?;
        old.release(db, settings, &app.slug).await?;
        Ok(app)
    }

    /// Whether a push to `git_ref` is on the app's branch.
    #[must_use]
    pub fn tracks(&self, git_ref: &str) -> bool {
        git_ref.strip_prefix("refs/heads/") == Some(self.branch.as_str())
    }

    /// # Errors
    /// On database errors.
    pub async fn rotate_secret(self, db: &DatabaseConnection) -> ModelResult<Self> {
        let mut am = self.into_active_model();
        am.webhook_secret = ActiveValue::Set(hash::random_string(WEBHOOK_SECRET_LENGTH));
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

    /// Stops the app's containers and deletes everything Tatu keeps for it:
    /// its Caddy site, code, `.env`, deploy key, deploy logs and rows. Named
    /// volumes go only with `volumes`; `external: true` volumes always stay.
    /// Holds the deploy lock so no deploy runs meanwhile.
    ///
    /// # Errors
    /// When a deploy is queued or running, or `docker compose down` fails. Nothing
    /// is deleted then, so it can be retried.
    pub async fn remove(self, ctx: &AppContext, settings: &Settings, volumes: bool) -> Result<()> {
        let app = self;
        let db = &ctx.db;
        let mine =
            deployments::Entity::find().filter(deployments::deployments::Column::AppId.eq(app.id));
        if deployments::Model::active_for(db, app.id).await? {
            return Err(Error::BadRequest(
                "deploy em andamento. Espere terminar.".into(),
            ));
        }
        let _guard = deployments::DEPLOY_LOCK.lock().await;

        crate::data::runtime::down(&app.slug, volumes).await?;

        let others: Vec<_> = Self::all(db)
            .await?
            .into_iter()
            .filter(|a| a.id != app.id)
            .collect();
        crate::data::caddy::apply(
            settings,
            &crate::data::caddy::render(ctx, settings, &others),
        )
        .await?;

        let ids: Vec<i64> = mine.all(db).await?.into_iter().map(|d| d.id).collect();
        app.source().release(db, settings, &app.slug).await?;
        let mut files = vec![
            settings.env_file(&app.slug),
            settings.generated_compose(&app.slug),
            settings.pinned_compose(&app.slug),
        ];
        files.extend(ids.iter().map(|id| settings.log_file(*id)));
        for f in files {
            match std::fs::remove_file(f) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
        match std::fs::remove_dir_all(settings.apps_dir.join(&app.slug)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }

        deployments::Entity::delete_many()
            .filter(deployments::deployments::Column::AppId.eq(app.id))
            .exec(db)
            .await?;
        app.into_active_model().delete(db).await?;
        Ok(())
    }
}
