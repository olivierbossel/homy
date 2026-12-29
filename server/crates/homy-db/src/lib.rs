//! Postgres: the built-in database or `DATABASE_URL`, embedded migrations, safe updates.

use sqlx::migrate::Migrator;
use sqlx::postgres::{PgConnectOptions, PgPool, PgPoolOptions};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

pub mod embedded;
pub mod tools;
pub mod update;

pub use sqlx::PgPool as Pool;

/// Every migration. Releases, and any build that carries its database, have them inside. Other debug
/// builds read them from the checkout they run in, so that a new migration compiles nothing.
pub static MIGRATOR: LazyLock<Migrator> = LazyLock::new(migrations);

#[cfg(any(not(debug_assertions), feature = "embedded-db"))]
fn migrations() -> Migrator {
    sqlx::migrate!("./migrations")
}

#[cfg(all(debug_assertions, not(feature = "embedded-db")))]
fn migrations() -> Migrator {
    let dir = migrations_dir(
        std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from),
        std::env::current_dir().ok(),
    )
    .expect("a debug build reads its migrations from the checkout: run it from inside one");
    let found = sqlx::migrate::resolve_blocking(&dir)
        .unwrap_or_else(|e| panic!("cannot read the migrations in {}: {e}", dir.display()));
    Migrator {
        migrations: found.into_iter().map(|(m, _)| m).collect(),
        ..Migrator::DEFAULT
    }
}

/// The migrations of the checkout around one of these folders. Never the path of the checkout that
/// compiled this: worktrees share builds.
#[cfg(any(test, all(debug_assertions, not(feature = "embedded-db"))))]
fn migrations_dir(package: Option<PathBuf>, current: Option<PathBuf>) -> Option<PathBuf> {
    [package, current].into_iter().flatten().find_map(|from| {
        from.ancestors()
            .map(|d| d.join("server/crates/homy-db/migrations"))
            .find(|d| d.is_dir())
    })
}

pub async fn connect(url: &str) -> Result<PgPool, sqlx::Error> {
    connect_with(url.parse()?).await
}

pub async fn connect_with(options: PgConnectOptions) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(20)
        .acquire_timeout(Duration::from_secs(5))
        .connect_with(options)
        .await
}

/// Apply pending migrations with the update guards, without a backup (tests, tools).
pub async fn migrate(pool: &PgPool) -> Result<(), update::UpdateError> {
    update::run(pool, &MIGRATOR, None).await?;
    Ok(())
}

/// Which database the server uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    BuiltIn,
    External,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::BuiltIn => "built-in",
            Mode::External => "external",
        }
    }
}

/// An open database: the pool, and what the client programs need to reach it.
pub struct Opened {
    pub pool: PgPool,
    pub mode: Mode,
    pub tools: tools::PgTools,
    pub target: tools::Target,
    /// The built-in database, stopped when dropped.
    pub embedded: Option<embedded::Embedded>,
    /// The data folder's lock (external database; the built-in one holds its own).
    pub lock: Option<std::fs::File>,
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error(transparent)]
    Embedded(#[from] embedded::EmbeddedError),
    #[error("cannot connect to the database: {0}")]
    Db(#[from] sqlx::Error),
}

/// Open `database_url`, or start the built-in database in `data_dir` when it is `None`. Takes
/// the data folder's lock: one server per data folder.
pub async fn open(database_url: Option<&str>, data_dir: &Path) -> Result<Opened, OpenError> {
    let layout = embedded::Layout::new(data_dir);
    let lock = embedded::try_lock(&layout.lock)?
        .ok_or_else(|| embedded::EmbeddedError::Locked(data_dir.into()))?;
    match database_url {
        Some(url) => {
            let pool = connect(url).await?;
            Ok(Opened {
                pool,
                mode: Mode::External,
                tools: tools::PgTools::locate(runtime_bin(data_dir).as_deref()),
                target: tools::Target::from_url(url)?,
                embedded: None,
                lock: Some(lock),
            })
        }
        None => {
            let runtime = embedded::Runtime::resolve(data_dir)?;
            let pg = embedded::Embedded::start_locked(data_dir, runtime, lock).await?;
            let pool = connect_with(pg.options()).await?;
            Ok(Opened {
                pool,
                mode: Mode::BuiltIn,
                tools: pg.tools(),
                target: pg.target(),
                embedded: Some(pg),
                lock: None,
            })
        }
    }
}

/// The client programs of the bundled runtime, when this binary has one (an external database
/// is backed up with them when its server isn't newer).
fn runtime_bin(data_dir: &Path) -> Option<PathBuf> {
    if !embedded::available() {
        return None;
    }
    embedded::Runtime::resolve(data_dir)
        .ok()
        .map(|r| r.root.join("bin"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_come_from_the_checkout_that_runs() {
        let dir = std::env::temp_dir().join(format!("homy-migrations-{}", std::process::id()));
        let (one, two) = (dir.join("one"), dir.join("two"));
        for c in [&one, &two] {
            std::fs::create_dir_all(c.join("server/crates/homy-db/migrations")).unwrap();
        }
        let inside = Some(one.join("server/crates/homy-api"));
        let found = migrations_dir(inside, Some(two.clone())).unwrap();
        assert!(found.starts_with(&one));
        assert!(
            migrations_dir(None, Some(two.clone()))
                .unwrap()
                .starts_with(&two)
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_migration_file_is_known() {
        let dir = migrations_dir(None, std::env::current_dir().ok()).unwrap();
        let files = std::fs::read_dir(dir)
            .unwrap()
            .filter(|f| {
                f.as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|e| e == "sql")
            })
            .count();
        assert_eq!(MIGRATOR.iter().count(), files);
        assert!(MIGRATOR.iter().map(|m| m.version).is_sorted());
    }
}
