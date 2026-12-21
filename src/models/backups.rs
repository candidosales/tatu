//! Nightly copies of every database, sealed with age and kept in an
//! S3-compatible bucket.
use std::{
    fmt::Display,
    io::{BufReader, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

use age::{secrecy::ExposeSecret, x25519};
use bytes::Bytes;
use futures_util::StreamExt;
use loco_rs::{
    prelude::*,
    storage::{
        drivers::{aws, StoreDriver},
        stream::BytesStream,
    },
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub use super::_entities::backups::{self, ActiveModel, Entity, Model};
use super::{apps, backup_runs, cron_jobs::When};
use crate::{data::settings::Settings, dtos::backups::BackupsPatch};

/// The target name of the panel's own database.
pub const PANEL: &str = "_panel";
/// Upload part size; S3 wants at least 5 MiB for every part but the last.
const PART: u64 = 8 * 1024 * 1024;
static RUNNING: AtomicBool = AtomicBool::new(false);

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}

/// `(extension, dump, restore)` for a template. Both commands run with
/// `sh -c` in the app's `db` container, which holds the credentials in its env.
fn engine(template: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match template {
        "postgres" => (
            "dump",
            r#"pg_dump -Fc -U "$POSTGRES_USER" "$POSTGRES_DB""#,
            r#"pg_restore --clean --if-exists --no-owner -U "$POSTGRES_USER" -d "$POSTGRES_DB""#,
        ),
        "mysql" => (
            "sql",
            r#"MYSQL_PWD="$MYSQL_ROOT_PASSWORD" mysqldump -uroot --single-transaction --routines --events "$MYSQL_DATABASE""#,
            r#"MYSQL_PWD="$MYSQL_ROOT_PASSWORD" mysql -uroot "$MYSQL_DATABASE""#,
        ),
        "mariadb" => (
            "sql",
            r#"MYSQL_PWD="$MARIADB_ROOT_PASSWORD" mariadb-dump -uroot --single-transaction --routines --events "$MARIADB_DATABASE""#,
            r#"MYSQL_PWD="$MARIADB_ROOT_PASSWORD" mariadb -uroot "$MARIADB_DATABASE""#,
        ),
        "mongodb" => (
            "archive",
            r#"mongodump --archive --gzip -u "$MONGO_INITDB_ROOT_USERNAME" -p "$MONGO_INITDB_ROOT_PASSWORD" --authenticationDatabase admin"#,
            r#"mongorestore --archive --gzip --drop -u "$MONGO_INITDB_ROOT_USERNAME" -p "$MONGO_INITDB_ROOT_PASSWORD" --authenticationDatabase admin"#,
        ),
        _ => return None,
    })
}

/// A bucket error reads as its kind and the S3 message (`PermissionDenied:
/// Access Denied.`), not opendal's request dump.
fn text(e: impl Display) -> String {
    let s = e.to_string();
    match (s.split_once(" ("), s.split_once("message: \"")) {
        (Some((kind, _)), Some((_, rest))) => {
            format!("{kind}: {}", rest.split('"').next().unwrap_or_default())
        }
        _ => s,
    }
}

/// Backblaze and AWS name the region in the endpoint; R2 and `MinIO` take `auto`.
fn region(endpoint: &str) -> String {
    let host = reqwest::Url::parse(endpoint)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();
    match host.split('.').collect::<Vec<_>>()[..] {
        ["s3", r, "backblazeb2" | "amazonaws", "com"] => r.into(),
        ["s3", "amazonaws", "com"] => "us-east-1".into(),
        _ => "auto".into(),
    }
}

/// The age key every copy is sealed to, made on first use. Without it no
/// copy can be opened, so the panel offers it for download.
///
/// # Errors
/// When the key file cannot be read or written.
pub fn identity(settings: &Settings) -> Result<x25519::Identity> {
    let path = key_path(settings);
    if let Ok(text) = std::fs::read_to_string(&path) {
        return text
            .lines()
            .find(|l| l.starts_with("AGE-SECRET-KEY-"))
            .and_then(|l| l.parse().ok())
            .ok_or_else(|| Error::string(&format!("{} holds no age key", path.display())));
    }
    let id = x25519::Identity::generate();
    std::fs::create_dir_all(&settings.keys_dir)?;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    writeln!(
        f,
        "# public key: {}\n{}",
        id.to_public(),
        id.to_string().expose_secret()
    )?;
    Ok(id)
}

/// The key file in `age-keygen`'s format, which `age -d -i` reads.
#[must_use]
pub fn key_path(settings: &Settings) -> PathBuf {
    settings.keys_dir.join("_backup.age")
}

#[must_use]
pub fn running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}

