//! Postgres: the built-in database or `DATABASE_URL`, embedded migrations, safe updates.

use sqlx::postgres::{PgConnectOptions, PgPool, PgPoolOptions};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub mod embedded;
pub mod tools;
pub mod update;

pub use sqlx::PgPool as Pool;

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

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
