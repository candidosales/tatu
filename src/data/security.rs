//! The server page: talks to `tatu-root` (deploy/tatu-root), the only part of
//! Tatu that runs as root, over its Unix socket.
use std::{collections::HashMap, net::IpAddr, time::Duration};

use loco_rs::prelude::*;
use serde::Deserialize;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
};

use crate::{
    data::{server, settings::Settings},
    dtos::security::{Banned, Fail2ban, Failed, Port, Security, Session, Ssh, SshKey, Update},
};

/// `apt` and `unattended-upgrade` can take minutes.
const TIMEOUT: Duration = Duration::from_mins(15);
const MAX_FAILED: usize = 50;

/// What the page can ask `tatu-root` to do. It checks every value again.
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum Action {
    Ssh {
        password: bool,
        root: String,
        max_tries: u8,
    },
    SshConfirm,
    KeyRemove {
        fingerprint: String,
    },
    F2bInstall,
    F2bEnable {
        on: bool,
    },
    F2b {
        max_retry: u16,
        find_min: u32,
        ban_min: i32,
        ignore: Vec<String>,
    },
    Ban {
        ip: String,
    },
    Unban {
        ip: String,
    },
    Kick {
        tty: String,
    },
    Reboot,
    Auto {
        on: bool,
    },
}

impl Action {
    fn line(&self) -> String {
        let yn = |b: bool| if b { "yes" } else { "no" };
        match self {
            Self::Ssh {
                password,
                root,
                max_tries,
            } => {
                format!("ssh {} {root} {max_tries}", yn(*password))
            }
            Self::SshConfirm => "ssh-confirm".into(),
            Self::KeyRemove { fingerprint } => format!("key-remove {fingerprint}"),
            Self::F2bInstall => "f2b-install".into(),
            Self::F2bEnable { on } => format!("f2b-enable {}", yn(*on)),
            Self::F2b {
                max_retry,
                find_min,
                ban_min,
                ignore,
            } => {
                format!("f2b {max_retry} {find_min} {ban_min} {}", ignore.join(" "))
            }
            Self::Ban { ip } => format!("ban {ip}"),
            Self::Unban { ip } => format!("unban {ip}"),
            Self::Kick { tty } => format!("kick {tty}"),
            Self::Reboot => "reboot".into(),
            Self::Auto { on } => format!("auto {}", yn(*on)),
        }
    }
}

async fn connect(settings: &Settings, line: &str) -> Result<UnixStream> {
    let socket = &settings.root_socket;
    let mut s = UnixStream::connect(socket).await.map_err(|e| {
        let msg = format!("tatu-root não responde em {}: {e}", socket.display());
        Error::CustomError(
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            loco_rs::controller::ErrorDetail::new("unavailable", &msg),
        )
    })?;
    s.write_all(format!("{line}\n").as_bytes()).await?;
    s.shutdown().await?;
    Ok(s)
}

/// Starts `apt-get upgrade` (unless one runs) when `start`, then hands back
/// the last run's log as it grows; the last line is the exit code. Empty when
/// it never ran.
///
/// # Errors
/// When `tatu-root` is not listening.
pub async fn upgrade(settings: &Settings, start: bool) -> Result<UnixStream> {
    connect(settings, if start { "upgrade" } else { "upgrade-log" }).await
}

/// Sends one line to `tatu-root` and returns its output. A non-zero exit
/// becomes a 400 carrying that output, which is the message to show.
async fn call(settings: &Settings, line: &str) -> Result<String> {
    let mut s = connect(settings, line).await?;
    let mut out = String::new();
    tokio::time::timeout(TIMEOUT, s.read_to_string(&mut out))
        .await
        .map_err(|_| Error::string("tatu-root demorou demais"))??;
    let out = out.trim_end_matches('\n');
    let (text, code) = out.rsplit_once('\n').unwrap_or(("", out));
    if code == "0" {
        Ok(text.to_string())
    } else {
        Err(Error::BadRequest(text.trim().to_string()))
    }
}

pub async fn run(settings: &Settings, action: &Action) -> Result<()> {
    call(settings, &action.line()).await.map(|_| ())
}

pub async fn status(settings: &Settings) -> Result<Security> {
    let out = call(settings, "status").await?;
    let ps = server::output("docker", &["ps", "--format", "{{.Names}}\t{{.Ports}}"])
        .await
        .unwrap_or_default();
    Ok(parse(&out, &ps))
}