/// Encrypts `src` into a new file at `out`; its size.
fn seal(mut src: impl Read, to: &x25519::Recipient, out: &Path) -> std::io::Result<i64> {
    let enc = age::Encryptor::with_recipients(std::iter::once(to as &dyn age::Recipient))
        .map_err(std::io::Error::other)?;
    let mut w = enc.wrap_output(std::fs::File::create(out)?)?;
    std::io::copy(&mut src, &mut w)?;
    w.finish()?;
    Ok(i64::try_from(std::fs::metadata(out)?.len()).unwrap_or(i64::MAX))
}

fn unseal(path: &Path, id: &x25519::Identity) -> std::io::Result<impl Read> {
    let d = age::Decryptor::new(BufReader::new(std::fs::File::open(path)?))
        .map_err(std::io::Error::other)?;
    d.decrypt(std::iter::once(id as &dyn age::Identity))
        .map_err(std::io::Error::other)
}

/// The running `db` container of the app.
async fn container(slug: &str) -> std::result::Result<String, String> {
    let out = tokio::process::Command::new("docker")
        .args(["ps", "-q", "--filter"])
        .arg(format!("label=com.docker.compose.project={slug}"))
        .args(["--filter", "label=com.docker.compose.service=db"])
        .output()
        .await
        .map_err(text)?;
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .map(String::from)
        .ok_or_else(|| "the db container is not running".into())
}

impl Model {
    /// The saved settings, else 03:00 UTC keeping 14 copies.
    ///
    /// # Errors
    /// On database errors.
    pub async fn current(db: &DatabaseConnection) -> ModelResult<Self> {
        let now = chrono::Utc::now().into();
        Ok(Entity::find().one(db).await?.unwrap_or(Self {
            created_at: now,
            updated_at: now,
            id: 0,
            endpoint: None,
            bucket: None,
            access_key: None,
            secret_key: None,
            at: "03:00".into(),
            tz: "UTC".into(),
            keep: 14,
            off: String::new(),
        }))
    }

    #[must_use]
    pub fn on(&self, target: &str) -> bool {
        !self.off.split(',').any(|t| t == target)
    }

    /// When the nightly run starts.
    ///
    /// # Errors
    /// A message code when the time or timezone is invalid.
    pub fn when(&self) -> std::result::Result<When, String> {
        let hm = self
            .at
            .split_once(':')
            .filter(|_| self.at.len() == 5)
            .and_then(|(h, m)| Some((h.parse::<u8>().ok()?, m.parse::<u8>().ok()?)))
            .filter(|(h, m)| *h < 24 && *m < 60)
            .ok_or("backups.bad_time")?;
        When::parse(&format!("{} {} * * *", hm.1, hm.0), &self.tz)
    }

    /// The bucket, once every field is set.
    ///
    /// # Errors
    /// `backups.not_set`, or the driver's message.
    pub fn store(&self) -> std::result::Result<Box<dyn StoreDriver>, String> {
        let (Some(endpoint), Some(bucket), Some(key), Some(secret)) = (
            &self.endpoint,
            &self.bucket,
            &self.access_key,
            &self.secret_key,
        ) else {
            return Err("backups.not_set".into());
        };
        aws::with_credentials_and_endpoint(
            bucket,
            &region(endpoint),
            endpoint,
            aws::Credential {
                key_id: key.clone(),
                secret_key: secret.clone(),
                token: None,
            },
        )
        .map_err(text)
    }

    /// The settings with the panel's changes applied, checked.
    ///
    /// # Errors
    /// `BadRequest` with a message code.
    pub fn apply(mut self, p: BackupsPatch) -> Result<Self> {
        let fill = |v: String| Some(v.trim().to_string()).filter(|s| !s.is_empty());
        if let Some(v) = p.endpoint {
            self.endpoint = fill(v);
        }
        if let Some(v) = p.bucket {
            self.bucket = fill(v);
        }
        if let Some(v) = p.access_key {
            self.access_key = fill(v);
        }
        if let Some(v) = p.secret_key.and_then(fill) {
            self.secret_key = Some(v);
        }
        if let Some(v) = p.at {
            self.at = v;
        }
        if let Some(v) = p.tz {
            self.tz = v;
        }
        self.keep = p.keep.unwrap_or(self.keep);
        if let Some(v) = p.off {
            self.off = v.join(",");
        }
        self.when().map_err(Error::BadRequest)?;
        if !(1..=365).contains(&self.keep) {
            return Err(Error::BadRequest("backups.bad_keep".into()));
        }
        if !self.endpoint.as_deref().is_none_or(|u| {
            reqwest::Url::parse(u).is_ok_and(|u| matches!(u.scheme(), "http" | "https"))
        }) {
            return Err(Error::BadRequest("backups.bad_url".into()));
        }
        Ok(self)
    }

