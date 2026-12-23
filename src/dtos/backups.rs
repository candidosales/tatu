use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Backups {
    pub endpoint: String,
    pub bucket: String,
    pub access_key: String,
    /// The stored secret's last 4 characters; the secret never leaves the server.
    pub secret_hint: Option<String>,
    /// `HH:MM` in `tz`.
    pub at: String,
    pub tz: String,
    #[ts(type = "number")]
    pub keep: i64,
    /// The next scheduled run, RFC 3339; none until the bucket is set.
    pub next: Option<String>,
    /// A run is going now.
    pub running: bool,
    pub targets: Vec<Target>,
}

/// A database that gets backed up: an app from a database template, or the panel's own.
#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Target {
    /// An app slug, or `_panel`.
    pub key: String,
    /// The template (`postgres`, `mysql`, `mariadb`, `mongodb`), or `sqlite` for the panel.
    pub engine: String,
    pub on: bool,
    pub last: Option<BackupRun>,
    /// When a copy last loaded into an empty database, RFC 3339.
    pub tested: Option<String>,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct BackupRun {
    pub ok: bool,
    /// Encrypted size.
    #[ts(type = "number")]
    pub bytes: i64,
    /// The copy before it, when this one is under half that size.
    #[ts(type = "number | null")]
    pub shrunk_from: Option<i64>,
    /// RFC 3339.
    pub at: String,
    /// The object name when `ok`, else the error.
    pub body: String,
}

/// Only the fields sent change. A blank `secret_key` keeps the stored one.
#[derive(Deserialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct BackupsPatch {
    #[ts(optional)]
    pub endpoint: Option<String>,
    #[ts(optional)]
    pub bucket: Option<String>,
    #[ts(optional)]
    pub access_key: Option<String>,
    #[ts(optional)]
    pub secret_key: Option<String>,
    #[ts(optional)]
    pub at: Option<String>,
    #[ts(optional)]
    pub tz: Option<String>,
    #[ts(optional, type = "number")]
    pub keep: Option<i64>,
    #[ts(optional)]
    pub off: Option<Vec<String>>,
}
