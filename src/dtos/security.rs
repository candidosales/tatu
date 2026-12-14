use serde::Serialize;
use ts_rs::TS;

/// What the server page shows, read in one call to `tatu-root status`.
#[derive(Serialize, TS, Default)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Security {
    pub os: String,
    /// The server's hostname: typed to confirm a reboot.
    pub host: String,
    pub ports: Vec<Port>,
    /// `active` or `inactive`; `None` when ufw is not installed.
    pub ufw: Option<String>,
    pub ssh: Ssh,
    /// `None` when fail2ban is not installed.
    pub fail2ban: Option<Fail2ban>,
    /// Every pending package update.
    pub updates: Vec<Update>,
    pub reboot: bool,
    /// Daily security updates; `None` when unattended-upgrades is not installed.
    pub auto_updates: Option<bool>,
    pub sessions: Vec<Session>,
    /// Failed SSH logins of the last 24 hours, by IP, most first.
    pub failed: Vec<Failed>,
    pub access: Access,
}

#[derive(Serialize, TS, Default)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Access {
    pub policy: [String; 2],
    pub ssh_rules: [String; 2],
    pub sources: Vec<String>,
    pub available: bool,
    pub drift: bool,
    pub pending: Option<String>,
    pub seconds: i32,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Port {
    pub port: u16,
    /// The listening process, or the container behind `docker-proxy`.
    pub process: String,
    /// `local` (loopback only), `blocked` (ufw denies it), `allowed` (ufw
    /// allows it), `docker` (published by Docker, which skips ufw) or `open`
    /// (no firewall).
    pub reach: &'static str,
    /// SSH, 80 and 443 are meant to be public.
    pub expected: bool,
}

#[derive(Serialize, TS, Default)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Ssh {
    pub port: u16,
    pub password: bool,
    /// sshd's `PermitRootLogin`: `prohibit-password`, `yes` or `no`.
    pub root: String,
    pub max_tries: u32,
    pub keys: Vec<SshKey>,
    /// Seconds until an unconfirmed change goes back.
    pub revert_in: Option<i32>,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct SshKey {
    pub kind: String,
    pub fingerprint: String,
    pub comment: String,
}

#[derive(Serialize, TS, Default)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Fail2ban {
    pub active: bool,
    /// Tatu wrote the sshd jail settings.
    pub configured: bool,
    pub max_retry: u32,
    pub find_min: u32,
    /// `-1` bans forever.
    pub ban_min: i32,
    /// Never banned, besides localhost.
    pub ignore: Vec<String>,
    pub banned: Vec<Banned>,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Banned {
    pub ip: String,
    /// When the ban ends, as fail2ban prints it.
    pub until: String,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Update {
    pub name: String,
    pub current: String,
    pub new: String,
    /// Comes from the distribution's security pocket.
    pub security: bool,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Session {
    pub user: String,
    pub tty: String,
    pub from: String,
    pub since: String,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../frontend/src/bindings/")]
pub struct Failed {
    pub ip: String,
    pub count: u32,
    pub users: Vec<String>,
}
