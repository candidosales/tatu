use loco_rs::prelude::*;

use crate::{data::settings::Settings, models::backups};

pub struct BackupRestore;
#[async_trait]
impl Task for BackupRestore {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "backup:restore".to_string(),
            detail: "Put a database back from the bucket: the newest copy, or the one named with at:. An app's copy replaces what its db container holds; tatu's own is written to the current directory.\nUsage:\ntatu task backup:restore app:orders-db\ntatu task backup:restore app:orders-db at:2026-12-20T030000Z\ntatu task backup:restore app:_panel".to_string(),
        }
    }
    async fn run(&self, ctx: &AppContext, vars: &task::Vars) -> Result<()> {
        let target = vars.cli_arg("app")?;
        let m = backups::Model::current(&ctx.db).await?;
        let store = m.store().map_err(|e| Error::string(&e))?;
        let copies = m
            .copies(store.as_ref(), target)
            .await
            .map_err(|e| Error::string(&e))?;
        let key = match vars.cli_arg("at") {
            Ok(at) => copies.iter().find(|k| k.contains(at)),
            Err(_) => copies.last(),
        }
        .ok_or_else(|| Error::string(&format!("no copy of {target} in the bucket")))?;
        if target != backups::PANEL {
            println!(
                "{key} replaces what {target} holds now.\nType 'yes' and hit enter to confirm"
            );
            let mut line = String::new();
            std::io::stdin().read_line(&mut line)?;
            if line.trim() != "yes" {
                return Ok(());
            }
        }
        let done = m
            .restore(&ctx.db, &Settings::from_ctx(ctx)?, target, key)
            .await
            .map_err(|e| Error::string(&e))?;
        println!("restored {done}");
        Ok(())
    }
}
