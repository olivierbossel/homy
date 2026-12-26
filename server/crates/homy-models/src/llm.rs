//! Language models, run by llama.cpp's `llama-server`: a program of its own that Homy downloads,
//! starts when something needs a model and stops when nothing has for a while. One model is in
//! memory at a time and does one request at a time, the most urgent first.

use crate::download::download_file;
use crate::{ModelError, ModelFile, ModelSpec, Result, Store};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::process::{Child, Command};
use tokio::sync::oneshot;

/// The model's file, and what it sees pictures with.
pub const WEIGHTS: &str = "model.gguf";
pub const PICTURES: &str = "mmproj.gguf";

/// How long an unused model stays in memory.
pub const IDLE: Duration = Duration::from_secs(5 * 60);
/// Loading a large model from a slow disk takes minutes.
const LOAD: Duration = Duration::from_secs(10 * 60);
/// The most words (tokens) of one answer: small models sometimes repeat themselves for ever.
const MAX_ANSWER: &str = "8192";
/// Memory for prompts to go back to, in MiB: the assistant's long one survives a document read in
/// between.
const PROMPT_CACHE: &str = "1024";

const PROGRAM: &str = "llama-server";

/// Who goes first when several wait for the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    /// Photos to describe: thousands, and nobody waits for them.
    Background,
    /// Documents and transactions that just came in.
    Work,
    /// Someone is waiting for the answer.
    Person,
}

/// The catalog's name for the build this server needs.
pub fn platform() -> String {
    let mut p = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    if cfg!(target_os = "linux") && crate::hardware::render_node() {
        p.push_str("-vulkan");
    }
    p
}

