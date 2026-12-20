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
    /// Docker's health check result when the service has one: `unhealthy`, …
    pub health: Option<String>,
    /// The image ID the container runs.
    pub image: String,
    pub restarts: u64,
    /// The first port published on the host.
    pub port: Option<u16>,
    pub mounts: Vec<Mount>,
}

/// One mount of a container: a volume (`Name` set) or a host path (`bind`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Mount {
    /// `volume`, `bind`, `tmpfs`, …
    #[serde(rename = "Type")]
    pub kind: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub source: String,
    pub destination: String,
    #[serde(rename = "RW")]
    pub rw: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Inspect {
    name: String,
    image: String,
    restart_count: u64,
    state: InspectState,
    config: InspectConfig,
    network_settings: InspectNetwork,
    // Docker writes `null` for a container without mounts.
    #[serde(default)]
    mounts: Option<Vec<Mount>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct InspectState {
    status: String,
    exit_code: i32,
    #[serde(default)]
    health: Option<InspectHealth>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct InspectHealth {
    status: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct InspectConfig {
    // Docker writes `null` for a container without labels.
    #[serde(default)]
    labels: Option<std::collections::BTreeMap<String, String>>,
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
    let ids = match tokio::process::Command::new("docker")
        .args(["compose", "-p", slug, "ps", "-aq"])
        .output()
        .await
    {
        Ok(o) if o.status.success() => o,
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            tracing::warn!(slug, error = %err.trim(), "docker compose ps failed");
            return vec![];
        }
        Err(e) => {
            tracing::warn!(slug, error = %e, "docker compose ps failed");
            return vec![];
        }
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
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        tracing::warn!(slug, error = %err.trim(), "docker inspect failed");
    }
    // One by one, so a container docker describes oddly does not hide the rest.
    let items: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout).unwrap_or_default();
    let mut all: Vec<Container> = items
        .into_iter()
        .filter_map(|v| {
            serde_json::from_value::<Inspect>(v)
                .inspect_err(|e| tracing::warn!(slug, error = %e, "docker inspect unreadable"))
                .ok()
        })
        .map(|i| Container {
            service: i
                .config
                .labels
                .and_then(|mut l| l.remove("com.docker.compose.service"))
                .unwrap_or_default(),
            name: i.name.trim_start_matches('/').to_string(),
            exit_code: (i.state.status == "exited" && i.state.exit_code != 0)
                .then_some(i.state.exit_code),
            health: i.state.health.map(|h| h.status),
            state: i.state.status,
            image: i.image,
            restarts: i.restart_count,
            // The lowest container port, by number: the keys sort as text ("443/tcp" < "80/tcp").
            port: i
                .network_settings
                .ports
                .into_iter()
                .filter_map(|(k, b)| {
                    let inner: u16 = k.split('/').next()?.parse().ok()?;
                    let host: u16 = b?.into_iter().find_map(|b| b.host_port.parse().ok())?;
                    Some((inner, host))
                })
                .min()
                .map(|(_, host)| host),
            mounts: i.mounts.unwrap_or_default(),
        })
        .collect();
    all.sort_by(|a, b| (&a.service, &a.name).cmp(&(&b.service, &b.name)));
    all
}

/// Each docker volume's disk use as docker prints it (`24.1MB`), by full
/// name. Slow: docker walks every volume on the host. Empty when docker fails.
pub async fn volume_sizes() -> std::collections::HashMap<String, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Row {
        name: String,
        size: String,
    }
    let out = tokio::process::Command::new("docker")
        .args(["system", "df", "-v", "--format", "{{json .Volumes}}"])
        .output()
        .await;
    let rows: Vec<Row> = match out {
        Ok(o) if o.status.success() => serde_json::from_slice(&o.stdout).unwrap_or_default(),
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            tracing::warn!(error = %err.trim(), "docker system df failed");
            vec![]
        }
        Err(e) => {
            tracing::warn!(error = %e, "docker system df failed");
            vec![]
        }
    };
    rows.into_iter().map(|r| (r.name, r.size)).collect()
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

/// The local tag that keeps a service's image from a working commit, so a
/// rollback starts it again without rebuilding.
#[must_use]
pub fn pin_tag(slug: &str, service: &str, commit: &str) -> String {
    format!(
        "tatu-pin/{slug}:{service}-{}",
        &commit[..commit.len().min(12)]
    )
}

/// Every pin tag of the app.
pub async fn pins(slug: &str) -> Vec<String> {
    let out = tokio::process::Command::new("docker")
        .args(["images", "--format", "{{.Repository}}:{{.Tag}}"])
        .arg(format!("tatu-pin/{slug}"))
        .output()
        .await;
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .lines()
            .map(ToOwned::to_owned)
            .collect(),
        _ => vec![],
    }
}

/// Creates the `tatu` network that databases from a template join, so apps
/// that join it too reach them by slug. Already there is fine.
pub async fn network() {
    let _ = tokio::process::Command::new("docker")
        .args(["network", "create", "tatu"])
        .output()
        .await;
}

/// Starts the app from its checkout in `dir`, with `files`, or the repo's own
/// Compose file when empty. Builds first with `build`; without it, every
/// service must already have its image. Writes the command and its output to
/// `log`. Returns whether every container came up and stayed healthy.
///
/// # Errors
/// When the log cannot be written.
pub async fn up(
    slug: &str,
    dir: &str,
    env_file: &str,
    files: &[&str],
    build: bool,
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
    for f in files {
        argv.extend(["-f", f]);
    }
    argv.extend([
        "up",
        "-d",
        if build { "--build" } else { "--no-build" },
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

/// Stops and removes the app's containers, locally built images and pinned
/// images; its named volumes too with `volumes`.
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
    let pins = pins(slug).await;
    if !pins.is_empty() {
        let _ = tokio::process::Command::new("docker")
            .arg("rmi")
            .args(&pins)
            .output()
            .await;
    }
    Ok(())
}
