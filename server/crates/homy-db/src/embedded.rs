//! The built-in database: Homy runs its own Postgres in `HOMY_DATA_DIR/postgres`, started and
//! stopped with the server. Only this computer reaches it: through a Unix socket, or on Windows,
//! where sqlx has none, through a free port of 127.0.0.1.
//!
//! Layout of `HOMY_DATA_DIR/postgres/`:
//! - `runtime/<sha256>/`: the Postgres programs (`bin/`, `lib/`, `share/`), unpacked from the
//!   archive inside the binary;
//! - `data/`: the database cluster, with `homy.conf` (rewritten on each start) and an optional
//!   `custom.conf` for operators;
//! - `run/`: the socket (on Windows the `port`); `log/postgres.log`; `password` (0600).
//!
//! `HOMY_DATA_DIR/homy.lock` is held by the running server, whatever its database.

use crate::tools::{PgTools, Target};
use sqlx::postgres::PgConnectOptions;
use sqlx::{ConnectOptions, Connection};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The Postgres major version Homy's runtime carries.
pub const PG_MAJOR: u32 = 17;
const PORT: u16 = 5432;
const USER: &str = "homy";
const DATABASE: &str = "homy";
/// Below this much free space Postgres can't start safely.
const MIN_FREE: u64 = 200 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum EmbeddedError {
    #[error(
        "Homy's built-in database can't run as root (Postgres refuses it). Run Homy as a regular \
         user, or set DATABASE_URL to use your own Postgres"
    )]
    Root,
    #[error(
        "another Homy server is already running on {0}. Stop it first (one server per data folder)"
    )]
    Locked(PathBuf),
    #[error(
        "the database in {path} was made by Postgres {found}, and this Homy runs Postgres \
         {PG_MAJOR}. Use the Homy release that made it, or restore a backup into this one"
    )]
    Version { path: PathBuf, found: String },
    #[error("cannot write to {path}: {source}. Check the folder's owner and permissions")]
    NotWritable {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(
        "not enough free space in {path} to run the database ({free_mb} MB free, at least {} MB \
         needed)",
        MIN_FREE / 1024 / 1024
    )]
    Full { path: PathBuf, free_mb: u64 },
    #[error(
        "this build of Homy has no built-in database: set DATABASE_URL (or HOMY_PG_RUNTIME to a \
         Postgres folder)"
    )]
    NoRuntime,
    #[error("the Postgres runtime is damaged: {0}")]
    Runtime(String),
    #[error("{program} failed: {message} (see {log})")]
    Failed {
        program: &'static str,
        message: String,
        log: PathBuf,
    },
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Db(#[from] sqlx::Error),
}

/// The Postgres programs: a folder with `bin/`, `lib/` and `share/`.
#[derive(Debug, Clone)]
pub struct Runtime {
    pub root: PathBuf,
}

impl Runtime {
    pub fn bin(&self, program: &str) -> PathBuf {
        let name = format!("{program}{}", std::env::consts::EXE_SUFFIX);
        self.root.join("bin").join(name)
    }

    /// The runtime to use for `data_dir`: `HOMY_PG_RUNTIME` when set (development, tests),
    /// otherwise the archive built into the binary, unpacked once.
    pub fn resolve(data_dir: &Path) -> Result<Runtime, EmbeddedError> {
        if let Some(dir) = std::env::var_os("HOMY_PG_RUNTIME").filter(|v| !v.is_empty()) {
            let runtime = Runtime { root: dir.into() };
            if !runtime.bin("postgres").exists() {
                return Err(EmbeddedError::Runtime(format!(
                    "HOMY_PG_RUNTIME={} has no bin/postgres",
                    runtime.root.display()
                )));
            }
            return Ok(runtime);
        }
        match bundled::ARCHIVE {
            Some(bytes) => unpack(bytes, &Layout::new(data_dir).root.join("runtime")),
            None => Err(EmbeddedError::NoRuntime),
        }
    }
}

/// Whether this binary carries a Postgres runtime (or `HOMY_PG_RUNTIME` names one).
pub fn available() -> bool {
    bundled::ARCHIVE.is_some() || std::env::var_os("HOMY_PG_RUNTIME").is_some_and(|v| !v.is_empty())
}

#[cfg(feature = "embedded-db")]
mod bundled {
    pub const ARCHIVE: Option<&[u8]> = Some(include_bytes!(env!(
        "HOMY_PG_ARCHIVE",
        "set HOMY_PG_ARCHIVE to the Postgres runtime tar.gz to build with embedded-db"
    )));
}

