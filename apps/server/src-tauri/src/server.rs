//! The life of `homy-server`, run with `serve --managed` (homy-api's `managed.rs`): one JSON object
//! a line, events on its stdout, commands on its stdin, logs on its stderr. It stops when its
//! stdin closes, so it never outlives this app.

use crate::logs::Logs;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Requests in progress end, then the database writes what it holds.
const STOP: Duration = Duration::from_secs(60);
/// After this long running, earlier crashes are forgotten.
const STEADY: Duration = Duration::from_secs(600);

/// How long to wait before starting it again after this many crashes in a row; `None`: give up.
fn backoff(crashes: u32) -> Option<Duration> {
    match crashes {
        1 => Some(Duration::from_secs(2)),
        2 => Some(Duration::from_secs(10)),
        3 => Some(Duration::from_secs(60)),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Stopped,
    Starting,
    Running,
    Stopping,
    /// It crashed, and starts again at `restart_at`.
    Restarting,
    Failed,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tunnel {
    pub running: bool,
    pub ticket: Option<String>,
    pub connected: bool,
    pub error: Option<String>,
}

/// How the server is, as the window shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Status {
    pub phase: Phase,
    pub version: Option<String>,
    pub name: Option<String>,
    pub port: Option<u16>,
    pub addresses: Vec<String>,
    pub first_run: bool,
    pub tunnel: Tunnel,
    /// Why it failed: a word of the server (`port`, `space`…), or `crashed`, `missing`.
    pub reason: Option<String>,
    pub message: Option<String>,
    /// When it starts again by itself, in milliseconds since 1970.
    pub restart_at: Option<u64>,
    pub backing_up: bool,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum Event {
    Starting {
        version: String,
    },
    Ready {
        version: String,
        name: String,
        port: u16,
        addresses: Vec<String>,
        first_run: bool,
    },
    Tunnel(Tunnel),
    Backup {
        file: PathBuf,
        error: Option<String>,
    },
    Failed {
        reason: String,
        message: String,
    },
    Activity {
        quiet_for: Option<u64>,
    },
    Stopping,
    /// Of a newer server.
    #[serde(other)]
    Other,
}

/// What the app hears about the server.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum News {
    Status(Status),
    Backup {
        file: PathBuf,
        error: Option<String>,
    },
}

type Hear = dyn Fn(News) + Send + Sync;

#[derive(Default)]
struct Inner {
    status: Status,
    /// Which run the threads belong to: what an earlier one says late is not about this one.
    run: u64,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    /// In a row.
    crashes: u32,
    ready_at: Option<Instant>,
    /// The answer to `activity`, once it came: seconds since the last change.
    activity: Option<Option<u64>>,
}

#[derive(Clone)]
pub struct Server {
    inner: Arc<(Mutex<Inner>, Condvar)>,
    hear: Arc<Hear>,
    logs: Arc<Mutex<Logs>>,
    backoff: fn(u32) -> Option<Duration>,
}

impl Server {
    pub fn new(logs: Logs, hear: impl Fn(News) + Send + Sync + 'static) -> Server {
        Server {
            inner: Arc::default(),
            hear: Arc::new(hear),
            logs: Arc::new(Mutex::new(logs)),
            backoff,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self) -> Status {
        self.lock().status.clone()
    }

    pub fn logs(&self) -> Vec<String> {
        self.log().lines()
    }

    pub fn logs_folder(&self) -> Option<PathBuf> {
        self.log().dir().map(Path::to_path_buf)
    }

    fn log(&self) -> MutexGuard<'_, Logs> {
        self.logs.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn change(&self, run: u64, f: impl FnOnce(&mut Status)) {
        let mut inner = self.lock();
        if inner.run != run {
            return;
        }
        let before = inner.status.clone();
        f(&mut inner.status);
        if inner.status != before {
            let now = inner.status.clone();
            drop(inner);
            self.inner.1.notify_all();
            (self.hear)(News::Status(now));
        }
    }

    /// Starts it unless it runs. How it goes comes as news.
    pub fn start(&self, binary: &Path, config: &Path) {
        self.launch(binary, config, None);
    }

    /// `after`: the run that crashed. Nothing starts when something else happened since.
    fn launch(&self, binary: &Path, config: &Path, after: Option<u64>) {
        let mut inner = self.lock();
        if inner.child.is_some() || after.is_some_and(|run| run != inner.run) {
            return;
        }
        if after.is_none() {
            inner.crashes = 0;
        }
        inner.ready_at = None;
        inner.run += 1;
        let run = inner.run;
        inner.status = Status {
            phase: Phase::Starting,
            ..Default::default()
        };
        let mut command = Command::new(binary);
        command
            .args(["serve", "--managed", "--config"])
            .arg(config)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // A `.env` in the folder the app was opened from isn't this server's.
        if let Some(dir) = config.parent() {
            command.current_dir(dir);
        }
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            windows_sys::Win32::System::Threading::CREATE_NO_WINDOW,
        );
        let mut child = match command.spawn() {
            Ok(c) => c,
            Err(e) => {
                drop(inner);
                self.change(run, |s| {
                    s.phase = Phase::Failed;
                    s.reason = Some("missing".into());
                    s.message = Some(e.to_string());
                });
                return;
            }
        };
        let (out, err) = (child.stdout.take(), child.stderr.take());
        inner.stdin = child.stdin.take();
        inner.child = Some(child);
        let now = inner.status.clone();
        drop(inner);
        (self.hear)(News::Status(now));

        let me = self.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(err.unwrap()).lines().map_while(Result::ok) {
                me.log().add(line);
            }
        });
        let me = self.clone();
        let (binary, config) = (binary.to_path_buf(), config.to_path_buf());
        let (watcher, watched) = (self.clone(), (binary.clone(), config.clone()));
        std::thread::spawn(move || {
            for line in BufReader::new(out.unwrap()).lines().map_while(Result::ok) {
                if let Ok(event) = serde_json::from_str(&line) {
                    me.on(run, event);
                }
            }
            // Its stdout closes when it ends.
            me.ended(run, &binary, &config);
        });
        // Unless a program it started holds it open (Postgres, a language model).
        std::thread::spawn(move || {
            while watcher.goes_on(run) {
                std::thread::sleep(Duration::from_millis(500));
            }
            // Its last words are read first.
            std::thread::sleep(Duration::from_secs(1));
            watcher.ended(run, &watched.0, &watched.1);
        });
    }

    /// Whether the process of this run is still there.
    fn goes_on(&self, run: u64) -> bool {
        let mut inner = self.lock();
        inner.run == run
            && inner
                .child
                .as_mut()
                .is_some_and(|c| matches!(c.try_wait(), Ok(None)))
    }

    fn on(&self, run: u64, event: Event) {
        match event {
            Event::Starting { version } => self.change(run, |s| s.version = Some(version)),
            Event::Ready {
                version,
                name,
                port,
                addresses,
                first_run,
            } => {
                self.lock().ready_at = Some(Instant::now());
                self.change(run, |s| {
                    // Told to stop while it was starting.
                    if s.phase == Phase::Starting {
                        s.phase = Phase::Running;
                    }
                    s.version = Some(version);
                    s.name = Some(name);
                    s.port = Some(port);
                    s.addresses = addresses;
                    s.first_run = first_run;
                })
            }
            Event::Tunnel(t) => self.change(run, |s| s.tunnel = t),
            Event::Backup { file, error } => {
                self.change(run, |s| s.backing_up = false);
                (self.hear)(News::Backup { file, error });
            }
            Event::Activity { quiet_for } => {
                self.lock().activity = Some(quiet_for);
                self.inner.1.notify_all();
            }
            Event::Failed { reason, message } => self.change(run, |s| {
                s.reason = Some(reason);
                s.message = Some(message);
            }),
            Event::Stopping => self.change(run, |s| s.phase = Phase::Stopping),
            Event::Other => {}
        }
    }

    fn ended(&self, run: u64, binary: &Path, config: &Path) {
        let child = {
            let mut inner = self.lock();
            // Seen twice: its stdout closed, and the process ended.
            if inner.run != run || inner.child.is_none() {
                return;
            }
            inner.stdin = None;
            inner.child.take()
        };
        let code = child.and_then(|mut c| c.wait().ok());
        let wait = {
            let mut inner = self.lock();
            // Stopped since, or a cause that would come back.
            if inner.run != run
                || inner.status.phase == Phase::Stopping
                || inner.status.reason.is_some()
            {
                None
            } else {
                if inner.ready_at.is_some_and(|t| t.elapsed() >= STEADY) {
                    inner.crashes = 0;
                }
                inner.crashes += 1;
                (self.backoff)(inner.crashes)
            }
        };
        self.change(run, |s| {
            let asked = s.phase == Phase::Stopping && s.reason.is_none();
            let version = s.version.take();
            if asked {
                *s = Status {
                    version,
                    ..Default::default()
                };
                return;
            }
            let why = code.map(|c| c.to_string()).unwrap_or_default();
            *s = Status {
                phase: if wait.is_some() {
                    Phase::Restarting
                } else {
                    Phase::Failed
                },
                version,
                reason: Some(s.reason.take().unwrap_or_else(|| "crashed".into())),
                message: Some(s.message.take().unwrap_or(why)),
                restart_at: wait.and_then(|w| {
                    let at = (SystemTime::now() + w).duration_since(UNIX_EPOCH).ok()?;
                    u64::try_from(at.as_millis()).ok()
                }),
                ..Default::default()
            };
        });
        if let Some(wait) = wait {
            let me = self.clone();
            let (binary, config) = (binary.to_path_buf(), config.to_path_buf());
            std::thread::spawn(move || {
                std::thread::sleep(wait);
                me.launch(&binary, &config, Some(run));
            });
        }
    }

    fn tell(&self, command: serde_json::Value) -> Result<(), String> {
        let mut inner = self.lock();
        let stdin = inner.stdin.as_mut().ok_or("the server isn't running")?;
        writeln!(stdin, "{command}")
            .and_then(|()| stdin.flush())
            .map_err(|e| e.to_string())
    }

    pub fn set_tunnel(&self, on: bool) -> Result<(), String> {
        self.tell(serde_json::json!({"command": "tunnel", "on": on}))
    }

    /// One at a time: the server prepares each in the same folder.
    pub fn backup(&self, file: &Path) -> Result<(), String> {
        let run = {
            let inner = self.lock();
            if inner.status.backing_up {
                return Err("a backup is under way".into());
            }
            inner.run
        };
        self.change(run, |s| s.backing_up = true);
        let told = self.tell(serde_json::json!({"command": "backup", "file": file}));
        if told.is_err() {
            self.change(run, |s| s.backing_up = false);
        }
        told
    }

    /// Whether it can stop for a moment without disturbing anyone: nothing changed for `seconds`, and no
    /// backup is written. A server that doesn't say (an older one, a busy one) isn't quiet.
    pub fn is_quiet(&self, seconds: u64) -> bool {
        {
            let mut inner = self.lock();
            match inner.status.phase {
                Phase::Running if !inner.status.backing_up => inner.activity = None,
                Phase::Stopped | Phase::Failed => return true,
                _ => return false,
            }
        }
        if self
            .tell(serde_json::json!({"command": "activity"}))
            .is_err()
        {
            return false;
        }
        let (inner, _) = self
            .inner
            .1
            .wait_timeout_while(self.lock(), Duration::from_secs(5), |i| {
                i.activity.is_none()
            })
            .unwrap_or_else(|e| e.into_inner());
        inner
            .activity
            .is_some_and(|quiet| quiet.is_none_or(|s| s >= seconds))
    }

    /// Stops it and waits until it has. A server that doesn't answer is ended: its database
    /// recovers at the next start.
    pub fn stop(&self) {
        let run = {
            let mut inner = self.lock();
            if inner.child.is_none() {
                // A failure stays to be read. A restart that waits, or an end that is being looked
                // at, is of an earlier run from now on.
                if !matches!(inner.status.phase, Phase::Stopped | Phase::Failed) {
                    inner.run += 1;
                    let run = inner.run;
                    drop(inner);
                    self.change(run, |s| *s = Status::default());
                }
                return;
            }
            inner.run
        };
        self.change(run, |s| s.phase = Phase::Stopping);
        let _ = self.tell(serde_json::json!({"command": "stop"}));
        self.lock().stdin = None;
        let end = Instant::now() + STOP;
        let mut inner = self.lock();
        while inner.run == run && !matches!(inner.status.phase, Phase::Stopped | Phase::Failed) {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                if let Some(child) = inner.child.as_mut() {
                    let _ = child.kill();
                }
                return;
            }
            inner = self
                .inner
                .1
                .wait_timeout(inner, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{MutexGuard, PoisonError, mpsc};

    /// One test at a time writes a program and starts it: Linux refuses to start a file that is still
    /// open for writing, and a process that another test starts meanwhile holds it open for a moment.
    fn alone() -> MutexGuard<'static, ()> {
        static ONE: Mutex<()> = Mutex::new(());
        ONE.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A stand-in for homy-server: a shell script that speaks its lines.
    fn stand_in(name: &str, script: &str) -> (PathBuf, PathBuf) {
        let d = std::env::temp_dir().join(format!("homy-run-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let bin = d.join("homy-server");
        std::fs::write(&bin, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        (bin, d.join("homy.toml"))
    }

    fn server() -> (Server, mpsc::Receiver<News>) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let mut s = Server::new(Logs::open(None), move |n| drop(tx.lock().unwrap().send(n)));
        s.backoff = |_| None;
        (s, rx)
    }

    fn until(rx: &mpsc::Receiver<News>, phase: Phase) -> Status {
        loop {
            match rx.recv_timeout(Duration::from_secs(10)).expect("no news") {
                News::Status(s) if s.phase == phase => return s,
                _ => {}
            }
        }
    }

    const READY: &str = r#"echo '{"event":"starting","version":"1.2.3"}'
echo '{"event":"ready","version":"1.2.3","name":"Maison","port":8787,"addresses":["http://localhost:8787"],"data_dir":"/d","first_run":true}'
echo '{"event":"of tomorrow"}'
echo a log >&2"#;

    #[test]
    fn it_starts_obeys_and_stops() {
        let _alone = alone();
        let script = format!(
            r#"{READY}
while read line; do case "$line" in
  *backup*) echo '{{"event":"backup","file":"/b.tar.gz","error":null}}';;
  *activity*) echo '{{"event":"activity","quiet_for":90}}';;
  *stop*) echo '{{"event":"stopping"}}'; exit 0;;
esac; done"#
        );
        let (bin, config) = stand_in("life", &script);
        let (s, rx) = server();
        s.start(&bin, &config);
        let ready = until(&rx, Phase::Running);
        assert_eq!(ready.name.as_deref(), Some("Maison"));
        assert!(ready.first_run);
        s.backup(Path::new("/b.tar.gz")).unwrap();
        assert!(until(&rx, Phase::Running).backing_up);
        assert!(!until(&rx, Phase::Running).backing_up);
        let done = rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(matches!(done, News::Backup { error: None, .. }), "{done:?}");
        // The last change was 90 seconds ago.
        assert!(s.is_quiet(60) && !s.is_quiet(120));
        s.stop();
        assert_eq!(s.status().phase, Phase::Stopped);
        assert_eq!(s.logs(), ["a log"]);
        assert!(s.set_tunnel(true).is_err());
        // And again: nothing of the first run is left.
        s.start(&bin, &config);
        until(&rx, Phase::Running);
        s.stop();
    }

    #[test]
    fn it_says_why_it_could_not_start() {
        let _alone = alone();
        let (bin, config) = stand_in(
            "port",
            r#"echo '{"event":"failed","reason":"port","message":"taken"}'; exit 4"#,
        );
        let (s, rx) = server();
        s.start(&bin, &config);
        let failed = until(&rx, Phase::Failed);
        assert_eq!(failed.reason.as_deref(), Some("port"));
        assert_eq!(failed.message.as_deref(), Some("taken"));
    }

    #[test]
    fn a_crash_and_a_missing_program_are_failures() {
        let _alone = alone();
        let (bin, config) = stand_in("crash", &format!("{READY}\nexit 9"));
        let (s, rx) = server();
        s.start(&bin, &config);
        assert_eq!(until(&rx, Phase::Failed).reason.as_deref(), Some("crashed"));
        s.start(Path::new("/nowhere/homy-server"), &config);
        assert_eq!(until(&rx, Phase::Failed).reason.as_deref(), Some("missing"));
    }

    #[test]
    fn it_waits_longer_after_each_crash_then_gives_up() {
        let seconds: Vec<_> = (1..=4).map(|n| backoff(n).map(|d| d.as_secs())).collect();
        assert_eq!(seconds, [Some(2), Some(10), Some(60), None]);
    }

    #[test]
    fn it_starts_again_after_a_crash() {
        let _alone = alone();
        // Crashes the first time only.
        let (bin, config) = stand_in(
            "again",
            &format!("{READY}\n[ -e once ] && read line && exit 0\ntouch once; exit 9"),
        );
        let (mut s, rx) = server();
        s.backoff = |n| (n == 1).then_some(Duration::from_millis(10));
        s.start(&bin, &config);
        let waits = until(&rx, Phase::Restarting);
        assert_eq!(waits.reason.as_deref(), Some("crashed"));
        assert!(waits.restart_at.is_some());
        assert_eq!(until(&rx, Phase::Running).restart_at, None);
        s.stop();
        assert_eq!(s.status().phase, Phase::Stopped);
    }

    #[test]
    fn it_gives_up_after_too_many_crashes() {
        let _alone = alone();
        let (bin, config) = stand_in("often", "echo run >> runs; exit 9");
        let (mut s, rx) = server();
        s.backoff = |n| (n <= 3).then_some(Duration::from_millis(5));
        s.start(&bin, &config);
        assert_eq!(until(&rx, Phase::Failed).reason.as_deref(), Some("crashed"));
        let runs = std::fs::read_to_string(config.with_file_name("runs")).unwrap();
        assert_eq!(runs.lines().count(), 4);
    }

    #[test]
    fn a_cause_it_names_is_not_tried_again() {
        let _alone = alone();
        let (bin, config) = stand_in(
            "named",
            r#"echo '{"event":"failed","reason":"space","message":"full"}'; exit 2"#,
        );
        let (mut s, rx) = server();
        s.backoff = |_| Some(Duration::ZERO);
        s.start(&bin, &config);
        loop {
            match rx.recv_timeout(Duration::from_secs(10)).expect("no news") {
                News::Status(s) if s.phase == Phase::Failed => break,
                News::Status(s) => assert_ne!(s.phase, Phase::Restarting),
                _ => {}
            }
        }
    }

    #[test]
    fn stopping_cancels_a_restart() {
        let _alone = alone();
        let (bin, config) = stand_in("cancel", "echo run >> runs; exit 9");
        let (mut s, rx) = server();
        s.backoff = |_| Some(Duration::from_millis(200));
        s.start(&bin, &config);
        until(&rx, Phase::Restarting);
        s.stop();
        assert_eq!(s.status(), Status::default());
        // Longer than the wait: nothing else can show that it never comes.
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_ok());
        assert!(rx.recv_timeout(Duration::from_millis(400)).is_err());
        let runs = std::fs::read_to_string(config.with_file_name("runs")).unwrap();
        assert_eq!(runs.lines().count(), 1);
    }

    /// What the server started may outlive it, and hold its stdout open.
    #[test]
    fn a_crash_is_seen_while_a_program_it_started_goes_on() {
        let _alone = alone();
        let (bin, config) = stand_in("held", &format!("{READY}\nsleep 20 &\nexit 9"));
        let (s, rx) = server();
        let begun = Instant::now();
        s.start(&bin, &config);
        until(&rx, Phase::Failed);
        assert!(begun.elapsed() < Duration::from_secs(8));
    }
}
