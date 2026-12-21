// sea-orm writes `pub enum Relation {}` for tables with no relations, and
// `cargo loco db entities` rewrites these files, so the allow lives here.
// `unknown_lints` keeps toolchains older than the `empty_enums` lint quiet.
#[allow(unknown_lints, clippy::empty_enums)]
pub mod _entities;
pub mod alerts;
pub mod apps;
pub mod backup_runs;
pub mod backups;
pub mod cron_jobs;
pub mod cron_runs;
pub mod deployments;
pub mod github;
pub mod gitlab;
pub mod source;
pub mod users;