#[cfg(not(feature = "embedded-db"))]
mod bundled {
    pub const ARCHIVE: Option<&[u8]> = None;
}

/// Unpack `bytes` (a tar.gz with `bin/`, `lib/`, `share/`) into `<dir>/<sha256>/` unless it is
/// already there.
pub fn unpack(bytes: &[u8], dir: &Path) -> Result<Runtime, EmbeddedError> {
    use sha2::{Digest, Sha256};
    let sum = hex(&Sha256::digest(bytes));
    let root = dir.join(&sum);
    if root.join(".complete").exists() {
        return Ok(Runtime { root });
    }
    writable(dir)?;
    let partial = dir.join(format!("{sum}.partial"));
    let _ = fs::remove_dir_all(&partial);
    fs::create_dir_all(&partial)?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes));
    archive.set_preserve_permissions(true);
    archive
        .unpack(&partial)
        .map_err(|e| EmbeddedError::Runtime(format!("cannot unpack: {e}")))?;
    let unpacked = Runtime {
        root: partial.clone(),
    };
    if !unpacked.bin("postgres").exists() {
        return Err(EmbeddedError::Runtime(
            "the archive has no bin/postgres".into(),
        ));
    }
    File::create(partial.join(".complete"))?;
    let _ = fs::remove_dir_all(&root);
    rename_dir(&partial, &root)?;
    tracing::info!(path = %root.display(), "Postgres runtime unpacked");
    Ok(Runtime { root })
}

/// Rename a folder just made. On Windows, an antivirus reading its new files refuses it for a
/// moment.
fn rename_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = if cfg!(windows) { 50 } else { 0 };
    loop {
        match fs::rename(from, to) {
            Err(e) if tries > 0 && e.kind() == std::io::ErrorKind::PermissionDenied => {
                tries -= 1;
                std::thread::sleep(Duration::from_millis(200));
            }
            done => return done,
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A running built-in database. Dropping it stops Postgres.
pub struct Embedded {
    runtime: Runtime,
    data: PathBuf,
    reach: Reach,
    log: PathBuf,
    password: String,
    stopping: Arc<AtomicBool>,
    stopped: AtomicBool,
    _lock: File,
}

impl std::fmt::Debug for Embedded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Embedded")
            .field("data", &self.data)
            .field("reach", &self.reach)
            .finish_non_exhaustive()
    }
}

/// Paths of the built-in database for a data folder.
#[derive(Debug, Clone)]
pub struct Layout {
    pub root: PathBuf,
    pub data: PathBuf,
    pub run: PathBuf,
    pub log_dir: PathBuf,
    pub password: PathBuf,
    pub lock: PathBuf,
}

impl Layout {
    pub fn new(data_dir: &Path) -> Self {
        // Postgres reads relative paths against its own folder: always pass absolute ones.
        let data_dir = std::path::absolute(data_dir).unwrap_or_else(|_| data_dir.to_path_buf());
        let root = data_dir.join("postgres");
        Layout {
            data: root.join("data"),
            run: root.join("run"),
            log_dir: root.join("log"),
            password: root.join("password"),
            lock: data_dir.join("homy.lock"),
            root,
        }
    }

    /// Whether a built-in database was ever made here.
    pub fn exists(&self) -> bool {
        self.data.join("PG_VERSION").exists()
    }
}

/// Take the data folder's lock without waiting. `Ok(None)`: another process holds it.
pub fn try_lock(path: &Path) -> Result<Option<File>, EmbeddedError> {
    if let Some(parent) = path.parent() {
        writable(parent)?;
    }
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|source| EmbeddedError::NotWritable {
            path: path.to_path_buf(),
            source,
        })?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(e.into()),
    }
}

fn writable(dir: &Path) -> Result<(), EmbeddedError> {
    let err = |source| EmbeddedError::NotWritable {
        path: dir.to_path_buf(),
        source,
    };
    fs::create_dir_all(dir).map_err(err)?;
    let probe = dir.join(format!(".homy-write-{}", std::process::id()));
    File::create(&probe).map_err(err)?;
    let _ = fs::remove_file(probe);
    Ok(())
}

#[cfg(unix)]
fn is_root() -> bool {
    // SAFETY: no arguments, always succeeds.
    unsafe { libc::geteuid() == 0 }
}

#[cfg(not(unix))]
fn is_root() -> bool {
    false
}

