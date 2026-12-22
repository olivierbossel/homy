/// Native commands, called from the app as `plugin:homy-photos|<command>`.
const COMMANDS: &[&str] = &[
    "info",
    "status",
    "permission",
    "folders",
    "configure",
    "sync",
    "free",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .ios_path("ios")
        .build();
}
