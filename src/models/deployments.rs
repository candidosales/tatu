use std::{io::Write, os::unix::fs::OpenOptionsExt};

use loco_rs::prelude::*;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::apps;
use crate::{
    data::{runtime, settings::Settings},
    workers::deploy::{DeployWorker, DeployWorkerArgs},
};

pub use super::_entities::deployments::{self, ActiveModel, Entity, Model};
pub type Deployments = Entity;

/// Where a Deployment is. Stored as its lowercase name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub enum Status {
    Queued,
    Running,
    Success,
    Failed,
}

impl Status {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Success => "success",
            Self::Failed => "failed",
        }
    }

    #[must_use]
    pub const fn is_finished(self) -> bool {
        matches!(self, Self::Success | Self::Failed)
    }
}

/// What started a Deployment. Stored as its lowercase name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub enum Trigger {
    Push,
    Manual,
    Mcp,
}

impl Trigger {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Push => "push",
            Self::Manual => "manual",
            Self::Mcp => "mcp",
        }
    }
}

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
    /// Records a queued deployment and hands it to the deploy queue. The one
    /// way in for HTTP, webhooks, MCP and new apps.
    ///
    /// # Errors
    /// On database or queue errors.
    pub async fn start(ctx: &AppContext, app_id: i64, trigger: Trigger) -> Result<Self> {
        // A queued deploy fetches the branch when it runs, so a push burst needs only one.
        if let Some(d) = deployments::Entity::find()
            .filter(deployments::Column::AppId.eq(app_id))
            .filter(deployments::Column::Status.eq(Status::Queued.as_str()))
            .one(&ctx.db)
            .await?
        {
            return Ok(d);
        }
        let d = Self::enqueue(&ctx.db, app_id, trigger).await?;
        DeployWorker::perform_later(
            ctx,
            DeployWorkerArgs {
                deployment_id: d.id,
            },
        )
        .await?;
        Ok(d)
    }

    /// Records a queued deployment without queueing it. Only the `deploy`
    /// task uses this directly: it runs the deploy itself, in the foreground,
    /// because a job queued from that process would die with it.
    ///
    /// # Errors
    /// On database errors.
    pub async fn enqueue(
        db: &DatabaseConnection,
        app_id: i64,
        trigger: Trigger,
    ) -> ModelResult<Self> {
        Ok(ActiveModel {
            app_id: ActiveValue::set(app_id),
            trigger: ActiveValue::set(trigger.as_str().to_string()),
            status: ActiveValue::set(Status::Queued.as_str().to_string()),
            ..Default::default()
        }
        .insert(db)
        .await?)
    }

    /// Marks deployments left queued or running by a stopped Tatu as failed.
    /// Their jobs lived in that process and are gone. Call once at startup.
    ///
    /// # Errors
    /// On database errors.
    pub async fn fail_interrupted(db: &DatabaseConnection, settings: &Settings) -> Result<()> {
        let stuck = deployments::Entity::find()
            .filter(
                deployments::Column::Status
                    .is_in([Status::Queued.as_str(), Status::Running.as_str()]),
            )
            .all(db)
            .await?;
        for d in stuck {
            if let Ok(mut log) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(settings.log_file(d.id))
            {
                writeln!(log, "interrupted: Tatu restarted during this deploy")?;
            }
            d.into_active_model().set_finished(db, false, None).await?;
        }
        Ok(())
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

    /// Rows are only ever written through `Status`, so an unknown value
    /// cannot occur; it reads as `Failed`.
    #[must_use]
    pub fn status(&self) -> Status {
        match self.status.as_str() {
            "queued" => Status::Queued,
            "running" => Status::Running,
            "success" => Status::Success,
            _ => Status::Failed,
        }
    }

    /// Rows are only ever written through `Trigger`; an unknown value reads as `Manual`.
    #[must_use]
    pub fn trigger(&self) -> Trigger {
        match self.trigger.as_str() {
            "push" => Trigger::Push,
            "mcp" => Trigger::Mcp,
            _ => Trigger::Manual,
        }
    }

    /// Whether the app has a deployment queued or running.
    ///
    /// # Errors
    /// On database errors.
    pub async fn active_for(db: &DatabaseConnection, app_id: i64) -> ModelResult<bool> {
        // A `running` row older than any deploy can take was left by a killed
        // `deploy` task; the server only sweeps those when it restarts.
        let stale = chrono::Utc::now() - chrono::Duration::hours(2);
        Ok(deployments::Entity::find()
            .filter(deployments::Column::AppId.eq(app_id))
            .filter(
                Condition::any()
                    .add(deployments::Column::Status.eq(Status::Queued.as_str()))
                    .add(
                        Condition::all()
                            .add(deployments::Column::Status.eq(Status::Running.as_str()))
                            .add(deployments::Column::StartedAt.gt(stale)),
                    ),
            )
            .count(db)
            .await?
            > 0)
    }
}