/// Why llama.cpp's builds can't run here, if they can't.
pub fn unsupported() -> Option<String> {
    if cfg!(not(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(
            target_os = "linux",
            target_env = "gnu",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )
    ))) {
        return Some(format!(
            "there is no build for {} on {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
    }
    let needed = if cfg!(target_arch = "aarch64") {
        38
    } else {
        34
    };
    match glibc() {
        Some((2, minor)) if minor < needed => Some(format!(
            "it needs glibc 2.{needed} or newer (Debian 13, Ubuntu 24.04), this system has 2.{minor}"
        )),
        _ => None,
    }
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn glibc() -> Option<(u32, u32)> {
    // SAFETY: returns a static C string.
    let v = unsafe { std::ffi::CStr::from_ptr(libc::gnu_get_libc_version()) };
    let (major, minor) = v.to_str().ok()?.split_once('.')?;
    Some((major.parse().ok()?, minor.split('.').next()?.parse().ok()?))
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn glibc() -> Option<(u32, u32)> {
    None
}

struct Running {
    model: String,
    child: Child,
    access: Access,
}

/// How to reach the running model: OpenAI's API at `url`.
#[derive(Debug, Clone)]
pub struct Access {
    pub url: String,
    pub key: String,
}

/// What waits for the model, and whether it is taken.
#[derive(Default)]
struct Queue {
    taken: bool,
    waiting: Vec<(Priority, oneshot::Sender<Turn>)>,
}

/// The right to use the model, passed on when dropped.
struct Turn(Arc<Mutex<Queue>>);

impl Drop for Turn {
    fn drop(&mut self) {
        let next = {
            let mut q = self.0.lock().unwrap();
            // The most urgent, and among those the first that came.
            let best = q.waiting.iter().map(|w| w.0).max();
            match best.and_then(|p| q.waiting.iter().position(|w| w.0 == p)) {
                Some(i) => q.waiting.remove(i).1,
                None => {
                    q.taken = false;
                    return;
                }
            }
        };
        // Whoever gave up waiting drops the turn it gets, which passes it on.
        let _ = next.send(Turn(self.0.clone()));
    }
}

async fn turn(queue: &Arc<Mutex<Queue>>, priority: Priority) -> Turn {
    let wait = {
        let mut q = queue.lock().unwrap();
        if !q.taken {
            q.taken = true;
            None
        } else {
            let (tx, rx) = oneshot::channel();
            q.waiting.push((priority, tx));
            Some(rx)
        }
    };
    match wait {
        None => Turn(queue.clone()),
        Some(rx) => rx.await.expect("a turn always passes to who waits"),
    }
}

struct Inner {
    running: Option<Running>,
    used: Instant,
}

pub struct Llm {
    store: Store,
    builds: BTreeMap<String, ModelFile>,
    /// The operator's own `llama-server` (built for CUDA, say) instead of the downloaded one.
    program: Option<PathBuf>,
    http: reqwest::Client,
    idle: Duration,
    queue: Arc<Mutex<Queue>>,
    /// Only locked by who has the turn, and by [`Llm::stop`].
    inner: tokio::sync::Mutex<Inner>,
}

/// A model ready to answer. Nothing else uses it until this is dropped.
pub struct Session {
    pub access: Access,
    llm: Arc<Llm>,
    _turn: Turn,
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Ok(mut i) = self.llm.inner.try_lock() {
            i.used = Instant::now();
        }
    }
}

impl Llm {
    /// `program` (`HOMY_LLAMA_SERVER`) replaces the one downloaded from `builds`.
    pub fn new(
        store: Store,
        builds: BTreeMap<String, ModelFile>,
        program: Option<PathBuf>,
    ) -> Self {
        let llm = Self {
            store,
            builds,
            program,
            http: reqwest::Client::new(),
            idle: IDLE,
            queue: Arc::default(),
            inner: tokio::sync::Mutex::new(Inner {
                running: None,
                used: Instant::now(),
            }),
        };
        llm.stop_leftover();
        llm
    }

    /// Another time than [`IDLE`].
    pub fn with_idle(mut self, idle: Duration) -> Self {
        self.idle = idle;
        self
    }

    fn dir(&self) -> PathBuf {
        self.store.root().join(".llama")
    }

    fn pid_file(&self) -> PathBuf {
        self.dir().join("pid")
    }

    pub fn log_file(&self) -> PathBuf {
        self.dir().join("llama-server.log")
    }

    /// Bytes of the program still to download before a model can run.
    pub fn missing_bytes(&self) -> u64 {
        match (&self.program, self.builds.get(&platform())) {
            (None, Some(b)) if !self.build_dir(b).exists() => b.size,
            _ => 0,
        }
    }

    fn build_dir(&self, b: &ModelFile) -> PathBuf {
        self.dir().join(&b.sha256[..16])
    }

    /// The program, downloaded and unpacked if it isn't here yet.
    pub async fn program(&self) -> Result<PathBuf> {
        if let Some(p) = &self.program {
            return Ok(p.clone());
        }
        if let Some(why) = unsupported() {
            return Err(ModelError::Unsupported(why));
        }
        let platform = platform();
        let build = self
            .builds
            .get(&platform)
            .ok_or_else(|| ModelError::Unsupported(format!("there is no build for {platform}")))?;
        let dir = self.build_dir(build);
        if let Some(p) = find(&dir) {
            return Ok(p);
        }
        let archive = self.dir().join(&build.name);
        download_file(&self.http, build, &archive, |_| {}).await?;
        let (root, to) = (self.dir(), dir.clone());
        tokio::task::spawn_blocking(move || unpack(&archive, &root, &to))
            .await
            .map_err(|e| ModelError::Runtime(e.to_string()))??;
        find(&dir).ok_or_else(|| ModelError::Runtime(format!("the archive has no {PROGRAM}")))
    }

    /// The model `spec`, loaded and free: waits for its turn, then starts it unless it runs.
    pub async fn session(
        self: &Arc<Self>,
        spec: &ModelSpec,
        priority: Priority,
    ) -> Result<Session> {
        if !self.store.installed(spec) {
            return Err(ModelError::NotInstalled(spec.id.clone()));
        }
        let turn = turn(&self.queue, priority).await;
        let mut inner = self.inner.lock().await;
        let alive = match inner.running.as_mut() {
            Some(r) => r.model == spec.id && matches!(r.child.try_wait(), Ok(None)),
            None => false,
        };
        if !alive {
            self.halt(&mut inner).await;
            inner.running = Some(self.start(spec).await?);
            self.watch();
        }
        inner.used = Instant::now();
        let access = inner.running.as_ref().expect("just started").access.clone();
        drop(inner);
        Ok(Session {
            access,
            llm: self.clone(),
            _turn: turn,
        })
    }

    async fn start(&self, spec: &ModelSpec) -> Result<Running> {
        let llm = spec
            .llm
            .as_ref()
            .ok_or_else(|| ModelError::Unknown(spec.id.clone()))?;
        let program = self.program().await?;
        tokio::fs::create_dir_all(self.dir()).await?;
        let log = std::fs::File::create(self.log_file())?;
        // A port that is free now. Only this machine can reach it, and only with the key.
        let port = std::net::TcpListener::bind("127.0.0.1:0")?
            .local_addr()?
            .port();
        let key: String = (0..32)
            .map(|_| format!("{:02x}", rand::random::<u8>()))
            .collect();
        let mut cmd = Command::new(&program);
        cmd.arg("--model")
            .arg(self.store.path(&spec.id, WEIGHTS))
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args(["--ctx-size", &llm.context.to_string()])
            .args(["--parallel", "1", "--predict", MAX_ANSWER])
            .args(["--cache-ram", PROMPT_CACHE])
            .args(["--reasoning", "off", "--jinja", "--no-ui"])
            // The likeliest answer, always: amounts, dates and tools are no place for chance.
            .args(["--temp", "0"])
            .env("LLAMA_API_KEY", &key)
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .kill_on_drop(true);
        if spec.file(PICTURES).is_some() {
            cmd.arg("--mmproj").arg(self.store.path(&spec.id, PICTURES));
        }
        let started = Instant::now();
        let mut child = cmd
            .spawn()
            .map_err(|e| ModelError::Runtime(format!("cannot start {}: {e}", program.display())))?;
        if let Some(pid) = child.id() {
            let _ = std::fs::write(self.pid_file(), pid.to_string());
        }
        let root = format!("http://127.0.0.1:{port}");
        loop {
            if let Some(status) = child.try_wait()? {
                return Err(ModelError::Runtime(format!(
                    "{} stopped while loading ({status}): {}",
                    spec.name,
                    self.last_words()
                )));
            }
            let health = self
                .http
                .get(format!("{root}/health"))
                .timeout(Duration::from_secs(5))
                .send()
                .await;
            if health.is_ok_and(|r| r.status().is_success()) {
                break;
            }
            if started.elapsed() > LOAD {
                return Err(ModelError::Runtime(format!(
                    "{} takes too long to load",
                    spec.name
                )));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        tracing::info!(model = %spec.id, ms = started.elapsed().as_millis() as u64,
            "language model loaded");
        Ok(Running {
            model: spec.id.clone(),
            child,
            access: Access {
                url: format!("{root}/v1"),
                key,
            },
        })
    }

    /// What the program said last, for an error.
    fn last_words(&self) -> String {
        let log = std::fs::read(self.log_file()).unwrap_or_default();
        let log = String::from_utf8_lossy(&log);
        let lines: Vec<&str> = log.lines().filter(|l| !l.trim().is_empty()).collect();
        let error = lines
            .iter()
            .rev()
            .find(|l| l.to_lowercase().contains("error"));
        let said = error.or(lines.last()).copied().unwrap_or("no output");
        said.chars().take(300).collect()
    }

    /// Whether the running model stopped by itself, and what it said, for a request that failed.
    pub async fn crashed(&self) -> Option<String> {
        let mut inner = self.inner.lock().await;
        let r = inner.running.as_mut()?;
        // The connection breaks a moment before the program is gone.
        let status = tokio::time::timeout(Duration::from_secs(1), r.child.wait())
            .await
            .ok()?
            .ok()?;
        Some(format!(
            "the model stopped ({status}): {}",
            self.last_words()
        ))
    }

    /// Free the memory once nothing has used the model for a while.
    fn watch(self: &Arc<Self>) {
        let (weak, idle) = (Arc::downgrade(self), self.idle);
        tokio::spawn(async move {
            let mut wait = idle;
            loop {
                tokio::time::sleep(wait).await;
                let Some(llm) = weak.upgrade() else { return };
                let _turn = turn(&llm.queue, Priority::Background).await;
                let mut inner = llm.inner.lock().await;
                if inner.running.is_none() {
                    return;
                }
                let unused = inner.used.elapsed();
                if unused >= idle {
                    llm.halt(&mut inner).await;
                    tracing::info!("language model unloaded");
                    return;
                }
                wait = idle - unused;
            }
        });
    }

    async fn halt(&self, inner: &mut Inner) {
        if let Some(mut r) = inner.running.take() {
            let _ = r.child.kill().await;
            let _ = std::fs::remove_file(self.pid_file());
        }
    }

    /// The model in memory now.
    pub async fn loaded(&self) -> Option<String> {
        let mut inner = self.inner.lock().await;
        let r = inner.running.as_mut()?;
        matches!(r.child.try_wait(), Ok(None)).then(|| r.model.clone())
    }

    /// Stop the program now, whatever it is doing: the server stops.
    pub async fn stop(&self) {
        let mut inner = self.inner.lock().await;
        self.halt(&mut inner).await;
    }

    /// Stop `id` before its files are deleted, once it has finished what it is doing.
    pub async fn unload(&self, id: &str) {
        let _turn = turn(&self.queue, Priority::Person).await;
        let mut inner = self.inner.lock().await;
        if inner.running.as_ref().is_some_and(|r| r.model == id) {
            self.halt(&mut inner).await;
        }
    }

    /// A server that was killed leaves its program running.
    fn stop_leftover(&self) {
        let Some(pid) = std::fs::read_to_string(self.pid_file())
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
        else {
            return;
        };
        let _ = std::fs::remove_file(self.pid_file());
        let pid = sysinfo::Pid::from_u32(pid);
        let Ok(mut s) = sysinfo::System::new() else {
            return;
        };
        s.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::Some(&[pid]),
            true,
            sysinfo::ProcessRefreshKind::nothing().with_cmd(sysinfo::UpdateKind::Always),
        );
        // Another program may have that number by now: ours names this store's models.
        if let Some(p) = s.process(pid).filter(|p| {
            p.cmd()
                .iter()
                .any(|a| Path::new(a).starts_with(self.store.root()))
        }) {
            tracing::info!(%pid, "stopping a language model left by a server that was killed");
            p.kill();
        }
    }
}

/// `llama-server` somewhere under a build's folder.
fn find(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join(PROGRAM);
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path().join(PROGRAM))
        .find(|p| p.is_file())
}

/// Unpack `archive` (a tar.gz) into `to`, and drop the archive and older builds under `root`.
fn unpack(archive: &Path, root: &Path, to: &Path) -> Result<()> {
    for e in std::fs::read_dir(root)?.flatten() {
        if e.path().is_dir() {
            std::fs::remove_dir_all(e.path())?;
        }
    }
    // Renamed once complete, so a stop half-way leaves no broken program.
    let partial = to.with_extension("partial");
    std::fs::create_dir_all(&partial)?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(std::fs::File::open(archive)?));
    tar.set_preserve_permissions(true);
    tar.unpack(&partial)?;
    std::fs::rename(&partial, to)?;
    std::fs::remove_file(archive)?;
    Ok(())
}