/// Reach the built-in database of a server that is running on `data_dir` (for `backup`).
pub fn attach(data_dir: &Path) -> Result<(PgConnectOptions, Target), EmbeddedError> {
    let layout = Layout::new(data_dir);
    let password = fs::read_to_string(&layout.password)
        .map_err(|e| EmbeddedError::Runtime(format!("cannot read the password file: {e}")))?
        .trim()
        .to_string();
    let reach = Reach::running(&layout)?;
    Ok((reach.options(&password), reach.target(password)))
}

/// How the server and its programs reach the built-in Postgres.
#[derive(Debug, Clone)]
enum Reach {
    /// A socket in this folder, which only its owner can open.
    #[cfg_attr(windows, allow(dead_code))]
    Socket(PathBuf),
    /// A port of 127.0.0.1.
    #[cfg_attr(not(windows), allow(dead_code))]
    Loopback(u16),
}

impl Reach {
    /// For a Postgres about to start.
    fn prepare(layout: &Layout) -> Result<Reach, EmbeddedError> {
        if cfg!(windows) {
            make_private_dir(&layout.run)?;
            // Free now. Another program could take it before Postgres does: it then fails to
            // start, and the next start picks another.
            let port = std::net::TcpListener::bind("127.0.0.1:0")?
                .local_addr()?
                .port();
            fs::write(layout.run.join("port"), port.to_string())?;
            return Ok(Reach::Loopback(port));
        }
        let dir = socket_dir(layout);
        make_private_dir(&dir)?;
        Ok(Reach::Socket(dir))
    }

    /// For the Postgres that runs.
    fn running(layout: &Layout) -> Result<Reach, EmbeddedError> {
        if !cfg!(windows) {
            return Ok(Reach::Socket(socket_dir(layout)));
        }
        fs::read_to_string(layout.run.join("port"))
            .ok()
            .and_then(|p| p.trim().parse().ok())
            .map(Reach::Loopback)
            .ok_or_else(|| EmbeddedError::Runtime("cannot read the database's port".into()))
    }

    fn options(&self, password: &str) -> PgConnectOptions {
        let o = PgConnectOptions::new()
            .username(USER)
            .password(password)
            .database(DATABASE);
        match self {
            Reach::Socket(dir) => o.socket(dir).port(PORT),
            Reach::Loopback(port) => o.host("127.0.0.1").port(*port),
        }
    }

    fn target(&self, password: String) -> Target {
        let (host, port) = match self {
            Reach::Socket(dir) => (dir.display().to_string(), PORT),
            Reach::Loopback(port) => ("127.0.0.1".into(), *port),
        };
        Target {
            host,
            port,
            user: USER.into(),
            password: Some(password),
            database: DATABASE.into(),
        }
    }

    /// The lines of `homy.conf` that say where Postgres listens.
    fn conf(&self) -> String {
        match self {
            Reach::Socket(dir) => format!(
                "listen_addresses = ''\n\
                 port = {PORT}\n\
                 unix_socket_directories = '{}'\n\
                 unix_socket_permissions = 0700\n",
                dir.display().to_string().replace('\'', "''")
            ),
            Reach::Loopback(port) => format!(
                "listen_addresses = '127.0.0.1'\n\
                 port = {port}\n\
                 unix_socket_directories = ''\n"
            ),
        }
    }
}

/// The folder for the socket: `run/`, or a short folder under the temp dir when the socket path
/// would be too long for the OS (about 100 bytes on macOS).
pub fn socket_dir(layout: &Layout) -> PathBuf {
    let name = format!("/.s.PGSQL.{PORT}");
    if layout.run.as_os_str().len() + name.len() < 100 {
        return layout.run.clone();
    }
    use sha2::{Digest, Sha256};
    let sum = hex(&Sha256::digest(layout.root.as_os_str().as_encoded_bytes()));
    let base = std::env::var_os("TMPDIR")
        .map(PathBuf::from)
        .filter(|p| p.as_os_str().len() < 60)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join(format!("homy-{}", &sum[..12]))
}

impl Embedded {
    /// Start (making it first if needed) the built-in database of `data_dir`.
    pub async fn start(data_dir: &Path, runtime: Runtime) -> Result<Embedded, EmbeddedError> {
        if is_root() {
            return Err(EmbeddedError::Root);
        }
        let layout = Layout::new(data_dir);
        let lock = try_lock(&layout.lock)?.ok_or_else(|| EmbeddedError::Locked(data_dir.into()))?;
        Self::start_locked(data_dir, runtime, lock).await
    }