// Only `run` and `fail_interrupted` move a deployment between states.
impl ActiveModel {
    async fn set_running(mut self, db: &DatabaseConnection) -> ModelResult<Model> {
        self.status = ActiveValue::Set(Status::Running.as_str().to_string());
        self.started_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
        Ok(self.update(db).await?)
    }

    async fn set_finished(
        mut self,
        db: &DatabaseConnection,
        ok: bool,
        commit: Option<String>,
    ) -> ModelResult<Model> {
        let status = if ok { Status::Success } else { Status::Failed };
        self.status = ActiveValue::Set(status.as_str().to_string());
        self.commit = ActiveValue::Set(commit);
        self.finished_at = ActiveValue::Set(Some(chrono::Utc::now().into()));
        Ok(self.update(db).await?)
    }
}

// ponytail: one deploy at a time across all apps, in this process. Per-app
// locks if parallel deploys ever matter. The `deploy` task runs in its own
// process and is not covered.
pub(crate) static DEPLOY_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

impl Model {
    /// Fetch the app's configured branch, build and start it with compose.
    /// Output goes to `<logs_dir>/<id>.log`. The deployment ends as
    /// `success` or `failed`, also when a step errors (full disk, say): the
    /// error goes to the log, so the row never stays `running`.
    ///
    /// # Errors
    /// When the database cannot record the failure either.
    pub async fn run(db: &DatabaseConnection, settings: &Settings, id: i64) -> Result<Self> {
        let _guard = DEPLOY_LOCK.lock().await;
        let err = match Self::execute(db, settings, id).await {
            Ok(d) => return Ok(d),
            Err(e) => e,
        };
        if let Ok(mut log) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(settings.log_file(id))
        {
            let _ = writeln!(log, "deploy error: {err}");
        }
        let d = Self::find_by_id(db, id).await.map_err(|_| err)?;
        Ok(d.into_active_model().set_finished(db, false, None).await?)
    }

