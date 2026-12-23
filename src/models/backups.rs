//! Nightly copies of every database, sealed with age and kept in an
//! S3-compatible bucket.
use std::{
    fmt::Display,
    fs::File,
    io::{BufReader, Read, Seek, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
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
/// Smallest upload part; S3 wants at least 5 MiB for every part but the last.
const PART: u64 = 8 * 1024 * 1024;
/// S3 takes at most 10,000 parts, so a big copy goes up in bigger ones.
const PARTS: u64 = 9_000;
/// One target's time to dump and upload. Without it, a dump waiting on a lock
/// or a dead connection would hold up every later run.
const LIMIT: Duration = Duration::from_hours(6);
/// `/tmp` is RAM on Debian 13; a dump may not fit there.
const TMP: &str = "/var/tmp";
static RUNNING: AtomicBool = AtomicBool::new(false);

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}

/// Loads the dump into a second database, then swaps it in: a failed restore
/// leaves the live one alone, and tables newer than the copy go away.
const PG_RESTORE: &str = r#"set -e
q() { psql -qU "$POSTGRES_USER" -d template1 -v ON_ERROR_STOP=1 "$@"; }
q -c 'DROP DATABASE IF EXISTS _tatu_restore' -c 'CREATE DATABASE _tatu_restore TEMPLATE template0'
pg_restore --exit-on-error --no-owner -U "$POSTGRES_USER" -d _tatu_restore
q -c "DROP DATABASE IF EXISTS \"$POSTGRES_DB\" WITH (FORCE)" -c "ALTER DATABASE _tatu_restore RENAME TO \"$POSTGRES_DB\"""#;

/// These cannot rename a database, so the live one is emptied first. `SHOW
/// CREATE` keeps its charset, and finds nothing if the database itself was
/// dropped. Grants outlive the drop.
macro_rules! sql_restore {
    ($cli:literal, $env:literal) => {
        concat!(
            "set -e\nexport MYSQL_PWD=\"$",
            $env,
            "_ROOT_PASSWORD\"; d=\"$",
            $env,
            "_DATABASE\"\n",
            "new=$(",
            $cli,
            " -uroot -NBre \"SHOW CREATE DATABASE \\`$d\\`\" | cut -f2)\n",
            $cli,
            " -uroot -e \"DROP DATABASE IF EXISTS \\`$d\\`; ${new:-CREATE DATABASE \\`$d\\`}\"\n",
            $cli,
            " -uroot \"$d\""
        )
    };
}

/// `(extension, dump, restore)` for a template. Both commands run with
/// `sh -c` in the app's `db` container, which holds the credentials in its env.
fn engine(template: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match template {
        "postgres" => (
            "dump",
            r#"pg_dump -Fc -U "$POSTGRES_USER" "$POSTGRES_DB""#,
            PG_RESTORE,
        ),
        "mysql" => (
            "sql",
            r#"MYSQL_PWD="$MYSQL_ROOT_PASSWORD" mysqldump -uroot --single-transaction --routines --events "$MYSQL_DATABASE""#,
            sql_restore!("mysql", "MYSQL"),
        ),
        "mariadb" => (
            "sql",
            r#"MYSQL_PWD="$MARIADB_ROOT_PASSWORD" mariadb-dump -uroot --single-transaction --routines --events "$MARIADB_DATABASE""#,
            sql_restore!("mariadb", "MARIADB"),
        ),
        "mongodb" => (
            "archive",
            r#"mongodump --archive --gzip -u "$MONGO_INITDB_ROOT_USERNAME" -p "$MONGO_INITDB_ROOT_PASSWORD" --authenticationDatabase admin"#,
            r#"mongorestore --archive --gzip --drop --stopOnError -u "$MONGO_INITDB_ROOT_USERNAME" -p "$MONGO_INITDB_ROOT_PASSWORD" --authenticationDatabase admin"#,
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

/// The age key every copy is sealed to. Without it no copy can be opened, so
/// the panel offers it for download.
///
/// # Errors
/// When the key file is missing or holds no key. A run never makes a new one:
/// the downloaded key would not open the copies that follow.
pub fn identity(settings: &Settings) -> Result<x25519::Identity> {
    let path = key_path(settings);
    std::fs::read_to_string(&path)
        .map_err(|e| Error::string(&format!("{}: {e}", path.display())))?
        .lines()
        .find(|l| l.starts_with("AGE-SECRET-KEY-"))
        .and_then(|l| l.parse().ok())
        .ok_or_else(|| Error::string(&format!("{} holds no age key", path.display())))
}

/// Makes the key unless the file exists.
///
/// # Errors
/// When the key file cannot be written.
pub fn ensure_identity(settings: &Settings) -> Result<()> {
    let path = key_path(settings);
    if path.exists() {
        return Ok(());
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
    Ok(())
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

/// The target's folder in the bucket. The key's last characters name the
/// server, so two servers sharing a bucket never delete each other's copies.
fn folder(to: &x25519::Recipient, target: &str) -> String {
    let key = to.to_string();
    format!("tatu-{}/{target}/", &key[key.len() - 8..])
}

/// Encrypts `src` into an unnamed file, which goes away when it is closed.
fn seal(mut src: impl Read, to: &x25519::Recipient) -> std::io::Result<File> {
    let enc = age::Encryptor::with_recipients(std::iter::once(to as &dyn age::Recipient))
        .map_err(std::io::Error::other)?;
    let mut w = enc.wrap_output(tempfile::tempfile_in(TMP)?)?;
    std::io::copy(&mut src, &mut w)?;
    let mut f = w.finish()?;
    f.rewind()?;
    Ok(f)
}

fn unseal<'a>(mut file: &'a File, id: &x25519::Identity) -> std::io::Result<impl Read + 'a> {
    file.rewind()?;
    let d = age::Decryptor::new(BufReader::new(file)).map_err(std::io::Error::other)?;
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

/// The copies in a folder, oldest first.
async fn list(store: &dyn StoreDriver, folder: &str) -> std::result::Result<Vec<String>, String> {
    let mut all: Vec<String> = store
        .list(Path::new(folder), false)
        .await
        .map_err(text)?
        .into_iter()
        .filter(|e| !e.is_dir)
        .map(|e| e.path)
        .collect();
    all.sort();
    Ok(all)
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
            updated_at: ActiveValue::set(chrono::Utc::now().into()),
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

    /// Whether the nightly run starts in the minute at `minute`: it is its
    /// time, or a target's newest run is from before the last time it was,
    /// because tatu was down or an earlier run was still going.
    ///
    /// # Errors
    /// On database errors.
    pub async fn due(&self, db: &DatabaseConnection, minute: DateTimeUtc) -> ModelResult<bool> {
        let Ok(when) = self.when() else {
            return Ok(false);
        };
        if when.due(minute) {
            return Ok(true);
        }
        for (target, _) in Self::targets(db).await? {
            if !self.on(&target) {
                continue;
            }
            if let Some(run) = backup_runs::Model::latest(db, &target).await? {
                // A new time counts from when it was saved.
                let since = run.created_at.max(self.updated_at).to_utc();
                if when.after(since).is_some_and(|t| t <= minute) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Backs up every target that is on, one after another. Does nothing
    /// while another run is going.
    ///
    /// # Errors
    /// On database errors.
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
            let ready = m
                .store()
                .and_then(|s| Ok((s, identity(settings).map_err(text)?.to_public())));
            // Every row goes in first: if tatu dies halfway, the targets left
            // read as interrupted instead of still showing an older success.
            let mut runs = Vec::new();
            for (target, engine) in Self::targets(db).await? {
                if m.on(&target) {
                    runs.push((
                        backup_runs::Model::start(db, &target, trigger).await?,
                        engine,
                    ));
                }
            }
            for (run, engine) in runs {
                let start = Instant::now();
                let out = match &ready {
                    Ok((s, to)) => {
                        tokio::time::timeout(LIMIT, m.one(db, s.as_ref(), to, &run.target, &engine))
                            .await
                            .unwrap_or_else(|_| {
                                Err(format!("not done after {} h", LIMIT.as_secs() / 3600))
                            })
                    }
                    Err(e) => Err(e.clone()),
                };
                if let Err(e) = &out {
                    tracing::warn!(what = %run.target, error = %e, "backup failed");
                }
                let ms = i64::try_from(start.elapsed().as_millis()).unwrap_or(i64::MAX);
                run.finish(db, ms, out).await?;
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
        let folder = folder(to, target);
        let to = to.clone();
        let (ext, sealed) = if target == PANEL {
            // A consistent copy while the panel keeps writing.
            let dir = tempfile::tempdir_in(TMP).map_err(text)?;
            let raw = dir.path().join("panel.sqlite");
            db.execute_unprepared(&format!("VACUUM INTO '{}'", raw.display()))
                .await
                .map_err(text)?;
            let sealed = tokio::task::spawn_blocking(move || seal(File::open(raw)?, &to))
                .await
                .map_err(text)?
                .map_err(text)?;
            ("sqlite", sealed)
        } else {
            let (ext, dump, _) = engine(template).ok_or("unknown engine")?;
            let id = container(target).await?;
            let sealed = tokio::task::spawn_blocking(move || {
                // `timeout` runs in the container: ending `docker exec` would
                // leave the dump there, holding its locks.
                let mut child = std::process::Command::new("docker")
                    .args(["exec", &id, "timeout", &LIMIT.as_secs().to_string()])
                    .args(["sh", "-c", dump])
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .map_err(text)?;
                let stdout = child.stdout.take().ok_or("no stdout")?;
                let mut stderr = child.stderr.take().ok_or("no stderr")?;
                // Read alongside stdout: mongodump logs every collection, and
                // stops for good once this pipe is full.
                let log = std::thread::spawn(move || {
                    let mut all = Vec::new();
                    let _ = stderr.read_to_end(&mut all);
                    all
                });
                let sealed = seal(stdout, &to);
                let status = child.wait().map_err(text)?;
                let log = log.join().unwrap_or_default();
                let sealed = sealed.map_err(text)?;
                if status.success() {
                    return Ok(sealed);
                }
                // The error is the last thing a dump writes.
                let log = String::from_utf8_lossy(&log);
                let log: Vec<char> = log.trim().chars().collect();
                Err(if log.is_empty() {
                    format!("dump stopped: {status}")
                } else {
                    log[log.len().saturating_sub(500)..].iter().collect()
                })
            })
            .await
            .map_err(text)??;
            (ext, sealed)
        };

        let key = format!("{folder}{stamp}.{ext}.age");
        let bytes = sealed.metadata().map_err(text)?.len();
        let part = PART.max(bytes / PARTS);
        let file = tokio::fs::File::from_std(sealed);
        let parts = futures_util::stream::unfold(file, move |mut f| async move {
            let mut buf = Vec::new();
            match (&mut f).take(part).read_to_end(&mut buf).await {
                Ok(0) => None,
                Ok(_) => Some((Ok(Bytes::from(buf)), f)),
                Err(e) => Some((Err(e), f)),
            }
        });
        store
            .upload_stream(Path::new(&key), BytesStream::from_body_stream(parts))
            .await
            .map_err(text)?;

        // The copy is made; an old one that stays does not undo that.
        if let Err(e) = self.prune(store, &folder).await {
            tracing::warn!(what = %target, error = %e, "old copies not deleted");
        }
        Ok((key, i64::try_from(bytes).unwrap_or(i64::MAX)))
    }

    async fn prune(
        &self,
        store: &dyn StoreDriver,
        folder: &str,
    ) -> std::result::Result<(), String> {
        let keep = usize::try_from(self.keep).unwrap_or(1);
        for old in list(store, folder).await?.iter().rev().skip(keep) {
            store.delete(Path::new(old)).await.map_err(text)?;
        }
        Ok(())
    }

    /// The target's copies in the bucket, oldest first.
    ///
    /// # Errors
    /// The driver's message, or an unreadable key.
    pub async fn copies(
        &self,
        settings: &Settings,
        target: &str,
    ) -> std::result::Result<Vec<String>, String> {
        let to = identity(settings).map_err(text)?.to_public();
        list(self.store()?.as_ref(), &folder(&to, target)).await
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
        let id = identity(settings).map_err(text)?;
        let store = self.store()?;
        let mut f = tokio::fs::File::from_std(tempfile::tempfile_in(TMP).map_err(text)?);
        let mut stream = store.get_stream(Path::new(key)).await.map_err(text)?;
        while let Some(chunk) = stream.next().await {
            f.write_all(&chunk.map_err(text)?).await.map_err(text)?;
        }
        f.flush().await.map_err(text)?;
        let sealed = f.into_std().await;
        // Opened to the end first: a wrong key or a cut copy stops here,
        // before the database is touched.
        let (sealed, id) = tokio::task::spawn_blocking(move || {
            std::io::copy(&mut unseal(&sealed, &id)?, &mut std::io::sink())?;
            Ok::<_, std::io::Error>((sealed, id))
        })
        .await
        .map_err(text)?
        .map_err(text)?;

        if target == PANEL {
            let name = key
                .rsplit('/')
                .next()
                .unwrap_or(key)
                .trim_end_matches(".age");
            let path = std::env::current_dir().map_err(text)?.join(name);
            let dst = path.clone();
            tokio::task::spawn_blocking(move || {
                let mut out = std::fs::OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .mode(0o600)
                    .open(&dst)?;
                std::io::copy(&mut unseal(&sealed, &id)?, &mut out)
            })
            .await
            .map_err(text)?
            .map_err(text)?;
            return Ok(path.display().to_string());
        }
        let template = apps::Model::find_by_slug(db, target)
            .await
            .map_err(text)?
            .template
            .unwrap_or_default();
        let (_, _, restore) = engine(&template).ok_or("not a database app")?;
        let cid = container(target).await?;
        tokio::task::spawn_blocking(move || {
            let mut child = std::process::Command::new("docker")
                .args(["exec", "-i", &cid, "sh", "-c", restore])
                .stdin(Stdio::piped())
                .spawn()
                .map_err(text)?;
            let mut stdin = child.stdin.take().ok_or("no stdin")?;
            let sent = std::io::copy(&mut unseal(&sealed, &id).map_err(text)?, &mut stdin);
            drop(stdin);
            // An engine that stops early also breaks the pipe; its own error is above.
            if !child.wait().map_err(text)?.success() {
                return Err(format!("{template} restore failed, see above"));
            }
            sent.map(drop).map_err(text)
        })
        .await
        .map_err(text)??;
        Ok(format!("{target} from {key}"))
    }
}
