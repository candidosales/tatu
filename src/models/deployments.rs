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
pub const TRIGGER_MCP: &str = "mcp";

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

/// Stops the app's containers and deletes everything Tatu keeps for it:
/// its Caddy site, code, `.env`, deploy key, deploy logs and rows. Named
/// volumes go only with `volumes`; `external: true` volumes always stay.
/// Holds the deploy lock so no deploy runs meanwhile.
///
/// # Errors
/// When a deploy is queued or running, or `docker compose down` fails. Nothing
/// is deleted then, so it can be retried.
pub async fn remove_app(
    ctx: &loco_rs::app::AppContext,
    settings: &Settings,
    app: apps::Model,
    volumes: bool,
) -> Result<()> {
    let db = &ctx.db;
    let mine = deployments::Entity::find().filter(deployments::Column::AppId.eq(app.id));
    let active = mine
        .clone()
        .filter(deployments::Column::Status.is_in([QUEUED, RUNNING]))
        .count(db)
        .await?;
    if active > 0 {
        return Err(Error::BadRequest(
            "deploy em andamento. Espere terminar.".into(),
        ));
    }
    let _guard = DEPLOY_LOCK.lock().await;

    let mut down = vec![
        "compose",
        "-p",
        &app.slug,
        "down",
        "--rmi",
        "local",
        "--remove-orphans",
    ];
    if volumes {
        down.push("--volumes");
    }
    let out = tokio::process::Command::new("docker")
        .args(&down)
        .output()
        .await?;
    if !out.status.success() {
        return Err(Error::BadRequest(format!(
            "docker compose down falhou: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }

    let others: Vec<_> = apps::Model::all(db)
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
    let key = settings.key_file(&app.slug);
    let mut files = vec![
        settings.env_file(&app.slug),
        settings.generated_compose(&app.slug),
        key.with_extension("pub"),
        key,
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
        .filter(deployments::Column::AppId.eq(app.id))
        .exec(db)
        .await?;
    app.into_active_model().delete(db).await?;
    Ok(())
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
    #[allow(clippy::too_many_lines)] // one deploy, step by step: deploy, crash check, rollback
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
        let generated = settings.generated_compose(&app.slug);
        let (dir, env, gen) = (utf8(&app_dir)?, utf8(&env_file)?, utf8(&generated)?);
        let (branch, repo, slug) = (&app.branch, &app.repo_url, &app.slug);
        let steps: Vec<Vec<&str>> = if app_dir.join(".git").exists() {
            vec![
                // By URL, not `origin`: the repo URL changes when an app moves to the GitHub App.
                vec!["git", "-C", &dir, "fetch", repo, "--", branch],
                vec!["git", "-C", &dir, "reset", "--hard", "FETCH_HEAD"],
            ]
        } else {
            vec![vec!["git", "clone", "--branch", branch, "--", repo, &dir]]
        };

        let ssh = crate::data::keys::git_ssh(settings, slug);
        let git_env = match crate::data::github::git_env_for(db, settings, &app).await {
            Ok(env) => env,
            Err(e) => {
                writeln!(&log, "git auth: {e}")?;
                return Ok(deployment
                    .into_active_model()
                    .finish(db, false, None)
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
                    .status()
                    .await;
                if !matches!(status, Ok(s) if s.success()) {
                    match &status {
                        Ok(s) => writeln!(&log, "step failed: {s}")?,
                        Err(e) => writeln!(&log, "step failed: {e}")?,
                    }
                    return Ok(false);
                }
            }
            Ok(true)
        };
        // The repo's own Compose file, or one written here for a lone Dockerfile.
        let up = async || -> Result<bool> {
            let mut argv = vec![
                "docker",
                "compose",
                "--project-directory",
                &dir,
                "-p",
                slug,
                "--env-file",
                &env,
            ];
            let has_compose = [
                "compose.yaml",
                "compose.yml",
                "docker-compose.yaml",
                "docker-compose.yml",
            ]
            .iter()
            .any(|f| app_dir.join(f).exists());
            if !has_compose {
                if !app_dir.join("Dockerfile").exists() {
                    writeln!(&log, "no compose file or Dockerfile in the repository")?;
                    return Ok(false);
                }
                std::fs::write(&generated, dockerfile_compose(&dir, &env, app.port))?;
                writeln!(
                    &log,
                    "no compose file: building the Dockerfile as service \"app\""
                )?;
                argv.extend(["-f", &gen]);
            }
            argv.extend([
                "up",
                "-d",
                "--build",
                "--remove-orphans",
                // Fails when a container exits or turns unhealthy instead of staying up.
                "--wait",
                "--wait-timeout",
                "60",
            ]);
            run_steps(&[argv]).await
        };
        let mut ok = run_steps(&steps).await? && up().await?;
        if ok {
            // `--wait` passes a crash loop that is up at that instant: give it time to crash.
            let before = containers(slug).await;
            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
            for (name, restarts, status, code) in containers(slug).await {
                let restarted = before.iter().any(|(n, r, ..)| *n == name && *r < restarts);
                if restarted || (status == "exited" && code != "0") {
                    writeln!(&log, "{name} crashed after start: {status} (exit {code})")?;
                    ok = false;
                }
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

        if !ok {
            let last_good = deployments::Entity::find()
                .filter(deployments::Column::AppId.eq(app.id))
                .filter(deployments::Column::Status.eq(SUCCESS))
                .filter(deployments::Column::Commit.is_not_null())
                .order_by_desc(deployments::Column::Id)
                .one(db)
                .await?
                .and_then(|d| d.commit);
            if let Some(good) = last_good {
                let short = &good[..good.len().min(7)];
                writeln!(&log, "rolling back to {short}")?;
                let reset = vec!["git", "-C", &dir, "reset", "--hard", &good];
                let back = run_steps(&[reset]).await? && up().await?;
                writeln!(
                    &log,
                    "rollback to {short}: {}",
                    if back { "ok" } else { "failed" }
                )?;
            }
        }

        Ok(deployment
            .into_active_model()
            .finish(db, ok, commit)
            .await?)
    }
}

/// `(service, restart count, status, exit code)` of each container of the app.
async fn containers(slug: &str) -> Vec<(String, u64, String, String)> {
    let Ok(ids) = tokio::process::Command::new("docker")
        .args(["compose", "-p", slug, "ps", "-aq"])
        .output()
        .await
    else {
        return vec![];
    };
    let ids = String::from_utf8_lossy(&ids.stdout);
    if ids.trim().is_empty() {
        return vec![];
    }
    let Ok(out) = tokio::process::Command::new("docker")
        .args([
            "inspect",
            "--format",
            r#"{{index .Config.Labels "com.docker.compose.service"}} {{.RestartCount}} {{.State.Status}} {{.State.ExitCode}}"#,
        ])
        .args(ids.split_whitespace())
        .output()
        .await
    else {
        return vec![];
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut f = l.split(' ');
            Some((
                f.next()?.to_string(),
                f.next()?.parse().ok()?,
                f.next()?.to_string(),
                f.next()?.to_string(),
            ))
        })
        .collect()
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
