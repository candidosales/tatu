//! Health checks of the machine Tatu runs on, each with the fix when it fails.
use std::{net::TcpStream, time::Duration};

use crate::dtos::server::Check;

const DISK_WARN: u32 = 80;
const DISK_BAD: u32 = 95;

/// stdout of a command, or `None` when it is missing or fails.
pub async fn output(cmd: &str, args: &[&str]) -> Option<String> {
    let run = tokio::process::Command::new(cmd)
        .args(args)
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(Duration::from_secs(10), run)
        .await
        .ok()?
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

const fn check(level: &'static str, title: String) -> Check {
    Check {
        level,
        title,
        detail: None,
        fix: None,
    }
}

pub async fn run() -> Vec<Check> {
    let mut checks = Vec::new();

    match output("docker", &["version", "--format", "{{.Server.Version}}"]).await {
        Some(v) => checks.push(check("ok", format!("Docker {v}"))),
        None => checks.push(Check {
            fix: Some("sudo systemctl start docker".into()),
            ..check("bad", "Docker não responde".into())
        }),
    }

    let caddy_up =
        TcpStream::connect_timeout(&([127, 0, 0, 1], 2019).into(), Duration::from_secs(1)).is_ok();
    let version = output("caddy", &["version"]).await;
    let version = version
        .as_deref()
        .and_then(|v| v.split_whitespace().next())
        .unwrap_or("");
    checks.push(if caddy_up {
        check(
            "ok",
            format!("Caddy {}", version.trim_start_matches('v'))
                .trim()
                .to_string(),
        )
    } else {
        Check {
            fix: Some("sudo systemctl start caddy".into()),
            ..check("bad", "Caddy parado".into())
        }
    });

    // `df -P` columns: filesystem, 1K blocks, used, available, capacity, mount.
    if let Some(df) = output("df", &["-Pk", "."]).await {
        let cols: Vec<&str> = df.lines().last().unwrap_or("").split_whitespace().collect();
        let kb = |i: usize| cols.get(i).and_then(|c| c.parse::<u64>().ok()).unwrap_or(0);
        let pct = cols
            .get(4)
            .and_then(|c| c.trim_end_matches('%').parse::<u32>().ok());
        if let Some(pct) = pct {
            let gb = |k: u64| k / 1024 / 1024;
            let size = format!("{} / {} GB", gb(kb(2)), gb(kb(1)));
            checks.push(if pct >= DISK_WARN {
                Check {
                    detail: Some(size),
                    fix: Some("docker image prune -af".into()),
                    ..check(
                        if pct >= DISK_BAD { "bad" } else { "warn" },
                        format!("Disco {pct}% cheio"),
                    )
                }
            } else {
                check("ok", format!("Disco {pct}%"))
            });
        }
    }

    // Docker writes its own iptables rules, so a port published on all
    // interfaces is public even behind ufw.
    let ps = output("docker", &["ps", "--format", "{{.Names}}\t{{.Ports}}"])
        .await
        .unwrap_or_default();
    let open = published(&ps);
    if open.is_empty() {
        checks.push(check("ok", "Nenhuma porta de container aberta".into()));
    }
    for (name, port, inner) in open {
        checks.push(Check {
            detail: Some("O Docker ignora o firewall. No compose:".into()),
            fix: Some(format!("ports: [\"127.0.0.1:{port}:{inner}\"]")),
            ..check(
                "bad",
                format!("{name} aberto para a internet na porta {port}"),
            )
        });
    }

    checks
}

/// `(container, host port, container port)` for each port Docker publishes on
/// all interfaces, from `docker ps --format '{{.Names}}\t{{.Ports}}'`.
#[must_use]
pub fn published(ps: &str) -> Vec<(String, String, String)> {
    let mut open = Vec::new();
    for line in ps.lines() {
        let Some((name, ports)) = line.split_once('\t') else {
            continue;
        };
        for mapping in ports.split(", ") {
            let Some((host, inner)) = mapping.split_once("->") else {
                continue;
            };
            let Some(port) = host
                .strip_prefix("0.0.0.0:")
                .or_else(|| host.strip_prefix("[::]:"))
                .or_else(|| host.strip_prefix(":::"))
            else {
                continue;
            };
            let inner = inner.split('/').next().unwrap_or(inner);
            if !open
                .iter()
                .any(|(n, p, _): &(String, String, String)| n == name && p == port)
            {
                open.push((name.to_string(), port.to_string(), inner.to_string()));
            }
        }
    }
    open
}
