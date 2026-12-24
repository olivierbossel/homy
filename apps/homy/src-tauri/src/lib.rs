mod remote;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        // Phone backup (iOS and Android only; nothing on desktop).
        .plugin(tauri_plugin_homy_photos::init())
        // Homy calendars in the phone's calendar (Android only; Apple uses a profile).
        .plugin(tauri_plugin_homy_calendar::init())
        // Reach Homy from anywhere through its tunnel.
        .manage(remote::Tunnel::default())
        .invoke_handler(tauri::generate_handler![
            remote::remote_open,
            remote::remote_close
        ])
        .run(tauri::generate_context!())
        .expect("error while running Homy");
}
