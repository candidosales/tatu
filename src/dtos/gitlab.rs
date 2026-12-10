use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct GitLab {
    /// Authorized: new apps can pick a project.
    pub connected: bool,
    pub username: Option<String>,
    pub base_url: Option<String>,
}
