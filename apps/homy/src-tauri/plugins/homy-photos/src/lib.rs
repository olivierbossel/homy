//! Phone backup for Homy. The work happens in native code (Swift with PhotoKit on iOS, Kotlin
//! with MediaStore on Android), which the app calls directly as `plugin:homy-photos|<command>`;
//! the native side also runs backups in the background, without the web view. On desktop the
//! plugin does nothing and its commands don't exist.

use tauri::{
    Runtime,
    plugin::{Builder, TauriPlugin},
};

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_homy_photos);

/// Initializes the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("homy-photos")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            _api.register_android_plugin("ch.homy.photos", "HomyPhotosPlugin")?;
            #[cfg(target_os = "ios")]
            _api.register_ios_plugin(init_plugin_homy_photos)?;
            Ok(())
        })
        .build()
}