    #[allow(clippy::too_many_lines)] // one deploy, step by step: deploy, crash check, rollback
    async fn execute(db: &DatabaseConnection, settings: &Settings, id: i64) -> Result<Self> {
        let deployment = Self::find_by_id(db, id).await?;
        let app = apps::Model::find_by_id(db, deployment.app_id).await?;
        let deployment = deployment.into_active_model().set_running(db).await?;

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
        let generated = settings.generated_compose(&app.slug);
        let (dir, env, gen) = (utf8(&app_dir)?, utf8(&env_file)?, utf8(&generated)?);
        let (branch, repo, slug) = (&app.branch, &app.repo_url, &app.slug);
        let template = app.template.as_deref();
        let steps: Vec<Vec<&str>> = if template.is_some() {
            std::fs::create_dir_all(&app_dir)?;
            vec![]
        } else if app_dir.join(".git").exists() {
            vec![
                // By URL, not `origin`: the repo URL changes when an app moves to the GitHub App.
                vec!["git", "-C", &dir, "fetch", repo, "--", branch],
                vec!["git", "-C", &dir, "reset", "--hard", "FETCH_HEAD"],
            ]
        } else {
            vec![vec!["git", "clone", "--branch", branch, "--", repo, &dir]]
        };

        let ssh = crate::data::keys::git_ssh(settings, slug);
        let git_env = match app.source().git_env(db, settings).await {
            Ok(env) => env,
            Err(e) => {
                writeln!(&log, "git auth: {e}")?;
                return Ok(deployment
                    .into_active_model()
                    .set_finished(db, false, None)
                    .await?);
            }
        };

        let run_steps = async |steps: &[Vec<&str>]| -> Result<bool> {
            for argv in steps {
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
                    .kill_on_drop(true)
                    .status();
                // A hung fetch would hold DEPLOY_LOCK for every app.
                match tokio::time::timeout(std::time::Duration::from_mins(10), status).await {
                    Ok(Ok(s)) if s.success() => {}
                    Ok(Ok(s)) => {
                        writeln!(&log, "step failed: {s}")?;
                        return Ok(false);
                    }
                    Ok(Err(e)) => {
                        writeln!(&log, "step failed: {e}")?;
                        return Ok(false);
                    }
                    Err(_) => {
                        writeln!(&log, "step failed: timed out after 10 min")?;
                        return Ok(false);
                    }
                }
            }
            Ok(true)
        };
        // A template's file, the repo's own Compose file, or one written here for a
        // lone Dockerfile. With `pinned` (service, image tag) pairs, those services
        // start from the tagged images and nothing builds.
        let pinned_file = utf8(&settings.pinned_compose(slug))?;
        let up = async |pinned: &[(String, String)]| -> Result<bool> {
            runtime::network().await;
            let mut files: Vec<String> = vec![];
            if let Some(id) = template {
                std::fs::write(&generated, crate::data::templates::compose(id)?)?;
                files.push(gen.clone());
            } else if let Some(name) = [
                "compose.yaml",
                "compose.yml",
                "docker-compose.yaml",
                "docker-compose.yml",
            ]
            .into_iter()
            .find(|f| app_dir.join(f).exists())
            {
                files.push(utf8(&app_dir.join(name))?);
                // `-f` turns off Compose's own lookup, which also reads `<name>.override.<ext>`.
                let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
                let over = app_dir.join(format!("{stem}.override.{ext}"));
                if over.exists() {
                    files.push(utf8(&over)?);
                }
            } else {
                if !app_dir.join("Dockerfile").exists() {
                    writeln!(&log, "no compose file or Dockerfile in the repository")?;
                    return Ok(false);
                }
                std::fs::write(&generated, dockerfile_compose(&dir, &env, app.port))?;
                writeln!(
                    &log,
                    "no compose file: building the Dockerfile as service \"app\""
                )?;
                files.push(gen.clone());
            }
            if !pinned.is_empty() {
                let services: serde_json::Map<String, serde_json::Value> = pinned
                    .iter()
                    .map(|(svc, tag)| (svc.clone(), serde_json::json!({ "image": tag })))
                    .collect();
                std::fs::write(
                    &pinned_file,
                    serde_json::json!({ "services": services }).to_string(),
                )?;
                files.push(pinned_file.clone());
            }
            let files: Vec<&str> = files.iter().map(String::as_str).collect();
            runtime::up(slug, &dir, &env, &files, pinned.is_empty(), &log).await
        };
        // `--wait` passes a crash loop that is up at that instant: give it time to
        // crash. Returns the services that crashed.
        let crashed = async || -> Result<Vec<String>> {
            let before = runtime::services(slug).await;
            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
            let mut crashed = vec![];
            for c in runtime::services(slug).await {
                let restarted = before
                    .iter()
                    .any(|b| b.name == c.name && b.restarts < c.restarts);
                if restarted || c.exit_code.is_some() {
                    let code = c.exit_code.unwrap_or_default();
                    writeln!(
                        &log,
                        "{} crashed after start: {} (exit {code})",
                        c.service, c.state
                    )?;
                    crashed.push(c.service);
                }
            }
            Ok(crashed)
        };
        let mut ok = run_steps(&steps).await? && up(&[]).await?;
        let mut failed = vec![];
        if ok {
            failed = crashed().await?;
            ok = failed.is_empty();
        }
        if !ok {
            // Their output, before a rollback replaces the containers.
            failed.extend(
                runtime::services(slug)
                    .await
                    .into_iter()
                    .filter(|c| {
                        c.exit_code.is_some()
                            || c.state == "restarting"
                            || c.health.as_deref() == Some("unhealthy")
                    })
                    .map(|c| c.service),
            );
            failed.sort();
            failed.dedup();
            for svc in &failed {
                let logs = vec![
                    "docker",
                    "compose",
                    "-p",
                    slug,
                    "logs",
                    "--no-color",
                    "--tail",
                    "50",
                    "--",
                    svc,
                ];
                run_steps(&[logs]).await?;
            }
        }

        let commit = if template.is_some() {
            None
        } else {
            tokio::process::Command::new("git")
                .arg("-C")
                .arg(&app_dir)
                .args(["rev-parse", "HEAD"])
                .output()
                .await
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        };

        if !ok {
            let last_good = deployments::Entity::find()
                .filter(deployments::Column::AppId.eq(app.id))
                .filter(deployments::Column::Status.eq(Status::Success.as_str()))
                .filter(deployments::Column::Commit.is_not_null())
                .order_by_desc(deployments::Column::Id)
                .one(db)
                .await?
                .and_then(|d| d.commit);
            if let Some(good) = last_good {
                let short = &good[..good.len().min(7)];
                // Images tagged when `good` deployed: no rebuild that could fail now.
                let pinned: Vec<(String, String)> = runtime::pins(slug)
                    .await
                    .into_iter()
                    .filter_map(|tag| {
                        let (svc, _) = tag.split_once(':')?.1.rsplit_once('-')?;
                        let svc = svc.to_owned();
                        (runtime::pin_tag(slug, &svc, &good) == tag).then_some((svc, tag))
                    })
                    .collect();
                let how = if pinned.is_empty() {
                    "rebuilding it"
                } else {
                    "from its pinned images"
                };
                writeln!(&log, "rolling back to {short}, {how}")?;
                let reset = vec!["git", "-C", &dir, "reset", "--hard", &good];
                let back =
                    run_steps(&[reset]).await? && up(&pinned).await? && crashed().await?.is_empty();
                writeln!(
                    &log,
                    "rollback to {short}: {}",
                    if back { "ok" } else { "failed" }
                )?;
            }
        }

        if let (true, Some(commit)) = (ok, &commit) {
            // Pin this version for a later rollback, drop older pins, then the
            // images and build cache nothing uses any more.
            let mut steps: Vec<Vec<String>> = vec![];
            let mut pinned: Vec<String> = vec![];
            for c in runtime::services(slug).await {
                if !pinned.contains(&c.service) {
                    let tag = runtime::pin_tag(slug, &c.service, commit);
                    steps.push(vec!["docker".into(), "tag".into(), c.image, tag.clone()]);
                    pinned.push(tag);
                }
            }
            let stale: Vec<String> = runtime::pins(slug)
                .await
                .into_iter()
                .filter(|t| !pinned.contains(t))
                .collect();
            if !stale.is_empty() {
                steps.push([vec!["docker".into(), "rmi".into()], stale].concat());
            }
            steps.push(["docker", "image", "prune", "-f"].map(Into::into).to_vec());
            steps.push(
                ["docker", "builder", "prune", "-f", "--filter", "until=168h"]
                    .map(Into::into)
                    .to_vec(),
            );
            // One at a time: a failed step is logged and the rest still run.
            for step in &steps {
                run_steps(&[step.iter().map(String::as_str).collect()]).await?;
            }
        }

        Ok(deployment
            .into_active_model()
            .set_finished(db, ok, commit)
            .await?)
    }
}

/// Compose file for a repo that has a Dockerfile and no Compose file: one
/// service, `app`, listening on the app's port. JSON is valid YAML.
fn dockerfile_compose(dir: &str, env: &str, port: Option<i64>) -> String {
    let mut app = serde_json::json!({
        "build": dir,
        "env_file": [env],
        "restart": "unless-stopped",
    });
    if let Some(port) = port {
        app["environment"] = serde_json::json!({ "PORT": port.to_string() });
        app["ports"] = serde_json::json!([format!("127.0.0.1:{port}:{port}")]);
    }
    serde_json::json!({ "services": { "app": app } }).to_string()
}
