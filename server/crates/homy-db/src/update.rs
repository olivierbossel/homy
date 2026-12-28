//! Safe schema updates: refuse a database a newer server migrated, or an edited migration;
//! back the database up before new migrations; apply each migration completely or not at all,
//! and say which one failed.

use crate::tools::{PgTools, Target, ToolError};
use sqlx::migrate::{Migrate, MigrateError, Migrator};
use sqlx::{Acquire, PgPool};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// What to do about backups before migrating.
#[derive(Debug, Clone)]
pub struct BackupPolicy {
    /// Where pre-update backups go (`HOMY_DATA_DIR/backups`).
    pub dir: PathBuf,
    /// How many to keep (`HOMY_UPDATE_BACKUPS`); 0 turns them off.
    pub keep: usize,
    /// The client programs, and the database as they reach it.
    pub tools: PgTools,
    pub target: Target,
    /// A backup that can't be made stops the update (built-in database). Otherwise it is a
    /// warning (an external database's operator owns its backups).
    pub required: bool,
}

#[derive(Debug, Default)]
pub struct Outcome {
    /// Migrations applied by this run.
    pub applied: Vec<i64>,
    /// The backup written before them.
    pub backup: Option<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error(
        "this database was updated by a newer Homy (it has migrations {unknown:?} this server \
         doesn't know). Run that newer version, or restore the backup made before the update{}",
        latest_hint(.latest_backup)
    )]
    Newer {
        unknown: Vec<i64>,
        latest_backup: Option<PathBuf>,
    },
    #[error(
        "migration {version} ({description}) differs from the one already applied to this \
         database: applied migrations must never change"
    )]
    Edited { version: i64, description: String },
    #[error(
        "migration {0} was left half-applied by an earlier run; restore the backup made before \
         the update"
    )]
    Dirty(i64),
    #[error("cannot back up the database before updating it: {0}")]
    Backup(String),
    #[error(
        "migration {version} ({description}) failed: {message}. The database is still at the \
         migration before it{}",
        backup_hint(.backup)
    )]
    Failed {
        version: i64,
        description: String,
        message: String,
        backup: Option<PathBuf>,
    },
    #[error("{0}")]
    Db(#[from] sqlx::Error),
    #[error("{0}")]
    Migrate(#[from] MigrateError),
}

fn latest_hint(p: &Option<PathBuf>) -> String {
    p.as_ref()
        .map(|p| format!(" ({})", p.display()))
        .unwrap_or_default()
}

fn backup_hint(p: &Option<PathBuf>) -> String {
    p.as_ref()
        .map(|p| format!("; a backup from before the update is at {}", p.display()))
        .unwrap_or_default()
}

/// The highest migration this server knows.
pub fn latest(migrator: &Migrator) -> i64 {
    migrator
        .iter()
        .filter(|m| !m.migration_type.is_down_migration())
        .map(|m| m.version)
        .max()
        .unwrap_or(0)
}

/// The highest migration applied to the database (0 for an empty one).
pub async fn schema_version(pool: &PgPool) -> Result<i64, sqlx::Error> {
    let exists: bool = sqlx::query_scalar("SELECT to_regclass('_sqlx_migrations') IS NOT NULL")
        .fetch_one(pool)
        .await?;
    if !exists {
        return Ok(0);
    }
    sqlx::query_scalar("SELECT coalesce(max(version), 0) FROM _sqlx_migrations WHERE success")
        .fetch_one(pool)
        .await
}

/// Check, back up and migrate. `backup` is `None` when backups are off.
pub async fn run(
    pool: &PgPool,
    migrator: &Migrator,
    backup: Option<&BackupPolicy>,
) -> Result<Outcome, UpdateError> {
    let mut conn = pool.acquire().await?;
    let conn = conn.acquire().await?;
    // Only one server migrates at a time; the others wait here.
    conn.lock().await?;
    let result = run_locked(&mut *conn, pool, migrator, backup).await;
    let _ = conn.unlock().await;
    result
}

async fn run_locked(
    conn: &mut sqlx::PgConnection,
    pool: &PgPool,
    migrator: &Migrator,
    backup: Option<&BackupPolicy>,
) -> Result<Outcome, UpdateError> {
    conn.ensure_migrations_table().await?;
    if let Some(v) = conn.dirty_version().await? {
        return Err(UpdateError::Dirty(v));
    }
    let applied: HashMap<i64, Vec<u8>> = conn
        .list_applied_migrations()
        .await?
        .into_iter()
        .map(|m| (m.version, m.checksum.into_owned()))
        .collect();
    let known: HashMap<i64, _> = migrator
        .iter()
        .filter(|m| !m.migration_type.is_down_migration())
        .map(|m| (m.version, m))
        .collect();

    let mut unknown: Vec<i64> = applied
        .keys()
        .filter(|v| !known.contains_key(v))
        .copied()
        .collect();
    if !unknown.is_empty() {
        unknown.sort_unstable();
        return Err(UpdateError::Newer {
            unknown,
            latest_backup: backup.and_then(|b| newest_backup(&b.dir)),
        });
    }
    for (v, sum) in &applied {
        let m = known[v];
        if m.checksum.as_ref() != sum.as_slice() {
            return Err(UpdateError::Edited {
                version: *v,
                description: m.description.to_string(),
            });
        }
    }
    let mut pending: Vec<_> = known
        .values()
        .filter(|m| !applied.contains_key(&m.version))
        .copied()
        .collect();
    pending.sort_by_key(|m| m.version);
    if pending.is_empty() {
        return Ok(Outcome::default());
    }

    // A database with data gets a backup first; a new one has nothing to lose.
    let mut written = None;
    let policy = backup.filter(|b| b.keep > 0);
    let policy = match policy {
        Some(p) if has_households(&mut *conn).await? => Some(p),
        _ => None,
    };
    if let Some(policy) = policy {
        let from = applied.keys().max().copied().unwrap_or(0);
        let to = pending.last().map(|m| m.version).unwrap_or(from);
        match write_backup(pool, policy, from, to).await {
            Ok(path) => {
                tracing::info!(path = %path.display(), "database backed up before the update");
                written = Some(path);
            }
            Err(e) if policy.required => return Err(UpdateError::Backup(e)),
            Err(e) => tracing::warn!("no backup before the update: {e}"),
        }
    }

    let mut outcome = Outcome {
        applied: Vec::new(),
        backup: written,
    };
    for m in pending {
        // Each migration runs in its own transaction: on failure nothing of it remains.
        if let Err(e) = conn.apply(m).await {
            return Err(UpdateError::Failed {
                version: m.version,
                description: m.description.to_string(),
                message: e.to_string(),
                backup: outcome.backup.clone(),
            });
        }
        tracing::info!(version = m.version, description = %m.description, "migration applied");
        outcome.applied.push(m.version);
    }
    Ok(outcome)
}

async fn has_households(conn: &mut sqlx::PgConnection) -> Result<bool, sqlx::Error> {
    let exists: bool = sqlx::query_scalar("SELECT to_regclass('households') IS NOT NULL")
        .fetch_one(&mut *conn)
        .await?;
    if !exists {
        return Ok(false);
    }
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM households)")
        .fetch_one(&mut *conn)
        .await
}