/// Parses `tatu-root status`: sections that start with `### <name>`.
/// One pass over one output, read top to bottom like the page.
#[allow(clippy::too_many_lines)]
fn parse(out: &str, docker_ps: &str) -> Security {
    let mut sec: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut cur = "";
    for line in out.lines() {
        if let Some(name) = line.strip_prefix("### ") {
            cur = name;
            sec.entry(cur).or_default();
        } else if !line.trim().is_empty() {
            sec.entry(cur).or_default().push(line);
        }
    }
    let get = |name: &str| sec.get(name).cloned().unwrap_or_default();
    let words = |l: &str| l.split_whitespace().map(str::to_string).collect::<Vec<_>>();

    let mut ssh = Ssh {
        port: 22,
        password: true,
        root: "prohibit-password".into(),
        max_tries: 6,
        ..Ssh::default()
    };
    for l in get("sshd") {
        let Some((k, v)) = l.split_once(' ') else {
            continue;
        };
        match k {
            "port" => ssh.port = v.parse().unwrap_or(22),
            "passwordauthentication" => ssh.password = v == "yes",
            "permitrootlogin" => {
                ssh.root = if v == "without-password" {
                    "prohibit-password".into()
                } else {
                    v.into()
                };
            }
            "maxauthtries" => ssh.max_tries = v.parse().unwrap_or(6),
            _ => {}
        }
    }
    // `256 SHA256:… comment words (ED25519)`
    ssh.keys = get("keys")
        .into_iter()
        .filter_map(|l| {
            let w = words(l);
            (w.len() >= 3).then(|| SshKey {
                kind: w[w.len() - 1].trim_matches(['(', ')']).to_string(),
                fingerprint: w[1].clone(),
                comment: w[2..w.len() - 1].join(" "),
            })
        })
        .collect();
    ssh.revert_in = get("pending")
        .first()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .map(|s| s.max(0));

    // ufw: `Status: active`, then rules like `22/tcp  ALLOW  Anywhere`.
    let ufw_lines = get("ufw");
    let ufw = ufw_lines
        .first()
        .and_then(|l| l.strip_prefix("Status: "))
        .map(str::to_string);
    let allowed: Vec<(u16, u16)> = ufw_lines
        .iter()
        .filter(|l| l.contains(" ALLOW"))
        .flat_map(|l| {
            let first = l.split_whitespace().next().unwrap_or("");
            let rule = if first == "OpenSSH" {
                "22"
            } else {
                first.split('/').next().unwrap_or("")
            };
            rule.split(',')
                .filter_map(|p| match p.split_once(':') {
                    Some((a, b)) => Some((a.parse().ok()?, b.parse().ok()?)),
                    None => p.parse().ok().map(|n| (n, n)),
                })
                .collect::<Vec<_>>()
        })
        .collect();

    let containers: HashMap<u16, String> = server::published(docker_ps)
        .into_iter()
        .filter_map(|(name, port, _)| Some((port.parse().ok()?, name)))
        .collect();
    // ss -Htlnp: state recv send local peer users:(("name",pid=…))
    let mut ports: Vec<(u16, String, bool)> = Vec::new();
    for l in get("ports") {
        let w = words(l);
        let Some((addr, port)) = w.get(3).and_then(|a| a.rsplit_once(':')) else {
            continue;
        };
        let Ok(port) = port.parse::<u16>() else {
            continue;
        };
        let host = addr.trim_matches(['[', ']']);
        let local = host.ends_with("%lo")
            || host.parse::<IpAddr>().is_ok_and(|ip| match ip {
                IpAddr::V6(v6) => {
                    v6.is_loopback() || v6.to_ipv4_mapped().is_some_and(|v4| v4.is_loopback())
                }
                IpAddr::V4(v4) => v4.is_loopback(),
            });
        let process = l
            .split_once("((\"")
            .and_then(|(_, r)| r.split_once('"'))
            .map_or("?", |(name, _)| name)
            .to_string();
        match ports.iter_mut().find(|(p, _, _)| *p == port) {
            Some(entry) => entry.2 |= !local,
            None => ports.push((port, process, !local)),
        }
    }
    for port in containers.keys() {
        if !ports.iter().any(|(p, _, _)| p == port) {
            ports.push((*port, "docker-proxy".into(), true));
        }
    }
    let active = ufw.as_deref() == Some("active");
    let mut ports: Vec<Port> = ports
        .into_iter()
        .map(|(port, process, public)| {
            let docker = containers.get(&port);
            let reach = if !public {
                "local"
            } else if docker.is_some() || process == "docker-proxy" {
                "docker"
            } else if !active {
                "open"
            } else if allowed.iter().any(|(a, b)| (*a..=*b).contains(&port)) {
                "allowed"
            } else {
                "blocked"
            };
            Port {
                port,
                process: docker.map_or(process, |name| format!("{name} (docker)")),
                reach,
                expected: port == ssh.port || port == 80 || port == 443,
            }
        })
        .collect();
    ports.sort_by_key(|p| p.port);

    let f2b = get("f2b");
    let fail2ban = f2b.contains(&"installed").then(|| {
        let num = |k: &str| {
            f2b.iter()
                .find_map(|l| l.strip_prefix(k)?.trim().parse::<i64>().ok())
                .unwrap_or(0)
        };
        let ban = num("bantime");
        Fail2ban {
            active: f2b.contains(&"active"),
            configured: f2b.contains(&"configured"),
            max_retry: u32::try_from(num("maxretry")).unwrap_or(0),
            find_min: u32::try_from(num("findtime") / 60).unwrap_or(0),
            ban_min: if ban < 0 {
                -1
            } else {
                i32::try_from(ban / 60).unwrap_or(i32::MAX)
            },
            // `|- 1.2.3.4` / `` `- 1.2.3.4 ``
            ignore: get("ignore")
                .iter()
                .filter_map(|l| l.trim_start().get(3..).filter(|_| l.contains("- ")))
                .map(str::trim)
                // always ignored by tatu-root; fail2ban prints 127.0.0.1/8 as 127.0.0.0/8
                .filter(|ip| {
                    !ip.split('/')
                        .next()
                        .and_then(|a| a.parse::<IpAddr>().ok())
                        .is_some_and(|a| a.is_loopback())
                })
                .map(str::to_string)
                .collect(),
            // `1.2.3.4 \t2026-12-09 22:01:10 + 3600 = 2026-12-09 23:01:10`
            banned: get("banned")
                .iter()
                .filter_map(|l| {
                    let ip = l.split_whitespace().next()?;
                    ip.parse::<IpAddr>().ok()?;
                    Some(Banned {
                        ip: ip.to_string(),
                        until: l
                            .rsplit_once("= ")
                            .map_or("", |(_, u)| u)
                            .trim()
                            .to_string(),
                    })
                })
                .collect(),
        }
    });

    // `libc6/noble-security 2.39-0ubuntu8.4 arm64 [upgradable from: 2.39-0ubuntu8.3]`
    let updates = get("updates")
        .iter()
        .filter_map(|l| {
            let w = words(l);
            Some(Update {
                name: w.first()?.split('/').next()?.to_string(),
                new: w.get(1)?.clone(),
                current: l.rsplit_once("from: ")?.1.trim_end_matches(']').to_string(),
                security: w.first()?.contains("-security"),
            })
        })
        .collect();
    let auto = get("auto");
    let auto_updates = auto
        .contains(&"installed")
        .then(|| auto.iter().any(|l| l.contains("\"1\"")));

    // who: `root  pts/0  2026-12-09 22:10 (189.40.12.7)`
    let sessions = get("who")
        .iter()
        .filter_map(|l| {
            let w = words(l);
            Some(Session {
                user: w.first()?.clone(),
                tty: w.get(1)?.clone(),
                since: format!("{} {}", w.get(2)?, w.get(3)?),
                from: w
                    .get(4)
                    .map_or("", |f| f.trim_matches(['(', ')']))
                    .to_string(),
            })
        })
        .collect();

    // `Invalid user x from IP …`, `Failed password for [invalid user] x from IP …`,
    // `Connection closed by authenticating user x IP …`
    let mut failed: Vec<Failed> = Vec::new();
    for l in get("failed") {
        let w: Vec<&str> = l.split_whitespace().collect();
        let at = |i: usize| w.get(i).copied().unwrap_or("");
        let pair = w
            .iter()
            .position(|t| *t == "from")
            .filter(|i| *i > 0 && at(i + 1).parse::<IpAddr>().is_ok())
            .map(|i| (at(i - 1), at(i + 1)))
            .or_else(|| {
                let i = w.iter().position(|t| *t == "user")?;
                at(i + 2)
                    .parse::<IpAddr>()
                    .is_ok()
                    .then(|| (at(i + 1), at(i + 2)))
            });
        let Some((user, ip)) = pair else { continue };
        match failed.iter_mut().find(|f| f.ip == ip) {
            Some(f) => {
                f.count += 1;
                if !f.users.iter().any(|u| u == user) {
                    f.users.push(user.to_string());
                }
            }
            None => failed.push(Failed {
                ip: ip.into(),
                count: 1,
                users: vec![user.into()],
            }),
        }
    }
    failed.sort_by_key(|f| std::cmp::Reverse(f.count));
    failed.truncate(MAX_FAILED);

    Security {
        os: get("os").first().map_or("", |s| s).to_string(),
        host: get("host").first().map_or("", |s| s).to_string(),
        ports,
        ufw,
        ssh,
        fail2ban,
        updates,
        reboot: !get("reboot").is_empty(),
        auto_updates,
        sessions,
        failed,
    }
}
