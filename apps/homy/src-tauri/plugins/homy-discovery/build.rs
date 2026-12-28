/// Commands, called from the app as `plugin:homy-discovery|<command>`: in Rust on desktops, in
/// Kotlin and Swift on phones.
const COMMANDS: &[&str] = &["find", "network", "probe"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .ios_path("ios")
        .build();
}
