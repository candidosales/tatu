use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Check {
    /// `ok`, `warn` or `bad`.
    pub level: &'static str,
    /// What was checked; the frontend turns it and `args` into text.
    pub code: &'static str,
    pub args: Vec<String>,
    /// A command or config line that resolves the problem.
    pub fix: Option<String>,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Key {
    pub public_key: Option<String>,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct CloneCheck {
    pub ok: bool,
    /// The branch's commit, or git's error.
    pub message: String,
}

#[derive(Serialize, serde::Deserialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Version {
    pub current: String,
    /// Short commit of this build, or `dev`.
    pub build: String,
    /// The newest GitHub release, only when it is newer than `current`.
    pub latest: Option<String>,
}
