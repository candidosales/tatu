use loco_rs::prelude::*;

use crate::models::users;

pub struct UserTotpReset;
#[async_trait]
impl Task for UserTotpReset {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "user:totp_reset".to_string(),
            detail: "Forget a user's authenticator and rotate their MCP token; the next sign-in shows a new QR code.\nUsage:\ncargo loco task user:totp_reset email:me@example.com".to_string(),
        }
    }
    async fn run(&self, ctx: &AppContext, vars: &task::Vars) -> Result<()> {
        let email = vars.cli_arg("email")?;
        let mut user = users::Model::find_by_email(&ctx.db, email)
            .await?
            .into_active_model();
        user.totp_secret = ActiveValue::set(None);
        user.totp_last_step = ActiveValue::set(None);
        // Sessions hold the pid: a new one ends every session, pending ones too.
        user.pid = ActiveValue::set(uuid::Uuid::new_v4());
        // A lost authenticator may mean a stolen session, which could read the token.
        user.rotate_api_key(&ctx.db).await?;
        println!("{email}: two-factor reset, a new QR code shows on the next sign-in");
        println!("{email}: MCP token rotated, update it in your coding agents");
        Ok(())
    }
}
