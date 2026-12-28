#[cfg(feature = "e2e")]
mod driver;
mod remote;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // First: a `homy://` link starts a second app on Windows and Linux, and this one takes it.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        use tauri::Manager;
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }));
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_barcode_scanner::init());
    builder
        .plugin(tauri_plugin_opener::init())
        // Setting the app up: `homy://` links, the servers of the home network.
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_homy_discovery::init())
        // Phone backup (iOS and Android only; nothing on desktop).
        .plugin(tauri_plugin_homy_photos::init())
        // Homy calendars in the phone's calendar (Android only; Apple uses a profile).
        .plugin(tauri_plugin_homy_calendar::init())
        // Reach Homy from anywhere through its tunnel.
        .manage(remote::Tunnel::default())
        .setup(|_app| {
            #[cfg(feature = "e2e")]
            driver::start(_app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            remote::remote_open,
            remote::remote_close
        ])
        .run(tauri::generate_context!())
        .expect("error while running Homy");
}
