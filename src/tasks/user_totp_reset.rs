use loco_rs::prelude::*;

use crate::models::users;

pub struct UserTotpReset;
#[async_trait]
impl Task for UserTotpReset {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "user:totp_reset".to_string(),
            detail: "Forget a user's authenticator, set a new password read from stdin and rotate their MCP token; the next sign-in shows a new QR code.\nUsage:\ntatu task user:totp_reset email:me@example.com <<< \"$new_password\"".to_string(),
        }
    }
    async fn run(&self, ctx: &AppContext, vars: &task::Vars) -> Result<()> {
        let email = vars.cli_arg("email")?;
        // Without a new password, whoever knows the old one enrolls first and owns the account.
        let mut password = String::new();
        std::io::stdin().read_line(&mut password)?;
        let password = password.trim_end_matches(['\r', '\n']);
        if password.is_empty() {
            return Err(Error::string("a new password is mandatory, on stdin"));
        }
        let mut user = users::Model::find_by_email(&ctx.db, email)
            .await?
            .into_active_model();
        user.totp_secret = ActiveValue::set(None);
        user.totp_last_step = ActiveValue::set(None);
        user.password =
            ActiveValue::set(loco_rs::hash::hash_password(password).map_err(Error::wrap)?);
        // Sessions hold the pid: a new one ends every session, pending ones too.
        user.pid = ActiveValue::set(uuid::Uuid::new_v4());
        // A lost authenticator may mean a stolen session, which could read the token.
        user.rotate_api_key(&ctx.db).await?;
        println!("{email}: two-factor reset and password changed, a new QR code shows on the next sign-in");
        println!("{email}: MCP token rotated, update it in your coding agents");
        Ok(())
    }
}