/// The newest pre-update backup in `dir`.
pub fn newest_backup(dir: &Path) -> Option<PathBuf> {
    backups(dir).into_iter().next()
}

/// Pre-update backups, newest first (their names sort by date).
pub fn backups(dir: &Path) -> Vec<PathBuf> {
    let mut list: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("pre-update-") && n.ends_with(".dump"))
        })
        .collect();
    list.sort();
    list.reverse();
    list
}

async fn write_backup(
    pool: &PgPool,
    policy: &BackupPolicy,
    from: i64,
    to: i64,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(&policy.dir)
        .map_err(|e| format!("cannot create {}: {e}", policy.dir.display()))?;
    // pg_dump can't read a server newer than itself.
    let server: i32 = sqlx::query_scalar("SELECT current_setting('server_version_num')::int")
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
    let tools_major = policy.tools.dump_major().await.map_err(|e| e.to_string())?;
    if (server / 10000) as u32 > tools_major {
        return Err(format!(
            "the database runs Postgres {} and pg_dump is version {tools_major}",
            server / 10000
        ));
    }
    let size: i64 = sqlx::query_scalar("SELECT pg_database_size(current_database())")
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
    let needed = (size as f64 * 1.2) as u64;
    if let Some(free) = free_space(&policy.dir)
        && free < needed
    {
        return Err(format!(
            "not enough free space in {}: {} MB needed, {} MB free",
            policy.dir.display(),
            needed / 1_000_000 + 1,
            free / 1_000_000
        ));
    }
    let stamp = chrono_stamp();
    let path = policy
        .dir
        .join(format!("pre-update-{stamp}-{from:04}-to-{to:04}.dump"));
    let partial = path.with_extension("dump.partial");
    policy
        .tools
        .dump(&policy.target, &partial)
        .await
        .map_err(|e| match e {
            ToolError::Missing(t) => format!("{t} not found"),
            e => e.to_string(),
        })?;
    if !partial.is_file() {
        return Err("pg_dump finished without writing the backup".into());
    }
    std::fs::rename(&partial, &path).map_err(|e| e.to_string())?;
    for old in backups(&policy.dir).into_iter().skip(policy.keep) {
        let _ = std::fs::remove_file(old);
    }
    Ok(path)
}

/// UTC `YYYYMMDD-HHMMSS`, without pulling in a date crate.
fn chrono_stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Free bytes on the file system holding `dir`.
#[cfg(unix)]
pub fn free_space(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c` is a valid C string and `s` a writable statvfs.
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    #[allow(clippy::unnecessary_cast)]
    Some(s.f_bavail as u64 * s.f_frsize as u64)
}

#[cfg(windows)]
pub fn free_space(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    // SAFETY: `wide` ends with a zero, `free` is writable, the other two may be null.
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_sort_like_dates() {
        let s = chrono_stamp();
        assert_eq!(s.len(), 15);
        assert!(s.starts_with("20"));
    }

    #[test]
    fn backups_are_listed_newest_first() {
        let dir = std::env::temp_dir().join(format!("homy-backups-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in [
            "pre-update-20260101-000000-0001-to-0002.dump",
            "pre-update-20270101-000000-0002-to-0003.dump",
            "other.dump",
        ] {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        let list = backups(&dir);
        assert_eq!(list.len(), 2);
        assert!(list[0].ends_with("pre-update-20270101-000000-0002-to-0003.dump"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
