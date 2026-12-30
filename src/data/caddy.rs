use std::fmt::Write;

use loco_rs::prelude::*;

use super::settings::Settings;
use crate::models::apps;

/// Caddy's admin API port. A public domain must never proxy to it.
const CADDY_ADMIN_PORT: i64 = 2019;

/// Ports an app's domain may not proxy to: Tatu's own UI and Caddy's admin API.
#[must_use]
pub fn is_reserved_port(ctx: &AppContext, port: i64) -> bool {
    port == i64::from(ctx.config.server.port) || port == CADDY_ADMIN_PORT
}

/// The whole Caddyfile: global options, the webhook site, then one site per app with a domain.
/// The webhook site also serves `/health` for outside uptime checks: 200 while Tatu and its
/// database answer, 502 from Caddy when Tatu is down.
#[must_use]
pub fn render(ctx: &AppContext, settings: &Settings, apps: &[apps::Model]) -> String {
    let mut out = match settings.caddy_global.as_deref().map(str::trim) {
        Some(g) if !g.is_empty() => format!("{{\n\t{g}\n}}\n\n"),
        _ => String::new(),
    };
    let _ = write!(
        out,
        "{site} {{\n\thandle /hooks/* {{\n\t\treverse_proxy 127.0.0.1:{port}\n\t}}\n\thandle /health {{\n\t\trewrite * /_readiness\n\t\treverse_proxy 127.0.0.1:{port}\n\t}}\n\trespond 404\n}}\n",
        site = settings.hooks_site,
        port = ctx.config.server.port
    );
    for app in apps {
        let (Some(domain), Some(port)) = (&app.domain, app.port) else {
            continue;
        };
        // Checked again here: the panel's port can change after the app's was saved.
        if is_reserved_port(ctx, port) {
            tracing::warn!(slug = app.slug, port, "domain skipped: port is reserved");
            continue;
        }
        let scheme = if app.https { "" } else { "http://" };
        let _ = write!(
            out,
            "\n# {}\n{scheme}{domain} {{\n\treverse_proxy 127.0.0.1:{port}\n}}\n",
            app.slug
        );
    }
    out
}

/// Loads `text` into Caddy, then makes it the live Caddyfile. When Caddy
/// rejects it, the live file and Caddy's running config stay as they were.
///
/// # Errors
/// `BadRequest` with Caddy's message when Caddy refuses the config or is not
/// running; I/O errors otherwise.
pub async fn apply(settings: &Settings, text: &str) -> Result<()> {
    // Per call: the server and a `caddy:sync` task must not reload each other's file.
    let next = settings.caddyfile.with_extension(format!(
        "next.{}.{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    if let Some(dir) = next.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    tokio::fs::write(&next, text).await?;
    // Caddy runs as its own user and reads this file when it restarts.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o644)).await?;
    }
    let out = tokio::process::Command::new("caddy")
        .args(["reload", "--adapter", "caddyfile", "--config"])
        .arg(&next)
        .output()
        .await;
    let failure = match out {
        Ok(o) if o.status.success() => None,
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            Some(if err.contains("address already in use") {
                "ports_in_use".into()
            } else {
                error_message(&err)
            })
        }
        Err(e) => Some(format!("could not run caddy: {e}")),
    };
    if let Some(msg) = failure {
        tokio::fs::remove_file(&next).await?;
        return Err(Error::BadRequest(format!("caddy: {msg}")));
    }
    tokio::fs::rename(&next, &settings.caddyfile).await?;
    Ok(())
}

/// Caddy logs JSON lines on stderr; keep only the `msg` of error lines.
fn error_message(stderr: &str) -> String {
    let errors: Vec<String> = stderr
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|v| v["level"] == "error")
        .filter_map(|v| v["msg"].as_str().map(str::to_string))
        .collect();
    if errors.is_empty() {
        stderr.trim().to_string()
    } else {
        errors.join("\n")
    }
}
