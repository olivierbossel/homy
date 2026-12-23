/// Native commands, called from the app as `plugin:homy-calendar|<command>`.
const COMMANDS: &[&str] = &["status", "connect", "disconnect", "sync"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
