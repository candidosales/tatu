//! An App's Runtime: the containers of its Compose project, named after the
//! slug. Every docker call about one App's containers goes through here.
use std::{io::Write, process::Stdio};

use futures_util::{Stream, StreamExt};
use loco_rs::prelude::*;
use serde::Deserialize;
use tokio::io::AsyncBufReadExt;

/// One container of the app.
#[derive(Debug, Clone)]
pub struct Container {
    pub service: String,
    pub name: String,
    /// Docker's state: `running`, `exited`, `restarting`, …
    pub state: String,
    /// Set when the container exited with a nonzero code.
    pub exit_code: Option<i32>,
    pub restarts: u64,
    /// The first port published on the host.
    pub port: Option<u16>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Inspect {
    name: String,
    restart_count: u64,
    state: InspectState,
    config: InspectConfig,
    network_settings: InspectNetwork,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct InspectState {
    status: String,
    exit_code: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct InspectConfig {
    #[serde(default)]
    labels: std::collections::BTreeMap<String, String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct InspectNetwork {
    #[serde(default)]
    ports: std::collections::BTreeMap<String, Option<Vec<Binding>>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Binding {
    host_port: String,
}

/// Every container of the app, stopped ones included, sorted by service
/// then name. Empty when docker is unreachable or nothing was ever started.
pub async fn services(slug: &str) -> Vec<Container> {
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
        .arg("inspect")
        .args(ids.split_whitespace())
        .output()
        .await
    else {
        return vec![];
    };
    let mut all: Vec<Container> = serde_json::from_slice::<Vec<Inspect>>(&out.stdout)
        .unwrap_or_default()
        .into_iter()
        .map(|i| Container {
            service: i
                .config
                .labels
                .get("com.docker.compose.service")
                .cloned()
                .unwrap_or_default(),
            name: i.name.trim_start_matches('/').to_string(),
            exit_code: (i.state.status == "exited" && i.state.exit_code != 0)
                .then_some(i.state.exit_code),
            state: i.state.status,
            restarts: i.restart_count,
            port: i
                .network_settings
                .ports
                .into_values()
                .flatten()
                .flatten()
                .find_map(|b| b.host_port.parse().ok()),
        })
        .collect();
    all.sort_by(|a, b| (&a.service, &a.name).cmp(&(&b.service, &b.name)));
    all
}

/// The app's container output, or one service's: the last `tail` lines, then
/// new ones while `follow`. Each line reads `service-1  | <RFC 3339 time> <message>`.
/// Dropping the stream kills `docker compose logs`.
///
/// # Errors
/// When docker cannot be started.
///
/// # Panics
/// Never: both pipes are requested above.
pub fn logs(
    slug: &str,
    service: Option<&str>,
    tail: u32,
    follow: bool,
) -> Result<impl Stream<Item = String> + Send + 'static> {
    let tail = tail.to_string();
    let mut child = tokio::process::Command::new("docker")
        .args(["compose", "-p", slug, "logs", "--tail", &tail])
        .args(follow.then_some("--follow"))
        .args(["--no-color", "--timestamps", "--"])
        .args(service)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let lines = |r: Box<dyn tokio::io::AsyncRead + Send + Unpin>| {
        futures_util::stream::unfold(tokio::io::BufReader::new(r).lines(), |mut l| async move {
            l.next_line().await.ok().flatten().map(|s| (s, l))
        })
    };
    let out = lines(Box::new(child.stdout.take().expect("piped")));
    let err = lines(Box::new(child.stderr.take().expect("piped")));
    Ok(futures_util::stream::select(out, err).map(move |line| {
        let _alive = &child;
        line
    }))
}

/// Creates the `tatu` network that databases from a template join, so apps
/// that join it too reach them by slug. Already there is fine.
pub async fn network() {
    let _ = tokio::process::Command::new("docker")
        .args(["network", "create", "tatu"])
        .output()
        .await;
}

/// Builds and starts the app from its checkout in `dir`, with the repo's own
/// Compose file or `file`. Writes the command and its output to `log`.
/// Returns whether every container came up and stayed healthy.
///
/// # Errors
/// When the log cannot be written.
pub async fn up(
    slug: &str,
    dir: &str,
    env_file: &str,
    file: Option<&str>,
    mut log: &std::fs::File,
) -> Result<bool> {
    let mut argv = vec![
        "compose",
        "--project-directory",
        dir,
        "-p",
        slug,
        "--env-file",
        env_file,
    ];
    if let Some(f) = file {
        argv.extend(["-f", f]);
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
    writeln!(log, "$ docker {}", argv.join(" "))?;
    let status = tokio::process::Command::new("docker")
        .args(&argv)
        // Compose fills `${VAR}` from its own environment before the env file, so
        // the panel's DATABASE_URL and secrets would win over the app's variables.
        .env_clear()
        .envs(std::env::vars().filter(|(k, _)| {
            matches!(k.as_str(), "PATH" | "HOME" | "USER")
                || k.starts_with("DOCKER_")
                || k.starts_with("XDG_")
        }))
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log.try_clone()?)
        .kill_on_drop(true)
        .status();
    // `--wait-timeout` bounds only the health wait, not the build: a hung build
    // would hold DEPLOY_LOCK for every app.
    match tokio::time::timeout(std::time::Duration::from_mins(30), status).await {
        Ok(Ok(s)) if s.success() => Ok(true),
        Ok(Ok(s)) => {
            writeln!(log, "step failed: {s}")?;
            Ok(false)
        }
        Ok(Err(e)) => {
            writeln!(log, "step failed: {e}")?;
            Ok(false)
        }
        Err(_) => {
            writeln!(log, "step failed: timed out after 30 min")?;
            Ok(false)
        }
    }
}

/// Stops and removes the app's containers and locally built images; its
/// named volumes too with `volumes`.
///
/// # Errors
/// `BadRequest` with docker's message when `docker compose down` fails.
pub async fn down(slug: &str, volumes: bool) -> Result<()> {
    let out = tokio::process::Command::new("docker")
        .args([
            "compose",
            "-p",
            slug,
            "down",
            "--rmi",
            "local",
            "--remove-orphans",
        ])
        .args(volumes.then_some("--volumes"))
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(std::time::Duration::from_mins(5), out)
        .await
        .map_err(|_| Error::BadRequest("docker compose down: timed out after 5 min".into()))??;
    if !out.status.success() {
        return Err(Error::BadRequest(format!(
            "docker compose down falhou: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(())
}
