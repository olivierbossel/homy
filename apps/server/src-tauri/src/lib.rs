//! Homy Server: runs `homy-server` for people who don't use a terminal. A window shows how it is and
//! changes its options, an icon in the menu bar or tray stays when the window is closed.

mod options;
mod server;

use options::{Folder, Options};
use serde::{Deserialize, Serialize};
use server::{News, Phase, Server, Status};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};

/// What the app was started with at login: no window then.
const HIDDEN: &str = "--hidden";

struct App {
    server: Server,
    /// `homy.toml`.
    config: PathBuf,
    binary: PathBuf,
    tray: Mutex<Option<Tray>>,
}

struct Tray {
    _icon: TrayIcon,
    status: MenuItem<tauri::Wry>,
    open: MenuItem<tauri::Wry>,
    toggle: MenuItem<tauri::Wry>,
    show: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
    words: Words,
}

/// The icon's menu, in the language of the window (`packages/core/src/i18n`).
#[derive(Clone, Deserialize)]
struct Words {
    running: String,
    stopped: String,
    starting: String,
    stopping: String,
    restarting: String,
    failed: String,
    open: String,
    start: String,
    stop: String,
    show: String,
    quit: String,
}

impl Default for Words {
    fn default() -> Self {
        let w = |s: &str| s.to_string();
        Words {
            running: w("Homy is running"),
            stopped: w("Homy is stopped"),
            starting: w("Homy is starting…"),
            stopping: w("Homy is stopping…"),
            restarting: w("Homy stopped by itself, and starts again"),
            failed: w("Homy could not start"),
            open: w("Open Homy"),
            start: w("Start"),
            stop: w("Stop"),
            show: w("Show window"),
            quit: w("Quit and stop Homy"),
        }
    }
}

/// `homy-server`, shipped beside this app.
fn binary() -> PathBuf {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("HOMY_SERVER_BIN") {
        return path.into();
    }
    let name = format!("homy-server{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join(&name)))
        .unwrap_or_else(|| name.into())
}

#[derive(Serialize)]
struct Setup {
    /// `None`: the first steps.
    options: Option<Options>,
    /// The settings file can't be read.
    error: Option<String>,
    default_data_dir: PathBuf,
    config: PathBuf,
}

#[tauri::command]
fn setup(app: State<App>) -> Setup {
    let read = options::read(&app.config);
    Setup {
        error: read.as_ref().err().cloned(),
        options: read.ok().flatten(),
        default_data_dir: options::default_data_dir(),
        config: app.config.clone(),
    }
}

#[tauri::command]
fn status(app: State<App>) -> Status {
    app.server.status()
}

#[tauri::command]
fn logs(app: State<App>) -> Vec<String> {
    app.server.logs()
}

#[tauri::command]
fn inspect_folder(path: PathBuf) -> Folder {
    options::inspect(&path)
}

#[derive(Serialize)]
struct Port {
    free: bool,
    /// The next free one, when it is taken.
    next: Option<u16>,
}

/// Whether the server could use `port`: its own counts as free.
#[tauri::command]
fn check_port(app: State<App>, port: u16) -> Port {
    let s = app.server.status();
    let own = s.phase == Phase::Running && s.port == Some(port);
    let free = own || options::port_is_free(port);
    Port {
        free,
        next: if free {
            None
        } else {
            options::next_free_port(port)
        },
    }
}

/// Writes the options, and starts the server again when it has to read them.
#[tauri::command(async)]
fn save(app: State<App>, options: Options) -> Result<(), String> {
    options::write(&app.config, &options)?;
    app.server.stop();
    app.server.start(&app.binary, &app.config);
    Ok(())
}

#[tauri::command(async)]
fn start(app: State<App>) {
    app.server.start(&app.binary, &app.config);
}

#[tauri::command(async)]
fn stop(app: State<App>) {
    app.server.stop();
}

#[tauri::command(async)]
fn restart(app: State<App>) {
    app.server.stop();
    app.server.start(&app.binary, &app.config);
}

/// Now, without a restart, and at the next start too.
#[tauri::command(async)]
fn set_tunnel(app: State<App>, on: bool) -> Result<(), String> {
    if let Some(mut o) = options::read(&app.config)? {
        o.tunnel = on;
        options::write(&app.config, &o)?;
    }
    app.server.set_tunnel(on)
}

/// Its end comes as news: a large household takes a while.
#[tauri::command]
fn backup(app: State<App>, file: PathBuf) -> Result<(), String> {
    app.server.backup(&file)
}

/// Replaces the data with a backup's. `homy-server` moves the files it replaces aside, and refuses
/// an archive that isn't one of its backups before it changes anything.
#[tauri::command(async)]
fn restore(app: State<App>, file: PathBuf) -> Result<(), String> {
    app.server.stop();
    let done = run_server(
        &app.binary,
        &app.config,
        &["restore".as_ref(), file.as_ref(), "--replace".as_ref()],
    );
    app.server.start(&app.binary, &app.config);
    done
}

fn run_server(binary: &Path, config: &Path, args: &[&std::ffi::OsStr]) -> Result<(), String> {
    let mut command = Command::new(binary);
    command
        .args(args)
        .arg("--config")
        .arg(config)
        .stdin(Stdio::null());
    if let Some(dir) = config.parent() {
        command.current_dir(dir);
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(
        &mut command,
        windows_sys::Win32::System::Threading::CREATE_NO_WINDOW,
    );
    let out = command.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    let last = said.lines().rev().find(|l| l.starts_with("error: "));
    Err(last.map_or_else(|| out.status.to_string(), |l| l["error: ".len()..].into()))
}

#[tauri::command]
fn tray_words(app: AppHandle, words: Words) {
    let state = app.state::<App>();
    if let Some(tray) = lock(&state).as_mut() {
        tray.words = words;
        let _ = tray.open.set_text(&tray.words.open);
        let _ = tray.show.set_text(&tray.words.show);
        let _ = tray.quit.set_text(&tray.words.quit);
    }
    show_in_tray(&app, &state.server.status());
}

fn lock<'a>(app: &'a State<App>) -> std::sync::MutexGuard<'a, Option<Tray>> {
    app.tray.lock().unwrap_or_else(|e| e.into_inner())
}