    /// Start with the data folder's lock already taken (see [`try_lock`]).
    pub async fn start_locked(
        data_dir: &Path,
        runtime: Runtime,
        lock: File,
    ) -> Result<Embedded, EmbeddedError> {
        if is_root() {
            return Err(EmbeddedError::Root);
        }
        let layout = Layout::new(data_dir);
        writable(&layout.root)?;
        fs::create_dir_all(&layout.log_dir)?;
        if let Some(free) = crate::update::free_space(&layout.root)
            && free < MIN_FREE
        {
            return Err(EmbeddedError::Full {
                path: layout.root.clone(),
                free_mb: free / 1024 / 1024,
            });
        }
        make_private_dir(&layout.root)?;
        let log = layout.log_dir.join("postgres.log");

        if !layout.exists() {
            initdb(&runtime, &layout, &log)?;
        }
        let found = fs::read_to_string(layout.data.join("PG_VERSION"))?;
        if found.trim() != PG_MAJOR.to_string() {
            return Err(EmbeddedError::Version {
                path: layout.data.clone(),
                found: found.trim().to_string(),
            });
        }
        let password = fs::read_to_string(&layout.password)
            .map_err(|e| EmbeddedError::Runtime(format!("cannot read the password file: {e}")))?
            .trim()
            .to_string();
        let mut pg = Embedded {
            runtime,
            data: layout.data.clone(),
            reach: Reach::Loopback(0),
            log,
            password,
            stopping: Arc::new(AtomicBool::new(false)),
            stopped: AtomicBool::new(false),
            _lock: lock,
        };
        // A Postgres left running on this folder (its server was killed): we hold the lock,
        // so it is no one else's.
        if pg.running() {
            tracing::warn!("stopping a Postgres left running by an earlier server");
            pg.pg_ctl(&["stop", "-m", "fast", "-w", "-t", "120"])?;
        }
        pg.reach = Reach::prepare(&layout)?;
        write_conf(&layout, &pg.reach)?;
        // Crash recovery may replay WAL for a while.
        pg.pg_ctl(&[
            "start",
            "-w",
            "-t",
            "600",
            "-l",
            &pg.log.display().to_string(),
        ])?;
        tracing::info!(data = %pg.data.display(), "built-in database started");
        pg.ensure_database().await?;
        pg.clean_old_runtimes();
        Ok(pg)
    }

    fn pg_ctl(&self, args: &[&str]) -> Result<(), EmbeddedError> {
        let mut cmd = Command::new(self.runtime.bin("pg_ctl"));
        cmd.args(args).arg("-D").arg(&self.data);
        run(cmd, "pg_ctl", &self.log)
    }

    fn running(&self) -> bool {
        Command::new(self.runtime.bin("pg_ctl"))
            .args(["status", "-D"])
            .arg(&self.data)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    async fn ensure_database(&self) -> Result<(), EmbeddedError> {
        let mut conn = self.options().database("postgres").connect().await?;
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_database WHERE datname = $1)")
                .bind(DATABASE)
                .fetch_one(&mut conn)
                .await?;
        if !exists {
            sqlx::query(&format!("CREATE DATABASE {DATABASE}"))
                .execute(&mut conn)
                .await?;
        }
        conn.close().await?;
        Ok(())
    }

    /// Delete runtimes other than the running one.
    fn clean_old_runtimes(&self) {
        let Some(parent) = self.runtime.root.parent() else {
            return;
        };
        if parent.file_name().is_none_or(|n| n != "runtime") {
            return;
        }
        for e in fs::read_dir(parent).into_iter().flatten().flatten() {
            if e.path() != self.runtime.root {
                tracing::info!(path = %e.path().display(), "removing an old Postgres runtime");
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }

    /// Connection options for Homy's database.
    pub fn options(&self) -> PgConnectOptions {
        self.reach.options(&self.password)
    }

    /// The database as the client programs reach it.
    pub fn target(&self) -> Target {
        self.reach.target(self.password.clone())
    }

    /// The client programs of the runtime.
    pub fn tools(&self) -> PgTools {
        PgTools {
            bin: Some(self.runtime.root.join("bin")),
        }
    }

    /// Exit the process if Postgres dies while the server runs: a server without its database
    /// is worse than a restart by systemd or launchd.
    pub fn watch(&self) -> tokio::task::JoinHandle<()> {
        let pid_file = self.data.join("postmaster.pid");
        let stopping = self.stopping.clone();
        let log = self.log.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(2)).await;
                if stopping.load(Ordering::SeqCst) {
                    return;
                }
                if !postmaster_alive(&pid_file) && !stopping.load(Ordering::SeqCst) {
                    tracing::error!(
                        "the built-in database stopped unexpectedly (see {}); exiting",
                        log.display()
                    );
                    std::process::exit(70);
                }
            }
        })
    }

    /// Stop Postgres (fast shutdown: running queries are cancelled, data is flushed).
    pub fn stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        if self.stopped.swap(true, Ordering::SeqCst) {
            return;
        }
        match self.pg_ctl(&["stop", "-m", "fast", "-w", "-t", "120"]) {
            Ok(()) => tracing::info!("built-in database stopped"),
            Err(e) => tracing::warn!("cannot stop the built-in database: {e}"),
        }
    }
}

