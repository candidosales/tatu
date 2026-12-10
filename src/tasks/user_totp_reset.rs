use loco_rs::prelude::*;

use crate::models::users;

pub struct UserTotpReset;
#[async_trait]
impl Task for UserTotpReset {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "user:totp_reset".to_string(),
            detail: "Forget a user's authenticator; the next sign-in shows a new QR code.\nUsage:\ncargo loco task user:totp_reset email:me@example.com".to_string(),
        }
    }
    async fn run(&self, ctx: &AppContext, vars: &task::Vars) -> Result<()> {
        let email = vars.cli_arg("email")?;
        let mut user = users::Model::find_by_email(&ctx.db, email)
            .await?
            .into_active_model();
        user.totp_secret = ActiveValue::set(None);
        user.totp_last_step = ActiveValue::set(None);
        user.update(&ctx.db).await?;
        println!("{email}: two-factor reset, a new QR code shows on the next sign-in");
        Ok(())
    }
}
