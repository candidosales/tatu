use std::{io::Write, os::unix::fs::OpenOptionsExt};

use loco_rs::prelude::*;

use super::apps;
use crate::data::settings::Settings;

pub use super::_entities::deployments::{self, ActiveModel, Entity, Model};
pub type Deployments = Entity;

pub const QUEUED: &str = "queued";
pub const RUNNING: &str = "running";
pub const SUCCESS: &str = "success";
pub const FAILED: &str = "failed";

pub const TRIGGER_PUSH: &str = "push";
pub const TRIGGER_MANUAL: &str = "manual";

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(self, _db: &C, insert: bool) -> std::result::Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        if !insert && self.updated_at.is_unchanged() {
            let mut this = self;
            this.updated_at = ActiveValue::Set(chrono::Utc::now().into());
            Ok(this)
        } else {
            Ok(self)
        }
    }
}

impl Model {
    /// # Errors
    /// On database errors.
    pub async fn enqueue(db: &DatabaseConnection, app_id: i64, trigger: &str) -> ModelResult<Self> {
        Ok(ActiveModel {
            app_id: ActiveValue::set(app_id),
            trigger: ActiveValue::set(trigger.to_string()),
            status: ActiveValue::set(QUEUED.to_string()),
            ..Default::default()
        }
        .insert(db)
        .await?)
    }

    /// # Errors
    /// `ModelError::EntityNotFound` when the id does not exist.
    pub async fn find_by_id(db: &DatabaseConnection, id: i64) -> ModelResult<Self> {
        deployments::Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or_else(|| ModelError::EntityNotFound)
    }

    /// Newest first.
    ///
    /// # Errors
    /// On database errors.
    pub async fn recent_for_app(
        db: &DatabaseConnection,
        app_id: i64,
        limit: u64,
    ) -> ModelResult<Vec<Self>> {
        Ok(deployments::Entity::find()
            .filter(deployments::Column::AppId.eq(app_id))
            .order_by_desc(deployments::Column::Id)
            .limit(limit)
            .all(db)
            .await?)
    }

    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.status == SUCCESS || self.status == FAILED
    }
}

impl ActiveModel {
    /// # Errors
    /// On database errors.
    pub async fn start(mut self, db: &DatabaseConnection) -> ModelResult<Model> {
        self.status = ActiveValue::Set(RUNNING.to_string());
        self.started_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
        Ok(self.update(db).await?)
    }

    /// # Errors
    /// On database errors.
    pub async fn finish(
        mut self,
        db: &DatabaseConnection,
        ok: bool,
        commit: Option<String>,
    ) -> ModelResult<Model> {
        self.status = ActiveValue::Set(if ok { SUCCESS } else { FAILED }.to_string());
        self.commit = ActiveValue::Set(commit);
        self.finished_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
        Ok(self.update(db).await?)
    }
}

// ponytail: one deploy at a time across all apps, in this process. Per-app
// locks if parallel deploys ever matter. The `deploy` task runs in its own
// process and is not covered.
static DEPLOY_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

impl Model {
    /// Fetch the app's configured branch, build and start it with compose.
    /// Output goes to `<logs_dir>/<id>.log`. The deployment ends as
    /// `success` or `failed`; only infrastructure errors return `Err`.
    ///
    /// # Errors
    /// On database errors or when the log file cannot be created.
    pub async fn run(db: &DatabaseConnection, settings: &Settings, id: i64) -> Result<Self> {
        let _guard = DEPLOY_LOCK.lock().await;
        let deployment = Self::find_by_id(db, id).await?;
        let app = apps::Model::find_by_id(db, deployment.app_id).await?;
        let deployment = deployment.into_active_model().start(db).await?;

        for dir in [&settings.apps_dir, &settings.logs_dir, &settings.env_dir] {
            std::fs::create_dir_all(dir)?;
        }
        let log = std::fs::File::create(settings.log_file(id))?;
        let app_dir = settings.apps_dir.join(&app.slug);
        let env_file = settings.env_file(&app.slug);
        if !env_file.exists() {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&env_file)?;
        }

        let utf8 = |p: &std::path::Path| {
            p.to_str()
                .map(ToOwned::to_owned)
                .ok_or_else(|| Error::string("tatu paths must be UTF-8"))
        };
        let (dir, env) = (utf8(&app_dir)?, utf8(&env_file)?);
        let (branch, repo, slug) = (&app.branch, &app.repo_url, &app.slug);
        let mut steps: Vec<Vec<&str>> = if app_dir.join(".git").exists() {
            vec![
                // By URL, not `origin`: the repo URL changes when an app moves to the GitHub App.
                vec!["git", "-C", &dir, "fetch", repo, "--", branch],
                vec!["git", "-C", &dir, "reset", "--hard", "FETCH_HEAD"],
            ]
        } else {
            vec![vec!["git", "clone", "--branch", branch, "--", repo, &dir]]
        };
        steps.push(vec![
            "docker",
            "compose",
            "--project-directory",
            &dir,
            "-p",
            slug,
            "--env-file",
            &env,
            "up",
            "-d",
            "--build",
            "--remove-orphans",
        ]);

        let ssh = crate::data::keys::git_ssh(settings, slug);
        let git_env = match crate::data::github::git_env_for(db, settings, &app).await {
            Ok(env) => env,
            Err(e) => {
                writeln!(&log, "GitHub App: {e}")?;
                return Ok(deployment
                    .into_active_model()
                    .finish(db, false, None)
                    .await?);
            }
        };

        let mut ok = true;
        for argv in &steps {
            writeln!(&log, "$ {}", argv.join(" "))?;
            let mut cmd = tokio::process::Command::new(argv[0]);
            if argv[0] == "git" {
                cmd.env("GIT_SSH_COMMAND", &ssh)
                    .envs(git_env.iter().cloned());
            }
            let status = cmd
                .args(&argv[1..])
                .stdin(std::process::Stdio::null())
                .stdout(log.try_clone()?)
                .stderr(log.try_clone()?)
                .status()
                .await;
            if !matches!(status, Ok(s) if s.success()) {
                match &status {
                    Ok(s) => writeln!(&log, "step failed: {s}")?,
                    Err(e) => writeln!(&log, "step failed: {e}")?,
                }
                ok = false;
                break;
            }
        }

        let commit = tokio::process::Command::new("git")
            .arg("-C")
            .arg(&app_dir)
            .args(["rev-parse", "HEAD"])
            .output()
            .await
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());

        Ok(deployment
            .into_active_model()
            .finish(db, ok, commit)
            .await?)
    }
}
