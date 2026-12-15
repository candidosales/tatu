//! Health checks of the machine Tatu runs on, each with the fix when it fails.
use std::time::Duration;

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

fn check(level: &'static str, code: &'static str, args: &[&str]) -> Check {
    Check {
        level,
        code,
        args: args.iter().map(ToString::to_string).collect(),
        fix: None,
    }
}

pub async fn run() -> Vec<Check> {
    let mut checks = Vec::new();

    match output("docker", &["version", "--format", "{{.Server.Version}}"]).await {
        Some(v) => checks.push(check("ok", "docker", &[&v])),
        None => checks.push(Check {
            fix: Some("sudo systemctl start docker".into()),
            ..check("bad", "docker_down", &[])
        }),
    }

    let caddy_up = tokio::time::timeout(
        Duration::from_secs(1),
        tokio::net::TcpStream::connect(("127.0.0.1", 2019)),
    )
    .await
    .is_ok_and(|c| c.is_ok());
    let version = output("caddy", &["version"]).await;
    let version = version
        .as_deref()
        .and_then(|v| v.split_whitespace().next())
        .unwrap_or("");
    checks.push(if caddy_up {
        check("ok", "caddy", &[version.trim_start_matches('v')])
    } else {
        Check {
            fix: Some("sudo systemctl start caddy".into()),
            ..check("bad", "caddy_down", &[])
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
                    fix: Some("docker image prune -af".into()),
                    ..check(
                        if pct >= DISK_BAD { "bad" } else { "warn" },
                        "disk_full",
                        &[&pct.to_string(), &size],
                    )
                }
            } else {
                check("ok", "disk", &[&pct.to_string()])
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
        checks.push(check("ok", "no_open_ports", &[]));
    }
    for (name, port, inner) in open {
        checks.push(Check {
            fix: Some(format!("ports: [\"127.0.0.1:{port}:{inner}\"]")),
            ..check("bad", "port_open", &[&name, &port])
        });
    }

    checks
}

/// `(container, host port, container port)` for each port Docker publishes
/// beyond loopback (all interfaces or a specific address), from `docker ps --format '{{.Names}}\t{{.Ports}}'`.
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
            let Some((addr, port)) = host.rsplit_once(':') else {
                continue;
            };
            let addr = addr.trim_start_matches('[').trim_end_matches(']');
            if addr
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
            {
                continue;
            }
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

/// The running release, and the newest one on GitHub when it is newer.
pub async fn version(cache: &loco_rs::cache::Cache) -> crate::dtos::server::Version {
    let current = env!("CARGO_PKG_VERSION");
    // ponytail: a failed lookup is cached too, so GitHub is asked at most every 6 h.
    let latest: Option<String> = cache
        .get_or_insert_with_expiry("latest_release", Duration::from_hours(6), async {
            Ok(latest_release().await)
        })
        .await
        .ok()
        .flatten();
    let parts = |v: &str| -> Vec<u32> { v.split('.').map_while(|p| p.parse().ok()).collect() };
    crate::dtos::server::Version {
        current: current.into(),
        build: option_env!("BUILD_SHA")
            .or(option_env!("GITHUB_SHA"))
            .map_or("dev", |s| &s[..s.len().min(7)])
            .into(),
        latest: latest.filter(|l| parts(l) > parts(current)),
    }
}

async fn latest_release() -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Release {
        tag_name: String,
    }
    let r: Release = reqwest::Client::new()
        .get("https://api.github.com/repos/candidosales/tatu/releases/latest")
        .header("user-agent", "tatu")
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    Some(r.tag_name.trim_start_matches('v').into())
}
