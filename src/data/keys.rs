//! Per-app SSH deploy keys. GitHub accepts a deploy key on one repo only, so
//! each app gets its own. The private half never leaves the disk.
use std::{os::unix::fs::PermissionsExt, time::Duration};

use loco_rs::prelude::*;

use super::settings::Settings;
use crate::models::apps;

/// Replaces the app's key pair and returns the new public key.
///
/// # Errors
/// When `ssh-keygen` is missing or fails.
pub async fn generate(settings: &Settings, slug: &str) -> Result<String> {
    std::fs::create_dir_all(&settings.keys_dir)?;
    std::fs::set_permissions(&settings.keys_dir, std::fs::Permissions::from_mode(0o700))?;
    remove(settings, slug)?;
    let key = settings.key_file(slug);
    let out = tokio::process::Command::new("ssh-keygen")
        .args([
            "-q",
            "-t",
            "ed25519",
            "-N",
            "",
            "-C",
            &format!("tatu@{slug}"),
            "-f",
        ])
        .arg(&key)
        .stdin(std::process::Stdio::null())
        .output()
        .await?;
    if !out.status.success() {
        return Err(Error::string(&String::from_utf8_lossy(&out.stderr)));
    }
    public(settings, slug).ok_or_else(|| Error::string("ssh-keygen wrote no public key"))
}

/// Deletes the app's key pair, if it has one.
///
/// # Errors
/// When a file exists but cannot be removed.
pub fn remove(settings: &Settings, slug: &str) -> Result<()> {
    let key = settings.key_file(slug);
    for path in [key.with_extension("pub"), key] {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

#[must_use]
pub fn public(settings: &Settings, slug: &str) -> Option<String> {
    std::fs::read_to_string(settings.key_file(slug).with_extension("pub"))
        .ok()
        .map(|k| k.trim().to_string())
}

/// `GIT_SSH_COMMAND` for the app: never prompts, and uses the app's key when it has one.
#[must_use]
pub fn git_ssh(settings: &Settings, slug: &str) -> String {
    let key = settings.key_file(slug);
    if key.exists() {
        format!(
            "ssh -o BatchMode=yes -o IdentitiesOnly=yes -i '{}'",
            key.display()
        )
    } else {
        "ssh -o BatchMode=yes".to_string()
    }
}

/// Asks the remote for the app's branch, as a deploy would. `Ok` holds the
/// branch's commit; `Err` holds git's own message.
pub async fn check_clone(
    settings: &Settings,
    app: &apps::Model,
    git_env: Vec<(String, String)>,
) -> std::result::Result<String, String> {
    let run = tokio::process::Command::new("git")
        .args(["ls-remote", "--heads", &app.repo_url, &app.branch])
        .env("GIT_SSH_COMMAND", git_ssh(settings, &app.slug))
        .env("GIT_TERMINAL_PROMPT", "0")
        .envs(git_env)
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(Duration::from_secs(20), run)
        .await
        .map_err(|_| "clone_timeout".to_string())?
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("Permission denied (publickey)") || err.contains("Repository not found") {
            return Err("key_refused".into());
        }
        return Err(err.trim().to_string());
    }
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("branch_missing: {}", app.branch))
}
