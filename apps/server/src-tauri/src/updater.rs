//! Updates of Homy Server, and of the `homy-server` in it. The app reads the list of the latest release
//! (`server-app.json`, made by `scripts/update-feed.mjs`) and only installs what Homy's update key
//! signed (`tauri.conf.json`). Asked by a person, or by itself once they turned that on and
//! nobody is working. `HOMY_UPDATE_FEED` and `HOMY_UPDATE_KEY` give a development build a list to try.

use crate::{App, settings};
use serde::Serialize;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

const CHECK: Duration = Duration::from_secs(6 * 60 * 60);
const LOOK: Duration = Duration::from_secs(60);
/// Nobody changed anything for this long: an update may stop the server for a moment.
pub const QUIET: u64 = 10 * 60;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct State {
    /// This build can look for updates.
    pub on: bool,
    pub current: String,
    /// A newer version, ready to be installed.
    pub version: Option<String>,
    /// The app can replace itself. A `.deb` is the system's to install.
    pub in_place: bool,
    pub installing: bool,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Updates {
    state: Mutex<State>,
    found: Mutex<Option<Update>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn trial(name: &str) -> Option<String> {
    cfg!(debug_assertions)
        .then(|| std::env::var(name).ok())
        .flatten()
}

/// An installed app with an update key, or a development build with a list to try.
fn is_on(app: &AppHandle) -> bool {
    if cfg!(debug_assertions) {
        return trial("HOMY_UPDATE_FEED").is_some();
    }
    let updater = app.config().plugins.0.get("updater");
    let key = updater.and_then(|u| u.get("pubkey")?.as_str());
    key.is_some_and(|k| !k.is_empty())
}

pub fn state(app: &AppHandle) -> State {
    let mut s = lock(&app.state::<Updates>().state).clone();
    s.on = is_on(app);
    s.current = app.package_info().version.to_string();
    s.in_place = !cfg!(target_os = "linux") || std::env::var_os("APPIMAGE").is_some();
    s
}

fn change(app: &AppHandle, f: impl FnOnce(&mut State)) {
    f(&mut lock(&app.state::<Updates>().state));
    let now = state(app);
    crate::show_update_in_tray(app, &now);
    let _ = app.emit("update", now);
}

/// Looks for a newer version, and remembers it.
pub fn check(app: &AppHandle) -> Result<(), String> {
    if !is_on(app) {
        return Err("this build doesn't update".into());
    }
    let mut builder = app.updater_builder().timeout(Duration::from_secs(30));
    if let Some(feed) = trial("HOMY_UPDATE_FEED") {
        let feed = feed.parse().map_err(|e| format!("{e}"))?;
        builder = builder.endpoints(vec![feed]).map_err(|e| e.to_string())?;
    }
    if let Some(key) = trial("HOMY_UPDATE_KEY") {
        builder = builder.pubkey(key);
    }
    let updater = builder.build().map_err(|e| e.to_string())?;
    let mut found = tauri::async_runtime::block_on(updater.check()).map_err(|e| e.to_string())?;
    if let Some(update) = &mut found {
        // The limit was for the list: a download takes what it takes.
        update.timeout = None;
    }
    let version = found.as_ref().map(|u| u.version.clone());
    *lock(&app.state::<Updates>().found) = found;
    change(app, |s| {
        s.version = version;
        s.error = None;
    });
    Ok(())
}

/// Downloads the update, stops the server, puts the new app in place and opens it. The server only
/// stops once the download is whole and signed. When installing fails, it starts again.
/// `only_if`: asked again after the download, which may take minutes.
pub fn install(app: &AppHandle, only_if: impl Fn() -> bool) -> Result<(), String> {
    {
        let updates = app.state::<Updates>();
        let mut s = lock(&updates.state);
        if s.installing {
            return Ok(());
        }
        s.installing = true;
    }
    change(app, |s| s.error = None);
    let done = replace(app, only_if);
    // Only reached when it isn't installed: the app has gone otherwise.
    change(app, |s| {
        s.installing = false;
        s.error = done.as_ref().err().cloned();
    });
    done
}

fn replace(app: &AppHandle, only_if: impl Fn() -> bool) -> Result<(), String> {
    let update = lock(&app.state::<Updates>().found)
        .clone()
        .ok_or("no update is waiting")?;
    let bytes = tauri::async_runtime::block_on(update.download(|_, _| {}, || {}))
        .map_err(|e| e.to_string())?;
    if !only_if() {
        return Ok(());
    }
    let homy = app.state::<App>();
    // Not while a backup is written: it would be cut.
    if homy.server.status().backing_up || homy.restoring() {
        return Err("a backup is under way".into());
    }
    homy.server.stop();
    if let Err(e) = update.install(bytes) {
        homy.server.start(&homy.binary, &homy.config);
        return Err(e.to_string());
    }
    app.restart()
}

/// Looks now and every few hours, and installs when the person wants that and nobody is working.
pub fn watch(app: AppHandle) {
    if !is_on(&app) {
        return;
    }
    std::thread::spawn(move || {
        let mut checked: Option<Instant> = None;
        // Tried once by itself until the next look: a download that fails isn't repeated each minute.
        let mut tried = false;
        loop {
            if checked.is_none_or(|t| t.elapsed() >= CHECK) {
                // Without a network, or before the first release: looked for again later. The person
                // sees an error only when they asked.
                if let Err(e) = check(&app) {
                    eprintln!("no list of updates: {e}");
                }
                checked = Some(Instant::now());
                tried = false;
            }
            let homy = app.state::<App>();
            let now = state(&app);
            let wanted = || settings::read(&homy.config).auto_update && homy.server.is_quiet(QUIET);
            if !tried && now.version.is_some() && now.in_place && !now.installing && wanted() {
                // Someone who began to work during the download is left alone, until the next minute.
                tried = install(&app, wanted).is_err();
            }
            std::thread::sleep(LOOK);
        }
    });
}