    /// # Errors
    /// `BadRequest` with a message code; database errors.
    pub async fn save(db: &DatabaseConnection, p: BackupsPatch) -> Result<Self> {
        let m = Self::current(db).await?.apply(p)?;
        let row = ActiveModel {
            endpoint: ActiveValue::set(m.endpoint.clone()),
            bucket: ActiveValue::set(m.bucket.clone()),
            access_key: ActiveValue::set(m.access_key.clone()),
            secret_key: ActiveValue::set(m.secret_key.clone()),
            at: ActiveValue::set(m.at.clone()),
            tz: ActiveValue::set(m.tz.clone()),
            keep: ActiveValue::set(m.keep),
            off: ActiveValue::set(m.off.clone()),
            ..Default::default()
        };
        Ok(if m.id == 0 {
            row.insert(db).await?
        } else {
            ActiveModel {
                id: ActiveValue::unchanged(m.id),
                ..row
            }
            .update(db)
            .await?
        })
    }

    /// Writes and deletes a small object, to prove the bucket takes uploads.
    ///
    /// # Errors
    /// The driver's message.
    pub async fn test(&self) -> std::result::Result<(), String> {
        let store = self.store()?;
        let path = Path::new("_tatu-test");
        store
            .upload(path, &Bytes::from_static(b"ok"))
            .await
            .map_err(text)?;
        store.delete(path).await.map_err(text)
    }

    /// `(target, engine)` for the panel and every app made from a database template.
    ///
    /// # Errors
    /// On database errors.
    pub async fn targets(db: &DatabaseConnection) -> ModelResult<Vec<(String, String)>> {
        let mut out = vec![(PANEL.to_string(), "sqlite".to_string())];
        out.extend(apps::Model::all(db).await?.into_iter().filter_map(|a| {
            a.template
                .filter(|t| engine(t).is_some())
                .map(|t| (a.slug, t))
        }));
        Ok(out)
    }

    /// Backs up every target that is on, one after another. Does nothing
    /// while another run is going.
    ///
    /// # Errors
    /// On database errors or an unreadable key.
    pub async fn run_all(
        db: &DatabaseConnection,
        settings: &Settings,
        trigger: &str,
    ) -> Result<()> {
        if RUNNING.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let out = async {
            let m = Self::current(db).await?;
            let store = m.store();
            let to = identity(settings)?.to_public();
            for (target, engine) in Self::targets(db).await? {
                if !m.on(&target) {
                    continue;
                }
                let start = Instant::now();
                let out = match &store {
                    Ok(s) => m.one(db, s.as_ref(), &to, &target, &engine).await,
                    Err(e) => Err(e.clone()),
                };
                if let Err(e) = &out {
                    tracing::warn!(what = %target, error = %e, "backup failed");
                }
                let ms = i64::try_from(start.elapsed().as_millis()).unwrap_or(i64::MAX);
                backup_runs::Model::record(db, &target, trigger, ms, out).await?;
            }
            Ok(())
        }
        .await;
        RUNNING.store(false, Ordering::SeqCst);
        out
    }

