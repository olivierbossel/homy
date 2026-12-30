//! `homy-server backup <file>` and `homy-server restore <file>`, `backups <folder>` and
//! `check-backup <file>`.
//!
//! An archive is a `tar.gz` with `manifest.json`, `db.dump` (`pg_dump -Fc`) and `files.tar`
//! (`HOMY_DATA_DIR` without `postgres/`, `backups/` and the lock; `secret.key` included): the
//! layout of `deploy/backup.sh`, plus the manifest, so both kinds restore the same way.

use crate::config::Config;
use homy_db::embedded::{self, Embedded, Layout, Runtime};
use homy_db::tools::{PgTools, Target};
use homy_db::{MIGRATOR, Mode, update};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

/// Top-level entries of the data folder that are never copied nor replaced.
const SKIP: &[&str] = &["postgres", "backups", "homy.lock"];

#[derive(Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub server_version: String,
    pub schema_version: i64,
    pub created_at: String,
    pub database: String,
    /// Where uploaded files are kept when they aren't in the archive (S3, WebDAV, a folder
    /// outside the data folder).
    #[serde(default)]
    pub files_not_included: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("{0}")]
    Message(String),
    #[error(transparent)]
    Open(#[from] homy_db::OpenError),
    #[error(transparent)]
    Embedded(#[from] embedded::EmbeddedError),
    #[error(transparent)]
    Tool(#[from] homy_db::tools::ToolError),
    #[error("{0}")]
    Db(#[from] sqlx::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

fn msg(s: impl Into<String>) -> BackupError {
    BackupError::Message(s.into())
}

/// A database reached for a command: its pool, programs, and what keeps it alive.
struct Reached {
    pool: PgPool,
    tools: PgTools,
    target: Target,
    mode: Mode,
    _embedded: Option<Embedded>,
    _lock: Option<File>,
}

/// Reach the database for `backup`: the running server's, or one we start.
async fn reach_for_backup(config: &Config) -> Result<Reached, BackupError> {
    let layout = Layout::new(&config.data_dir);
    let lock = embedded::try_lock(&layout.lock)?;
    match (&config.database_url, lock) {
        (Some(url), lock) => Ok(Reached {
            pool: homy_db::connect(url).await?,
            tools: PgTools::locate(runtime_bin(config).as_deref()),
            target: Target::from_url(url)?,
            mode: Mode::External,
            _embedded: None,
            _lock: lock,
        }),
        // A server is running: use its database.
        (None, None) => {
            let (options, target) = embedded::attach(&config.data_dir)?;
            let runtime = Runtime::resolve(&config.data_dir)?;
            Ok(Reached {
                pool: homy_db::connect_with(options).await?,
                tools: PgTools {
                    bin: Some(runtime.root.join("bin")),
                },
                target,
                mode: Mode::BuiltIn,
                _embedded: None,
                _lock: None,
            })
        }
        (None, Some(lock)) => {
            if !layout.exists() {
                return Err(msg(format!(
                    "no database in {}: nothing to back up",
                    config.data_dir.display()
                )));
            }
            let runtime = Runtime::resolve(&config.data_dir)?;
            let pg = Embedded::start_locked(&config.data_dir, runtime, lock).await?;
            Ok(Reached {
                pool: homy_db::connect_with(pg.options()).await?,
                tools: pg.tools(),
                target: pg.target(),
                mode: Mode::BuiltIn,
                _embedded: Some(pg),
                _lock: None,
            })
        }
    }
}

fn runtime_bin(config: &Config) -> Option<PathBuf> {
    embedded::available()
        .then(|| Runtime::resolve(&config.data_dir).ok())
        .flatten()
        .map(|r| r.root.join("bin"))
}

fn files_elsewhere(config: &Config) -> Option<String> {
    match &config.storage {
        homy_storage::Backend::Folder { path } => {
            let inside = path.is_relative() || path.starts_with(&config.data_dir);
            (!inside).then(|| format!("folder {}", path.display()))
        }
        homy_storage::Backend::S3 { bucket, .. } => Some(format!("S3 bucket {bucket}")),
        _ => Some("the configured file storage".into()),
    }
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// Write a backup of the database and the data folder to `out`.
pub async fn backup(config: &Config, out: &Path) -> Result<Manifest, BackupError> {
    let db = reach_for_backup(config).await?;
    let work = work_dir(out)?;
    let result = async {
        db.tools.dump(&db.target, &work.join("db.dump")).await?;
        let manifest = Manifest {
            format: 1,
            server_version: env!("CARGO_PKG_VERSION").into(),
            schema_version: update::schema_version(&db.pool).await?,
            created_at: now(),
            database: db.mode.as_str().into(),
            files_not_included: files_elsewhere(config),
        };
        fs::write(
            work.join("manifest.json"),
            serde_json::to_vec_pretty(&manifest).map_err(|e| msg(e.to_string()))?,
        )?;
        let data_dir = config.data_dir.clone();
        let (w, o) = (work.clone(), out.to_path_buf());
        tokio::task::spawn_blocking(move || pack(&data_dir, &w, &o))
            .await
            .map_err(|e| msg(e.to_string()))??;
        Ok::<_, BackupError>(manifest)
    }
    .await;
    db.pool.close().await;
    let _ = fs::remove_dir_all(&work);
    result
}

fn work_dir(near: &Path) -> Result<PathBuf, BackupError> {
    let parent = near
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let dir = parent.join(format!(".homy-work-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn pack(data_dir: &Path, work: &Path, out: &Path) -> Result<(), BackupError> {
    let canon = |p: &Path| {
        p.parent()
            .and_then(|d| fs::canonicalize(d).ok())
            .map(|d| d.join(p.file_name().unwrap_or_default()))
    };
    // Never copy the backup being written, nor its work folder.
    let skip: Vec<PathBuf> = [
        canon(out),
        canon(&out.with_extension("partial")),
        canon(work),
    ]
    .into_iter()
    .flatten()
    .collect();
    {
        let mut files = tar::Builder::new(File::create(work.join("files.tar"))?);
        files.follow_symlinks(false);
        if data_dir.exists() {
            let root = fs::canonicalize(data_dir)?;
            add_tree(&mut files, &root, Path::new(""), &skip, true)?;
        }
        files.finish()?;
    }
    let partial = out.with_extension("partial");
    {
        let gz =
            flate2::write::GzEncoder::new(File::create(&partial)?, flate2::Compression::default());
        let mut tar = tar::Builder::new(gz);
        for name in ["manifest.json", "db.dump", "files.tar"] {
            tar.append_path_with_name(work.join(name), name)?;
        }
        tar.into_inner()?.finish()?.sync_all()?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&partial, fs::Permissions::from_mode(0o600))?;
    }
    fs::rename(&partial, out)?;
    Ok(())
}

fn add_tree<W: std::io::Write>(
    tar: &mut tar::Builder<W>,
    dir: &Path,
    rel: &Path,
    skip: &[PathBuf],
    top: bool,
) -> Result<(), BackupError> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name();
        let name_s = name.to_string_lossy();
        if (top && SKIP.contains(&name_s.as_ref())) || name_s.starts_with(".homy-") {
            continue;
        }
        let path = e.path();
        if skip.contains(&path) {
            continue;
        }
        let rel = rel.join(&name);
        let kind = e.file_type()?;
        if kind.is_dir() {
            tar.append_dir(&rel, &path)?;
            add_tree(tar, &path, &rel, skip, false)?;
        } else if kind.is_file() {
            add_file(tar, &path, &rel)?;
        } else {
            // Symlinks, kept as links.
            tar.append_path_with_name(&path, &rel)?;
        }
    }
    Ok(())
}

/// Add a file as long as it is now. The server may be running: a file that grows meanwhile is cut
/// there, one that shrinks is filled with zeros, and one deleted since it was listed is left out.
/// (`tar` itself writes a broken archive, or gives up, when a file changes under it.)
fn add_file<W: std::io::Write>(
    tar: &mut tar::Builder<W>,
    path: &Path,
    rel: &Path,
) -> Result<(), BackupError> {
    use std::io::Read;
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    let meta = file.metadata()?;
    let mut header = tar::Header::new_gnu();
    header.set_metadata(&meta);
    let exact = file.chain(std::io::repeat(0)).take(meta.len());
    tar.append_data(&mut header, rel, exact)?;
    Ok(())
}

/// What a restore did.
#[derive(Debug)]
pub struct Restored {
    pub manifest: Option<Manifest>,
    /// Where the files the restore replaced were moved.
    pub previous_files: Option<PathBuf>,
}

/// Restore `archive` into the configured database and data folder. The database must be empty
/// unless `replace`.
pub async fn restore(
    config: &Config,
    archive: &Path,
    replace: bool,
) -> Result<Restored, BackupError> {
    let layout = Layout::new(&config.data_dir);
    let lock = embedded::try_lock(&layout.lock)?.ok_or_else(|| {
        msg(format!(
            "a Homy server is running on {}: stop it before restoring",
            config.data_dir.display()
        ))
    })?;
    let work = work_dir(&config.data_dir.join("x"))?;
    let result = restore_locked(config, archive, replace, &work, lock).await;
    let _ = fs::remove_dir_all(&work);
    result
}

async fn restore_locked(
    config: &Config,
    archive: &Path,
    replace: bool,
    work: &Path,
    lock: File,
) -> Result<Restored, BackupError> {
    // A bare `pg_dump -Fc` file (a pre-update backup): the database only, files untouched.
    let mut magic = [0u8; 5];
    let bare_dump = {
        use std::io::Read;
        File::open(archive)
            .and_then(|mut f| f.read_exact(&mut magic))
            .is_ok()
            && &magic == b"PGDMP"
    };
    if bare_dump {
        fs::copy(archive, work.join("db.dump"))?;
    } else {
        let (a, w) = (archive.to_path_buf(), work.to_path_buf());
        tokio::task::spawn_blocking(move || -> std::io::Result<()> {
            let mut t = tar::Archive::new(flate2::read::GzDecoder::new(File::open(a)?));
            t.unpack(w)
        })
        .await
        .map_err(|e| msg(e.to_string()))?
        .map_err(|e| msg(format!("cannot read {}: {e}", archive.display())))?;
    }
    let dump = work.join("db.dump");
    let files = work.join("files.tar");
    if !dump.is_file() || (!bare_dump && !files.is_file()) {
        return Err(msg(format!("{} is not a Homy backup", archive.display())));
    }
    let manifest: Option<Manifest> = fs::read(work.join("manifest.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());

    // Start or reach the database.
    let (pool, tools, target, _pg) = match &config.database_url {
        Some(url) => (
            homy_db::connect(url).await?,
            PgTools::locate(runtime_bin(config).as_deref()),
            Target::from_url(url)?,
            None,
        ),
        None => {
            let runtime = Runtime::resolve(&config.data_dir)?;
            let pg = Embedded::start_locked(&config.data_dir, runtime, lock).await?;
            let pool = homy_db::connect_with(pg.options()).await?;
            (pool, pg.tools(), pg.target(), Some(pg))
        }
    };

    if let Err(e) = not_newer(&tools, &dump, manifest.as_ref()).await {
        pool.close().await;
        return Err(e);
    }

    let tables: i64 =
        sqlx::query_scalar("SELECT count(*) FROM pg_tables WHERE schemaname = 'public'")
            .fetch_one(&pool)
            .await?;
    if tables > 0 {
        if !replace {
            pool.close().await;
            return Err(msg(
                "the database is not empty: add --replace to replace its contents with the backup",
            ));
        }
        sqlx::raw_sql("DROP SCHEMA public CASCADE; CREATE SCHEMA public;")
            .execute(&pool)
            .await?;
    }
    pool.close().await;
    tools.restore(&target, &dump).await?;

    let previous = if bare_dump {
        None
    } else {
        let data_dir = config.data_dir.clone();
        tokio::task::spawn_blocking(move || replace_files(&data_dir, &files))
            .await
            .map_err(|e| msg(e.to_string()))??
    };
    if config.secret_key.is_some() && config.data_dir.join("secret.key").exists() {
        tracing::warn!(
            "HOMY_SECRET_KEY is set and wins over the restored secret.key: unset it if stored \
             credentials can't be read"
        );
    }
    Ok(Restored {
        manifest,
        previous_files: previous,
    })
}

/// Refuses an archive from a newer Homy: it would need migrations this server doesn't have.
async fn not_newer(
    tools: &PgTools,
    dump: &Path,
    manifest: Option<&Manifest>,
) -> Result<(), BackupError> {
    let known: Vec<i64> = MIGRATOR.iter().map(|m| m.version).collect();
    let mut newer = tools.dump_migrations(dump).await?;
    newer.retain(|v| !known.contains(v));
    if newer.is_empty() {
        return Ok(());
    }
    newer.sort_unstable();
    Err(msg(format!(
        "this backup was made by a newer Homy{} (migrations {newer:?}): restore it with that \
         version or a later one",
        manifest
            .map(|m| format!(" ({})", m.server_version))
            .unwrap_or_default()
    )))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The data and the files.
    Whole,
    /// Written before an update: the data only.
    BeforeUpdate,
}

/// A backup found in a folder.
#[derive(Debug, Serialize)]
pub struct Listed {
    pub file: PathBuf,
    pub kind: Kind,
    pub bytes: u64,
    pub created_at: String,
    /// The version that made it, when the archive says so.
    pub version: Option<String>,
}

/// The backups in `folder`, newest first. Only the beginning of each is read: `check` tells whether
/// one is whole. A folder that isn't there has none.
pub fn list(folder: &Path) -> Result<Vec<Listed>, BackupError> {
    let entries = match fs::read_dir(folder) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(msg(format!("cannot read {}: {e}", folder.display()))),
    };
    let updates = update::backups(folder);
    let mut out = Vec::new();
    for entry in entries {
        let file = entry?.path();
        // Deleted meanwhile, or not a file.
        let Some(meta) = fs::metadata(&file).ok().filter(|m| m.is_file()) else {
            continue;
        };
        let written = meta
            .modified()
            .map(|t| {
                chrono::DateTime::<chrono::Utc>::from(t)
                    .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
            })
            .unwrap_or_default();
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let (kind, manifest) = if updates.contains(&file) {
            (Kind::BeforeUpdate, None)
        } else if name.ends_with(".tar.gz") {
            let manifest = read_manifest(&file);
            // One of ours by its name, even when it can't be read: it shows, and `check` says why.
            if manifest.is_none() && !name.starts_with("homy-") {
                continue;
            }
            (Kind::Whole, manifest)
        } else {
            continue;
        };
        out.push(Listed {
            kind,
            bytes: meta.len(),
            created_at: manifest.as_ref().map_or(written, |m| m.created_at.clone()),
            version: manifest.map(|m| m.server_version),
            file,
        });
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(out)
}

/// The manifest, which comes first in an archive.
fn read_manifest(archive: &Path) -> Option<Manifest> {
    use std::io::Read;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(File::open(archive).ok()?));
    let first = tar.entries().ok()?.next()?.ok()?;
    if first.path().ok()?.as_ref() != Path::new("manifest.json") {
        return None;
    }
    let mut text = Vec::new();
    first.take(64 * 1024).read_to_end(&mut text).ok()?;
    serde_json::from_slice(&text).ok()
}

/// Reads `archive` whole and says whether this server could restore it. Changes nothing.
pub async fn check(config: &Config, archive: &Path) -> Result<(), BackupError> {
    // Beside the data: the database's dump may be large.
    let work = work_dir(&config.data_dir.join("x"))?;
    let result = async {
        let (a, w) = (archive.to_path_buf(), work.clone());
        let manifest = tokio::task::spawn_blocking(move || read_whole(&a, &w))
            .await
            .map_err(|e| msg(e.to_string()))??;
        let tools = PgTools::locate(runtime_bin(config).as_deref());
        not_newer(&tools, &work.join("db.dump"), manifest.as_ref()).await
    }
    .await;
    let _ = fs::remove_dir_all(&work);
    result
}

/// Reads every byte of `archive`, and leaves its database's dump in `work`.
fn read_whole(archive: &Path, work: &Path) -> Result<Option<Manifest>, BackupError> {
    use std::io::{Read, copy, sink};
    let unreadable = |e: std::io::Error| msg(format!("cannot read {}: {e}", archive.display()));
    let dump = work.join("db.dump");
    let mut magic = [0u8; 5];
    let bare = File::open(archive)
        .map_err(unreadable)?
        .read_exact(&mut magic)
        .is_ok()
        && &magic == b"PGDMP";
    if bare {
        fs::copy(archive, &dump).map_err(unreadable)?;
        return Ok(None);
    }
    let (mut manifest, mut has_files) = (None, false);
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(
        File::open(archive).map_err(unreadable)?,
    ));
    for entry in tar.entries().map_err(unreadable)? {
        let mut entry = entry.map_err(unreadable)?;
        let name = entry.path().map_err(unreadable)?.into_owned();
        let name = name.strip_prefix(".").unwrap_or(&name);
        if name == Path::new("manifest.json") {
            let mut text = Vec::new();
            entry.read_to_end(&mut text).map_err(unreadable)?;
            manifest = serde_json::from_slice(&text).ok();
        } else if name == Path::new("db.dump") {
            copy(&mut entry, &mut File::create(&dump)?).map_err(unreadable)?;
        } else if name == Path::new("files.tar") {
            has_files = true;
            for file in tar::Archive::new(&mut entry)
                .entries()
                .map_err(unreadable)?
            {
                copy(&mut file.map_err(unreadable)?, &mut sink()).map_err(unreadable)?;
            }
        }
    }
    // To the end, where gzip keeps its checksum.
    copy(&mut tar.into_inner(), &mut sink()).map_err(unreadable)?;
    if !dump.is_file() || !has_files {
        return Err(msg(format!("{} is not a Homy backup", archive.display())));
    }
    Ok(manifest)
}

/// Move the data folder's current files aside, then unpack `files_tar` into it.
fn replace_files(data_dir: &Path, files_tar: &Path) -> Result<Option<PathBuf>, BackupError> {
    fs::create_dir_all(data_dir)?;
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    // Two restores within a second get separate folders.
    let base = data_dir.join("backups");
    let mut aside = base.join(format!("before-restore-{stamp}"));
    let mut n = 1;
    while aside.exists() {
        n += 1;
        aside = base.join(format!("before-restore-{stamp}-{n}"));
    }
    let mut moved = false;
    for e in fs::read_dir(data_dir)? {
        let e = e?;
        let name = e.file_name();
        let name_s = name.to_string_lossy();
        if SKIP.contains(&name_s.as_ref()) || name_s.starts_with(".homy-") {
            continue;
        }
        fs::create_dir_all(&aside)?;
        fs::rename(e.path(), aside.join(&name))?;
        moved = true;
    }
    let mut t = tar::Archive::new(File::open(files_tar)?);
    t.set_preserve_permissions(true);
    for entry in t.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        let first = path
            .components()
            .find(|c| !matches!(c, std::path::Component::CurDir))
            .map(|c| c.as_os_str().to_string_lossy().into_owned());
        match first {
            Some(f) if SKIP.contains(&f.as_str()) => continue,
            None => continue,
            _ => {}
        }
        entry.unpack_in(data_dir)?;
    }
    Ok(moved.then_some(aside))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_packed_without_the_database_and_restored_aside() {
        let root = std::env::temp_dir().join(format!("homy-pack-{}", std::process::id()));
        let data = root.join("data");
        fs::create_dir_all(data.join("files/a")).unwrap();
        fs::create_dir_all(data.join("postgres/data")).unwrap();
        fs::write(data.join("files/a/one.txt"), "one").unwrap();
        fs::write(data.join("secret.key"), "k").unwrap();
        fs::write(data.join("postgres/data/PG_VERSION"), "17").unwrap();
        // Written inside the data folder: neither the archive nor its work folder is copied.
        fs::create_dir_all(data.join("out")).unwrap();
        let work = data.join("out/.homy-work-test");
        fs::create_dir_all(&work).unwrap();
        for n in ["manifest.json", "db.dump"] {
            fs::write(work.join(n), "x").unwrap();
        }
        let out = data.join("out/b.tar.gz");
        pack(&data, &work, &out).unwrap();

        let mut names = Vec::new();
        let mut t = tar::Archive::new(File::open(work.join("files.tar")).unwrap());
        for e in t.entries().unwrap() {
            names.push(e.unwrap().path().unwrap().display().to_string());
        }
        assert!(names.iter().any(|n| n == "secret.key"));
        assert!(names.iter().any(|n| n.ends_with("one.txt")));
        assert!(!names.iter().any(|n| n.starts_with("postgres")));
        assert!(
            !names
                .iter()
                .any(|n| n.contains(".homy-work") || n.contains("b.tar")),
            "{names:?}"
        );
        assert!(out.exists());

        fs::write(data.join("files/a/one.txt"), "changed").unwrap();
        let files_tar = root.join("files.tar");
        fs::copy(work.join("files.tar"), &files_tar).unwrap();
        let aside = replace_files(&data, &files_tar).unwrap().unwrap();
        assert_eq!(
            fs::read_to_string(data.join("files/a/one.txt")).unwrap(),
            "one"
        );
        assert_eq!(
            fs::read_to_string(aside.join("files/a/one.txt")).unwrap(),
            "changed"
        );
        assert!(data.join("postgres/data/PG_VERSION").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    /// The server may write while it is backed up. The file stays small: it grows, then is cut.
    #[test]
    fn a_file_that_grows_during_the_backup_does_not_break_it() {
        use std::io::{Read, Write};
        use std::sync::atomic::{AtomicBool, Ordering};
        let root = std::env::temp_dir().join(format!("homy-grow-{}", uuid::Uuid::now_v7()));
        fs::create_dir_all(&root).unwrap();
        let log = root.join("a.log");
        fs::write(&log, "start").unwrap();
        fs::write(root.join("b.txt"), "after").unwrap();
        let stop = AtomicBool::new(false);
        std::thread::scope(|s| {
            s.spawn(|| {
                let mut f = fs::OpenOptions::new().append(true).open(&log).unwrap();
                while !stop.load(Ordering::Relaxed) {
                    for _ in 0..500 {
                        f.write_all(&[b'x'; 512]).unwrap();
                    }
                    f.set_len(5).unwrap();
                }
            });
            let result = std::panic::catch_unwind(|| {
                for _ in 0..100 {
                    let mut tar = tar::Builder::new(Vec::new());
                    add_tree(&mut tar, &root, Path::new(""), &[], true).unwrap();
                    let bytes = tar.into_inner().unwrap();
                    let mut names = Vec::new();
                    for e in tar::Archive::new(&bytes[..]).entries().unwrap() {
                        let mut e = e.unwrap();
                        names.push(e.path().unwrap().display().to_string());
                        let mut content = String::new();
                        e.read_to_string(&mut content).unwrap();
                        if names.last().unwrap() == "b.txt" {
                            assert_eq!(content, "after");
                        }
                    }
                    assert_eq!(names, ["a.log", "b.txt"]);
                }
            });
            stop.store(true, Ordering::Relaxed);
            result.unwrap();
        });
        fs::remove_dir_all(&root).unwrap();
    }

    /// An archive as `backup` lays it out, its dump and files invented.
    fn archive(folder: &Path, name: &str, created_at: &str) -> PathBuf {
        let work = folder.join(format!("work-{name}"));
        fs::create_dir_all(&work).unwrap();
        let manifest = Manifest {
            format: 1,
            server_version: "1.2.3".into(),
            schema_version: 1,
            created_at: created_at.into(),
            database: "built-in".into(),
            files_not_included: None,
        };
        fs::write(
            work.join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        // Doesn't compress to nothing, so that half of it is really missing when cut.
        let noise: Vec<u8> = (0..4096u32)
            .flat_map(|n| n.wrapping_mul(2_654_435_761).to_be_bytes())
            .collect();
        fs::write(work.join("db.dump"), noise).unwrap();
        let out = folder.join(name);
        pack(&folder.join("nothing"), &work, &out).unwrap();
        fs::remove_dir_all(&work).unwrap();
        out
    }

    #[test]
    fn backups_are_listed_newest_first_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("homy-list-{}", uuid::Uuid::now_v7()));
        fs::create_dir_all(&root).unwrap();
        archive(&root, "mine.tar.gz", "2026-01-01T00:00:00Z");
        archive(&root, "homy-b.tar.gz", "2026-02-01T00:00:00Z");
        fs::write(root.join("homy-broken.tar.gz"), "no archive").unwrap();
        fs::write(root.join("pre-update-20260301-1-2.dump"), "PGDMP").unwrap();
        fs::write(root.join("holidays.tar.gz"), "not ours").unwrap();
        fs::write(root.join("notes.txt"), "not ours").unwrap();
        fs::create_dir_all(root.join("before-restore-1")).unwrap();
        let found = list(&root).unwrap();
        let name = |l: &Listed| l.file.file_name().unwrap().to_string_lossy().into_owned();
        // The two without a manifest are dated by their file: today.
        let mut undated: Vec<_> = found[..2].iter().map(name).collect();
        undated.sort();
        assert_eq!(
            undated,
            ["homy-broken.tar.gz", "pre-update-20260301-1-2.dump"]
        );
        assert_eq!(
            found[2..].iter().map(name).collect::<Vec<_>>(),
            ["homy-b.tar.gz", "mine.tar.gz"]
        );
        assert_eq!(found[2].version.as_deref(), Some("1.2.3"));
        assert!(
            found
                .iter()
                .all(|l| (l.kind == Kind::BeforeUpdate) == name(l).ends_with(".dump"))
        );
        assert!(list(&root.join("missing")).unwrap().is_empty());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_cut_or_damaged_archive_is_found_out() {
        let root = std::env::temp_dir().join(format!("homy-whole-{}", uuid::Uuid::now_v7()));
        let work = root.join("read");
        fs::create_dir_all(&work).unwrap();
        let good = archive(&root, "homy-a.tar.gz", "2026-01-01T00:00:00Z");
        assert_eq!(
            read_whole(&good, &work).unwrap().unwrap().server_version,
            "1.2.3"
        );
        let bytes = fs::read(&good).unwrap();
        let bad = root.join("bad.tar.gz");
        // Half of it, all but gzip's checksum, and one byte that changed.
        let mut changed = bytes.clone();
        changed[bytes.len() / 2] ^= 0x55;
        for content in [
            bytes[..bytes.len() / 2].to_vec(),
            bytes[..bytes.len() - 8].to_vec(),
            changed,
            b"PG".to_vec(),
        ] {
            fs::write(&bad, content).unwrap();
            assert!(read_whole(&bad, &work).is_err());
        }
        fs::remove_dir_all(&root).unwrap();
    }
}
