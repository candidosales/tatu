#![allow(elided_lifetimes_in_paths)]
#![allow(clippy::wildcard_imports)]
pub use sea_orm_migration::prelude::*;
mod m20220101_000001_users;

mod m20261209_232659_apps;
mod m20261209_232733_deployments;
mod m20261210_000001_github;
mod m20261210_055903_add_totp_to_users;
mod m20261210_120000_gitlab;
mod m20261211_120000_alerts;
mod m20261212_114702_add_channels_to_alerts;
mod m20261213_012218_cron_jobs;
mod m20261213_012232_cron_runs;
mod m20261213_113853_add_template_to_apps;
mod m20261221_151204_backups;
mod m20261221_151214_backup_runs;
mod m20261223_005006_add_tested_to_backup_runs;
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20220101_000001_users::Migration),
            Box::new(m20261209_232659_apps::Migration),
            Box::new(m20261209_232733_deployments::Migration),
            Box::new(m20261210_000001_github::Migration),
            Box::new(m20261210_055903_add_totp_to_users::Migration),
            Box::new(m20261210_120000_gitlab::Migration),
            Box::new(m20261211_120000_alerts::Migration),
            Box::new(m20261212_114702_add_channels_to_alerts::Migration),
            Box::new(m20261213_012218_cron_jobs::Migration),
            Box::new(m20261213_012232_cron_runs::Migration),
            Box::new(m20261213_113853_add_template_to_apps::Migration),
            Box::new(m20261221_151204_backups::Migration),
            Box::new(m20261221_151214_backup_runs::Migration),
            Box::new(m20261223_005006_add_tested_to_backup_runs::Migration),
            // inject-above (do not remove this comment)
        ]
    }
}
