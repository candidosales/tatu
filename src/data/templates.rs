//! Databases from a template: Compose files shipped in the binary. Each file's
//! `x-tatu` block names the database, the `.env` it starts with (`{name}`
//! and `{password}` filled in here) and its connection URL. Adding a database
//! is adding a file to `src/templates/` and a line to `ALL`.
use loco_rs::{hash, prelude::*};
use serde::Deserialize;
use std::fmt::Write as _;

const ALL: [(&str, &str); 5] = [
    ("postgres", include_str!("../templates/postgres.yaml")),
    ("mysql", include_str!("../templates/mysql.yaml")),
    ("mariadb", include_str!("../templates/mariadb.yaml")),
    ("mongodb", include_str!("../templates/mongodb.yaml")),
    ("redis", include_str!("../templates/redis.yaml")),
];

const PASSWORD_LENGTH: usize = 32;

#[derive(Deserialize)]
struct File {
    #[serde(rename = "x-tatu")]
    meta: Meta,
}

#[derive(Deserialize)]
pub struct Meta {
    pub name: String,
    pub version: String,
    /// The port inside the container; `TATU_PORT` maps it on `127.0.0.1`.
    pub port: u16,
    url: String,
    env: serde_yaml_ng::Mapping,
}

/// Every template, for the picker: `(id, meta)`.
///
/// # Errors
/// When a shipped file's `x-tatu` block does not parse.
pub fn list() -> Result<Vec<(&'static str, Meta)>> {
    ALL.iter().map(|(id, _)| Ok((*id, meta(id)?))).collect()
}

/// The template's Compose file.
///
/// # Errors
/// `unknown_template` for an id not in `ALL`.
pub fn compose(id: &str) -> Result<&'static str> {
    ALL.iter()
        .find(|(k, _)| *k == id)
        .map(|(_, f)| *f)
        .ok_or_else(|| Error::BadRequest(format!("unknown_template: {id}")))
}

/// # Errors
/// `unknown_template`, or when the file's `x-tatu` block does not parse.
pub fn meta(id: &str) -> Result<Meta> {
    let file: File = serde_yaml_ng::from_str(compose(id)?).map_err(Error::wrap)?;
    Ok(file.meta)
}

impl Meta {
    /// The `.env` a new database starts with: tatu's own `TATU_SLUG` and
    /// `TATU_PORT`, then the template's values with fresh passwords. Letters
    /// and digits only, so they never need escaping in a URL or in Compose.
    ///
    /// # Errors
    /// When no free local port can be had.
    pub fn env(&self, slug: &str) -> Result<String> {
        // ponytail: a free port now may be taken by start time; the deploy log says so.
        let port = std::net::TcpListener::bind("127.0.0.1:0")?
            .local_addr()?
            .port();
        let mut out = format!("TATU_SLUG={slug}\nTATU_PORT={port}\n");
        for (k, v) in &self.env {
            let (Some(k), Some(v)) = (k.as_str(), v.as_str()) else {
                continue;
            };
            let v = v
                .replace("{name}", &slug.replace('-', "_"))
                .replace("{password}", &hash::random_string(PASSWORD_LENGTH));
            let _ = writeln!(out, "{k}={v}");
        }
        Ok(out)
    }

    /// The URL apps on the `tatu` network connect with, from the current `.env`.
    #[must_use]
    pub fn url(&self, env: &str) -> String {
        env.lines()
            .filter_map(|l| l.split_once('='))
            .fold(self.url.clone(), |url, (k, v)| {
                url.replace(&format!("${{{}}}", k.trim()), v.trim())
            })
    }
}

/// The `TATU_PORT` in a database's `.env`, which an SSH tunnel reaches.
#[must_use]
pub fn tunnel_port(env: &str) -> Option<u16> {
    env.lines()
        .find_map(|l| l.strip_prefix("TATU_PORT="))
        .and_then(|p| p.trim().parse().ok())
}