fn show_in_tray(app: &AppHandle, status: &Status) {
    let state = app.state::<App>();
    let tray = lock(&state);
    let Some(tray) = tray.as_ref() else { return };
    let w = &tray.words;
    let (now, toggle) = match status.phase {
        Phase::Running => (&w.running, &w.stop),
        Phase::Starting => (&w.starting, &w.stop),
        Phase::Stopping => (&w.stopping, &w.stop),
        Phase::Restarting => (&w.restarting, &w.stop),
        Phase::Stopped => (&w.stopped, &w.start),
        Phase::Failed => (&w.failed, &w.start),
    };
    let _ = tray.status.set_text(now);
    let _ = tray.toggle.set_text(toggle);
    let _ = tray.toggle.set_enabled(status.phase != Phase::Stopping);
    let _ = tray.open.set_enabled(status.phase == Phase::Running);
}

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn make_tray(app: &AppHandle) -> tauri::Result<Tray> {
    let words = Words::default();
    let item = |id: &str, text: &str, enabled: bool| {
        MenuItem::with_id(app, id, text, enabled, None::<&str>)
    };
    let status = item("status", &words.stopped, false)?;
    let open = item("open", &words.open, false)?;
    let toggle = item("toggle", &words.start, true)?;
    let show = item("show", &words.show, true)?;
    let quit = item("quit", &words.quit, true)?;
    let line = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[&status, &line()?, &open, &toggle, &show, &line()?, &quit],
    )?;
    let icon = TrayIconBuilder::with_id("homy")
        // macOS draws it in the color of its menu bar: white on a dark one, black on a light one.
        .icon_templated(tauri::include_image!("icons/tray.png"))
        .menu(&menu)
        .tooltip("Homy Server")
        // A click shows the menu on macOS and Linux, the window on Windows, as people expect.
        .show_menu_on_left_click(!cfg!(windows))
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => {
                if let Some(port) = app.state::<App>().server.status().port {
                    use tauri_plugin_opener::OpenerExt;
                    let url = format!("http://localhost:{port}");
                    let _ = app.opener().open_url(url, None::<&str>);
                }
            }
            "toggle" => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let state = app.state::<App>();
                    match state.server.status().phase {
                        Phase::Running | Phase::Starting | Phase::Restarting => state.server.stop(),
                        _ => state.server.start(&state.binary, &state.config),
                    }
                });
            }
            "show" => show_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
                && cfg!(windows)
            {
                show_window(tray.app_handle());
            }
        });
    Ok(Tray {
        _icon: icon.build(app)?,
        status,
        open,
        toggle,
        show,
        quit,
        words,
    })
}

fn app() -> tauri::Result<tauri::App> {
    tauri::Builder::default()
        // Opened a second time: the first one shows its window.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_window(app)
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            setup,
            status,
            logs,
            inspect_folder,
            check_port,
            save,
            start,
            stop,
            restart,
            set_tunnel,
            backup,
            restore,
            tray_words
        ])
        .on_window_event(|window, event| {
            // The server is for the whole house: closing the window leaves it running.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            let handle = app.handle().clone();
            let server = Server::new(move |news| {
                if let News::Status(s) = &news {
                    show_in_tray(&handle, s);
                }
                let _ = handle.emit("news", news);
            });
            let config = options::file().ok_or("no folder for settings")?;
            let ready = matches!(options::read(&config), Ok(Some(_)));
            app.manage(App {
                server,
                config,
                binary: binary(),
                tray: Mutex::new(None),
            });
            let tray = make_tray(app.handle())?;
            let state = app.state::<App>();
            *lock(&state) = Some(tray);
            if ready {
                state.server.start(&state.binary, &state.config);
            }
            if !ready || !std::env::args().any(|a| a == HIDDEN) {
                show_window(app.handle());
            }
            Ok(())
        })
        .build(tauri::generate_context!())
}

pub fn run() {
    let app = app().expect("error while starting Homy Server");
    app.run(|app, event| match event {
        // Quitting, from the menu, the keyboard or the system: the database is closed first.
        RunEvent::Exit => app.state::<App>().server.stop(),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_window(app),
        _ => {}
    });
}
