use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct GitHub {
    /// Created and installed: new apps can pick a repo.
    pub connected: bool,
    /// GitHub's page to change which repos the app reads. Set once the app exists.
    pub manage_url: Option<String>,
    /// The user or org the app is installed on. Missing when GitHub can't be reached.
    pub account: Option<String>,
    /// How many repos the app reads.
    pub repos: Option<u32>,
}
