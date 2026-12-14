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
    dtos::security::{
        Access, Banned, Fail2ban, Failed, Port, Security, Session, Ssh, SshKey, Update,
    },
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
    AccessTest {
        port: u16,
        sources: Vec<String>,
    },
    AccessRemove {
        port: u16,
    },
    AccessConfirm {
        token: String,
    },
    AccessRevert {
        token: String,
    },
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
            Self::AccessTest { port, sources } => {
                format!("access-test {port} {}", sources.join(" "))
            }
            Self::AccessRemove { port } => format!("access-test {port} off"),
            Self::AccessConfirm { token } => format!("access-confirm {token}"),
            Self::AccessRevert { token } => format!("access-revert {token}"),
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
        let msg = format!("tatu_root_down: {}: {e}", socket.display());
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
        .map_err(|_| Error::string("tatu_root_timeout"))??;
    let out = out.trim_end_matches('\n');
    let (text, code) = out.rsplit_once('\n').unwrap_or(("", out));
    if code == "0" {
        Ok(text.to_string())
    } else {
        Err(Error::BadRequest(text.trim().to_string()))
    }
}

pub async fn run(settings: &Settings, action: &Action) -> Result<()> {
    if matches!(action, Action::AccessTest { sources, .. }
        if !(1..=16).contains(&sources.len()) || !sources.iter().all(|s| valid_source(s)))
    {
        return Err(Error::BadRequest("invalid_source".into()));
    }
    call(settings, &action.line()).await.map(|_| ())
}

fn valid_source(source: &str) -> bool {
    let (ip, bits) = source
        .split_once('/')
        .map_or((source, None), |(ip, b)| (ip, Some(b)));
    let Ok(ip) = ip.parse::<IpAddr>() else {
        return false;
    };
    let width = if ip.is_ipv4() { 32 } else { 128 };
    bits.is_none_or(|b| {
        b.parse::<u8>()
            .is_ok_and(|n| n > 0 && n <= width && n.to_string() == b)
    })
}

pub async fn status(settings: &Settings) -> Result<Security> {
    let out = call(settings, "status").await?;
    let ps = server::output("docker", &["ps", "--format", "{{.Names}}\t{{.Ports}}"])
        .await
        .unwrap_or_default();
    Ok(parse(&out, &ps))
}