impl Drop for Embedded {
    fn drop(&mut self) {
        self.stop();
    }
}

fn postmaster_alive(pid_file: &Path) -> bool {
    let Ok(text) = fs::read_to_string(pid_file) else {
        return false;
    };
    let Some(pid) = text
        .lines()
        .next()
        .and_then(|l| l.trim().parse::<u32>().ok())
    else {
        return false;
    };
    process_alive(pid)
}

#[cfg(unix)]
fn process_alive(pid: u32) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

#[cfg(windows)]
fn process_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };
    // SAFETY: the handle is checked, used once and closed. A process is signalled once it ended.
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if process.is_null() {
            return false;
        }
        let alive = WaitForSingleObject(process, 0) == WAIT_TIMEOUT;
        CloseHandle(process);
        alive
    }
}

fn make_private_dir(dir: &Path) -> Result<(), EmbeddedError> {
    writable(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    #[cfg(windows)]
    only_owner(dir)?;
    Ok(())
}

/// Leave `dir`, and what is made in it, to the user running Homy and the system: a folder
/// outside the user's profile can be read by every account of the computer.
#[cfg(windows)]
fn only_owner(dir: &Path) -> Result<(), EmbeddedError> {
    let var = |k| std::env::var(k).unwrap_or_default();
    let mut cmd = Command::new("icacls");
    cmd.arg(dir)
        .args(["/inheritance:r", "/grant:r"])
        .arg(format!(
            "{}\\{}:(OI)(CI)F",
            var("USERDOMAIN"),
            var("USERNAME")
        ))
        .args(["/grant:r", "*S-1-5-18:(OI)(CI)F"]);
    run(cmd, "icacls", dir)
}

fn write_private(path: &Path, contents: &str) -> std::io::Result<()> {
    let mut opts = fs::OpenOptions::new();
    opts.create(true).truncate(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    f.write_all(contents.as_bytes())?;
    f.sync_all()
}

fn initdb(runtime: &Runtime, layout: &Layout, log: &Path) -> Result<(), EmbeddedError> {
    use rand::Rng;
    let password: String = rand::thread_rng()
        .sample_iter(&rand::distributions::Alphanumeric)
        .take(43)
        .map(char::from)
        .collect();
    // Made in a temporary folder, renamed when complete: a cut during initdb leaves no
    // half-made cluster behind.
    let tmp = layout.root.join("data.init");
    let _ = fs::remove_dir_all(&tmp);
    let pwfile = layout.root.join("password.init");
    write_private(&pwfile, &password)?;
    let mut cmd = Command::new(runtime.bin("initdb"));
    cmd.arg("-D")
        .arg(&tmp)
        .args([
            "-U",
            USER,
            "--auth-local=scram-sha-256",
            if cfg!(windows) {
                "--auth-host=scram-sha-256"
            } else {
                "--auth-host=reject"
            },
            "--encoding=UTF8",
            "--no-locale",
        ])
        .arg(format!("--pwfile={}", pwfile.display()));
    let result = run(cmd, "initdb", log);
    let _ = fs::remove_file(&pwfile);
    result?;
    let conf = tmp.join("postgresql.conf");
    let mut f = fs::OpenOptions::new().append(true).open(&conf)?;
    writeln!(
        f,
        "\n# Homy\ninclude_if_exists = 'homy.conf'\ninclude_if_exists = 'custom.conf'"
    )?;
    write_private(&layout.password, &password)?;
    // Windows renames no folder with an open file in it.
    drop(f);
    rename_dir(&tmp, &layout.data)?;
    tracing::info!(path = %layout.data.display(), "built-in database created");
    Ok(())
}

fn write_conf(layout: &Layout, reach: &Reach) -> Result<(), EmbeddedError> {
    let conf = format!(
        "# Written by Homy on each start: put your own settings in custom.conf.\n\
         {}\
         max_connections = 40\n\
         shared_buffers = 128MB\n\
         fsync = on\n\
         full_page_writes = on\n\
         logging_collector = off\n",
        reach.conf()
    );
    fs::write(layout.data.join("homy.conf"), conf)?;
    Ok(())
}

/// Run a Postgres program in its own session (so a Ctrl-C in the terminal reaches the server,
/// which then stops Postgres cleanly, not Postgres directly).
fn run(mut cmd: Command, program: &'static str, log: &Path) -> Result<(), EmbeddedError> {
    cmd.stdin(Stdio::null())
        .env_remove("PGDATA")
        .env_remove("PGHOST")
        .env_remove("PGPORT")
        .env("LC_ALL", "C");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: setsid is async-signal-safe.
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console: no window opens, and a Ctrl-C there doesn't reach it.
        cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    let out = output(&mut cmd).map_err(|e| EmbeddedError::Failed {
        program,
        message: e.to_string(),
        log: log.to_path_buf(),
    })?;
    if out.status.success() {
        return Ok(());
    }
    let mut message = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if message.is_empty() {
        message = String::from_utf8_lossy(&out.stdout).trim().to_string();
    }
    Err(EmbeddedError::Failed {
        program,
        message,
        log: log.to_path_buf(),
    })
}

#[cfg(not(windows))]
fn output(cmd: &mut Command) -> std::io::Result<std::process::Output> {
    cmd.output()
}

/// The Postgres that `pg_ctl start` leaves running inherits its output. A pipe would then never
/// close, and we would wait for ever: files don't have that problem.
#[cfg(windows)]
fn output(cmd: &mut Command) -> std::io::Result<std::process::Output> {
    use std::sync::atomic::AtomicU32;
    static N: AtomicU32 = AtomicU32::new(0);
    let base = std::env::temp_dir().join(format!(
        "homy-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let (out, err) = (base.with_extension("out"), base.with_extension("err"));
    let status = cmd
        .stdout(File::create(&out)?)
        .stderr(File::create(&err)?)
        .status()?;
    let result = std::process::Output {
        status,
        stdout: fs::read(&out)?,
        stderr: fs::read(&err)?,
    };
    let _ = fs::remove_file(out);
    let _ = fs::remove_file(err);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn long_paths_get_a_short_socket_folder() {
        let short = Layout::new(Path::new("/srv/homy"));
        assert_eq!(socket_dir(&short), PathBuf::from("/srv/homy/postgres/run"));
        let long = Layout::new(&PathBuf::from(format!("/srv/{}", "x".repeat(120))));
        let dir = socket_dir(&long);
        assert!(dir.as_os_str().len() < 90, "{}", dir.display());
        assert!(
            dir.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("homy-")
        );
    }

    #[test]
    fn one_lock_per_folder() {
        let dir = std::env::temp_dir().join(format!("homy-lock-{}", std::process::id()));
        let path = dir.join("homy.lock");
        let first = try_lock(&path).unwrap();
        assert!(first.is_some());
        assert!(try_lock(&path).unwrap().is_none());
        drop(first);
        assert!(try_lock(&path).unwrap().is_some());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unpacks_once_by_hash() {
        let dir = std::env::temp_dir().join(format!("homy-unpack-{}", std::process::id()));
        let mut buf = Vec::new();
        {
            let gz = flate2::write::GzEncoder::new(&mut buf, flate2::Compression::fast());
            let mut tar = tar::Builder::new(gz);
            let mut h = tar::Header::new_gnu();
            h.set_size(2);
            h.set_mode(0o755);
            h.set_cksum();
            tar.append_data(
                &mut h,
                format!("bin/postgres{}", std::env::consts::EXE_SUFFIX),
                &b"#!"[..],
            )
            .unwrap();
            tar.into_inner().unwrap().finish().unwrap();
        }
        let a = unpack(&buf, &dir).unwrap();
        assert!(a.bin("postgres").exists());
        let b = unpack(&buf, &dir).unwrap();
        assert_eq!(a.root, b.root);
        fs::remove_dir_all(&dir).unwrap();
    }
}
