use serde::Serialize;
use ts_rs::TS;

use crate::{
    data::{settings::Settings, templates},
    models::{apps, deployments, source::Source},
};

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Deployment {
    #[ts(type = "number")]
    pub id: i64,
    pub status: deployments::Status,
    pub trigger: deployments::Trigger,
    pub commit: Option<String>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

impl From<deployments::Model> for Deployment {
    fn from(d: deployments::Model) -> Self {
        Self {
            id: d.id,
            status: d.status(),
            trigger: d.trigger(),
            commit: d.commit,
            created_at: d.created_at.to_rfc3339(),
            started_at: d.started_at.map(|t| t.to_rfc3339()),
            finished_at: d.finished_at.map(|t| t.to_rfc3339()),
        }
    }
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct App {
    pub slug: String,
    pub repo_url: String,
    pub branch: String,
    pub domain: Option<String>,
    #[ts(type = "number | null")]
    pub port: Option<i64>,
    pub https: bool,
    pub webhook_url: String,
    pub source: Source,
    /// Only in the create response: the secret is shown once.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub webhook_secret: Option<String>,
    /// Newest first.
    pub deployments: Vec<Deployment>,
    /// Only for a database from a template.
    pub database: Option<Database>,
}

/// One entry of the database picker.
#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Template {
    pub id: String,
    pub name: String,
    pub version: String,
}

/// What an app needs to connect to a database from a template.
#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Database {
    pub name: String,
    pub version: String,
    /// For apps on the `tatu` network, from the current `.env`.
    pub url: String,
    /// `TATU_PORT`, on the server's `127.0.0.1`, for an SSH tunnel.
    pub tunnel_port: Option<u16>,
    /// The port inside the container.
    pub port: u16,
}

impl App {
    #[must_use]
    pub fn new(
        settings: &Settings,
        app: apps::Model,
        deployments: Vec<deployments::Model>,
    ) -> Self {
        Self::build(settings, app, deployments, false)
    }

    /// For MCP clients: no `database`, whose `url` carries the password from `.env`.
    #[must_use]
    pub fn for_agent(
        settings: &Settings,
        app: apps::Model,
        deployments: Vec<deployments::Model>,
    ) -> Self {
        Self {
            database: None,
            ..Self::new(settings, app, deployments)
        }
    }

    #[must_use]
    pub fn created(settings: &Settings, app: apps::Model) -> Self {
        Self::build(settings, app, vec![], true)
    }

    fn build(
        settings: &Settings,
        app: apps::Model,
        deployments: Vec<deployments::Model>,
        with_secret: bool,
    ) -> Self {
        let database = app.template.as_deref().and_then(|id| {
            let meta = templates::meta(id).ok()?;
            let env = std::fs::read_to_string(settings.env_file(&app.slug)).unwrap_or_default();
            Some(Database {
                url: meta.url(&env),
                tunnel_port: templates::tunnel_port(&env),
                port: meta.port,
                name: meta.name,
                version: meta.version,
            })
        });
        Self {
            database,
            webhook_url: settings.webhook_url(&app.slug),
            source: app.source(),
            slug: app.slug,
            repo_url: app.repo_url,
            branch: app.branch,
            domain: app.domain,
            port: app.port,
            https: app.https,
            webhook_secret: with_secret.then_some(app.webhook_secret),
            deployments: deployments.into_iter().map(Into::into).collect(),
        }
    }
}

/// One Compose service of an app, from its newest container.
#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Service {
    pub name: String,
    /// Docker's state: `running`, `exited`, `restarting`, …
    pub state: String,
    /// Set when the container stopped with a nonzero code.
    pub exit_code: Option<i32>,
    /// The first port published on the host.
    pub port: Option<u16>,
    /// Mounts a docker volume or a server folder.
    pub mounts: bool,
}

impl From<crate::data::runtime::Container> for Service {
    fn from(c: crate::data::runtime::Container) -> Self {
        Self {
            name: c.service,
            state: c.state,
            exit_code: c.exit_code,
            port: c.port,
            mounts: c
                .mounts
                .iter()
                .any(|m| m.kind == "volume" || m.kind == "bind"),
        }
    }
}

/// Where an app keeps data: a docker volume, or a folder of the server
/// (`bind`), with every service that mounts it.
#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Volume {
    /// The volume's name without the `<slug>_` compose adds, or the folder,
    /// as `./dir` when it sits in the app's checkout.
    pub name: String,
    pub bind: bool,
    /// Disk use as docker prints it (`24.1MB`), when asked for; never on a bind.
    pub size: Option<String>,
    pub mounts: Vec<VolumeMount>,
}

#[derive(Serialize, TS, PartialEq)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct VolumeMount {
    pub service: String,
    /// The path inside the container.
    pub path: String,
    pub read_only: bool,
}