// Report UFW allow rules, not end-to-end reachability. Complex rules are inconclusive.
fn ufw_rule(lines: &[&str], port: u16, v6: bool) -> &'static str {
    let mut result = "none";
    'rules: for line in lines {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.contains("(v6)") != v6 {
            continue;
        }
        let Some((target, source)) = line
            .split_once(" ALLOW ")
            .or_else(|| line.split_once(" LIMIT "))
        else {
            continue;
        };
        let source = source.trim();
        let target = target.trim().trim_end_matches(" (v6)");
        if source.starts_with("OUT ") || source.starts_with("FWD ") || target.ends_with("/udp") {
            continue;
        }
        let target = target.strip_suffix("/tcp").unwrap_or(target);
        let matches = match target {
            "Anywhere" => true,
            "OpenSSH" => port == 22,
            _ => {
                let mut matched = false;
                for range in target.split(',') {
                    let (lo, hi) = range.split_once(':').unwrap_or((range, range));
                    let (Ok(lo), Ok(hi)) = (lo.parse::<u16>(), hi.parse::<u16>()) else {
                        result = "unknown";
                        continue 'rules;
                    };
                    matched |= (lo..=hi).contains(&port);
                }
                matched
            }
        };
        if matches {
            let src = source
                .strip_prefix("IN ")
                .unwrap_or(source)
                .trim()
                .trim_end_matches(" (v6)");
            if matches!(src, "Anywhere" | "0.0.0.0/0" | "::/0") {
                return "any";
            }
            // Only an unrestricted match is conclusive after an unfamiliar rule.
            if !valid_source(src) {
                result = "unknown";
            } else if result == "none" {
                result = "limited";
            }
        }
    }
    result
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
    let policies = get("policies");
    let info = get("access");
    let mut access = Access {
        policy: ["iptables ", "ip6tables "].map(|prefix| {
            match policies.iter().find_map(|s| s.strip_prefix(prefix)) {
                Some("DROP") => "deny",
                Some("ACCEPT") => "allow",
                _ => "unknown",
            }
            .into()
        }),
        available: info.contains(&format!("port {}", ssh.port).as_str()),
        drift: info.contains(&"drift"),
        ..Access::default()
    };
    for line in &info {
        if let Some((deadline, token)) = line
            .strip_prefix("deadline ")
            .and_then(|s| s.split_once(' '))
        {
            let now = chrono::Utc::now().timestamp();
            access.seconds = i32::try_from(
                deadline
                    .parse::<i64>()
                    .unwrap_or(0)
                    .saturating_sub(now)
                    .max(0),
            )
            .unwrap_or(0);
            access.pending = Some(token.into());
        }
        if let Some((port, sources)) = line.strip_prefix("# ").and_then(|s| s.split_once(' ')) {
            access.sources = words(sources);
            access.drift |= port != ssh.port.to_string() || !info.contains(&"verified");
        }
    }
    let active = ufw.as_deref() == Some("active");
    let rules = |port| {
        [false, true].map(|v6| {
            if active {
                ufw_rule(&ufw_lines, port, v6)
            } else {
                "unknown"
            }
        })
    };
    access.ssh_rules = rules(ssh.port).map(String::from);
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
    let closed = access.policy.iter().all(|p| p == "deny");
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
            } else {
                let pair = rules(port);
                if pair.contains(&"any") {
                    "allowed"
                } else if pair.contains(&"unknown") || !closed {
                    "unknown"
                } else if pair.contains(&"limited") {
                    "limited"
                } else {
                    "blocked"
                }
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
        access,
        ssh,
        fail2ban,
        updates,
        reboot: !get("reboot").is_empty(),
        auto_updates,
        sessions,
        failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_sources_and_default_policies() {
        let s = parse("### policies\niptables DROP\nip6tables ACCEPT\n### ufw\nStatus: active\n22/tcp  ALLOW IN  192.0.2.1\n22/tcp (v6)  LIMIT IN Anywhere (v6)\n### access\nport 22\n# 22 192.0.2.1\nverified\n", "");
        assert_eq!(s.access.policy, ["deny", "allow"]);
        assert_eq!(s.access.ssh_rules, ["limited", "any"]);
        assert!(s.access.available && !s.access.drift);
        assert_eq!(s.access.sources, ["192.0.2.1"]);
        assert_eq!(ufw_rule(&["20:25/tcp ALLOW IN Anywhere"], 22, false), "any");
        assert_eq!(ufw_rule(&["22/udp ALLOW IN Anywhere"], 22, false), "none");
    }

    #[test]
    fn unknown_rules_do_not_hide_unrestricted_access() {
        let complex = "443/tcp on eth0 ALLOW IN Anywhere";
        let limited = "22/tcp ALLOW IN 192.0.2.1";
        let public = "22/tcp ALLOW IN Anywhere";
        for lines in [
            [complex, public],
            [public, complex],
            ["22/tcp ALLOW IN Office", public],
        ] {
            assert_eq!(ufw_rule(&lines, 22, false), "any");
        }
        for lines in [[complex, limited], [limited, complex]] {
            assert_eq!(ufw_rule(&lines, 22, false), "unknown");
        }
        let lines = [
            "Custom (v6) ALLOW IN Anywhere (v6)",
            "5432/tcp (v6) ALLOW IN Anywhere (v6)",
        ];
        assert_eq!(ufw_rule(&lines, 5432, true), "any");
        assert_eq!(ufw_rule(&lines, 5432, false), "none");
    }

    #[test]
    fn incomplete_status_never_implies_protection() {
        let s = parse("### ports\nLISTEN 0 128 *:1234 *:*\n### ufw\nStatus: active\n### access\n# 2222 192.0.2.1", "");
        assert!(s.access.drift);
        assert_eq!(s.ports[0].reach, "unknown");
        assert_eq!(s.access.policy, ["unknown", "unknown"]);
    }

    #[test]
    fn check_trusted_networks() {
        for source in [
            "::/0",
            "0.0.0.0/0",
            "off",
            "192.0.2.1/33",
            "::1/129",
            "::1\n",
            "::/00",
        ] {
            assert!(!valid_source(source));
        }
        for source in ["2001:db8::/32", "192.0.2.1", "192.0.2.0/24"] {
            assert!(valid_source(source));
        }
    }
}