    /// Dumps, seals and uploads one target, then deletes its copies past `keep`.
    async fn one(
        &self,
        db: &DatabaseConnection,
        store: &dyn StoreDriver,
        to: &x25519::Recipient,
        target: &str,
        template: &str,
    ) -> std::result::Result<(String, i64), String> {
        let stamp = chrono::Utc::now().format("%Y-%m-%dT%H%M%SZ");
        let sealed = std::env::temp_dir().join(format!("tatu-backup-{target}.age"));
        let (to, out) = (to.clone(), sealed.clone());
        let (ext, bytes) = if target == PANEL {
            // A consistent copy while the panel keeps writing.
            let raw = std::env::temp_dir().join("tatu-backup-panel.sqlite");
            let _ = std::fs::remove_file(&raw);
            db.execute_unprepared(&format!("VACUUM INTO '{}'", raw.display()))
                .await
                .map_err(text)?;
            let bytes = tokio::task::spawn_blocking(move || {
                let n = seal(std::fs::File::open(&raw)?, &to, &out);
                let _ = std::fs::remove_file(&raw);
                n
            })
            .await
            .map_err(text)?
            .map_err(text)?;
            ("sqlite", bytes)
        } else {
            let (ext, dump, _) = engine(template).ok_or("unknown engine")?;
            let id = container(target).await?;
            let bytes = tokio::task::spawn_blocking(move || {
                let mut child = std::process::Command::new("docker")
                    .args(["exec", &id, "sh", "-c", dump])
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .map_err(text)?;
                let stdout = child.stdout.take().ok_or("no stdout")?;
                let n = seal(stdout, &to, &out).map_err(text);
                let done = child.wait_with_output().map_err(text)?;
                if !done.status.success() {
                    let err = String::from_utf8_lossy(&done.stderr);
                    return Err(err.trim().chars().take(500).collect());
                }
                n
            })
            .await
            .map_err(text)??;
            (ext, bytes)
        };

        let key = format!("{target}/{stamp}.{ext}.age");
        let file = tokio::fs::File::open(&sealed).await.map_err(text)?;
        let parts = futures_util::stream::unfold(file, |mut f| async move {
            let mut buf = Vec::new();
            match (&mut f).take(PART).read_to_end(&mut buf).await {
                Ok(0) => None,
                Ok(_) => Some((Ok(Bytes::from(buf)), f)),
                Err(e) => Some((Err(e), f)),
            }
        });
        let up = store
            .upload_stream(Path::new(&key), BytesStream::from_body_stream(parts))
            .await;
        let _ = tokio::fs::remove_file(&sealed).await;
        up.map_err(text)?;

        let keep = usize::try_from(self.keep).unwrap_or(1);
        for old in self.copies(store, target).await?.iter().rev().skip(keep) {
            store.delete(Path::new(old)).await.map_err(text)?;
        }
        Ok((key, bytes))
    }

    /// The target's copies in the bucket, oldest first.
    ///
    /// # Errors
    /// The driver's message.
    pub async fn copies(
        &self,
        store: &dyn StoreDriver,
        target: &str,
    ) -> std::result::Result<Vec<String>, String> {
        let mut all: Vec<String> = store
            .list(Path::new(&format!("{target}/")), false)
            .await
            .map_err(text)?
            .into_iter()
            .filter(|e| !e.is_dir)
            .map(|e| e.path)
            .collect();
        all.sort();
        Ok(all)
    }

    /// Downloads and opens a copy. An app's goes back into its running `db`
    /// container; the panel's is written to the current directory. What was
    /// written.
    ///
    /// # Errors
    /// The driver's, docker's or the engine's message.
    pub async fn restore(
        &self,
        db: &DatabaseConnection,
        settings: &Settings,
        target: &str,
        key: &str,
    ) -> std::result::Result<String, String> {
        let store = self.store()?;
        let sealed = std::env::temp_dir().join("tatu-restore.age");
        let mut f = tokio::fs::File::create(&sealed).await.map_err(text)?;
        let mut stream = store.get_stream(Path::new(key)).await.map_err(text)?;
        while let Some(chunk) = stream.next().await {
            f.write_all(&chunk.map_err(text)?).await.map_err(text)?;
        }
        f.flush().await.map_err(text)?;
        let id = identity(settings).map_err(text)?;

        let out = if target == PANEL {
            let name = key
                .rsplit('/')
                .next()
                .unwrap_or(key)
                .trim_end_matches(".age");
            let path = std::env::current_dir().map_err(text)?.join(name);
            let (src, dst) = (sealed.clone(), path.clone());
            tokio::task::spawn_blocking(move || {
                std::io::copy(&mut unseal(&src, &id)?, &mut std::fs::File::create(&dst)?)
            })
            .await
            .map_err(text)?
            .map_err(text)?;
            path.display().to_string()
        } else {
            let template = apps::Model::find_by_slug(db, target)
                .await
                .map_err(text)?
                .template
                .unwrap_or_default();
            let (_, _, restore) = engine(&template).ok_or("not a database app")?;
            let cid = container(target).await?;
            let src = sealed.clone();
            tokio::task::spawn_blocking(move || {
                let mut child = std::process::Command::new("docker")
                    .args(["exec", "-i", &cid, "sh", "-c", restore])
                    .stdin(Stdio::piped())
                    .spawn()
                    .map_err(text)?;
                let mut stdin = child.stdin.take().ok_or("no stdin")?;
                std::io::copy(&mut unseal(&src, &id).map_err(text)?, &mut stdin).map_err(text)?;
                drop(stdin);
                if child.wait().map_err(text)?.success() {
                    Ok(())
                } else {
                    Err(format!("{template} restore failed, see above"))
                }
            })
            .await
            .map_err(text)??;
            format!("{target} from {key}")
        };
        let _ = tokio::fs::remove_file(&sealed).await;
        Ok(out)
    }
}
