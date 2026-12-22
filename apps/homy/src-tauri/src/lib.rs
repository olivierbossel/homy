#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        // Phone backup (iOS and Android only; nothing on desktop).
        .plugin(tauri_plugin_homy_photos::init())
        .run(tauri::generate_context!())
        .expect("error while running Homy");
}
