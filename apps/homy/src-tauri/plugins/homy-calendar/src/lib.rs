//! Homy calendars on Android. A system account ("Homy") with a sync adapter keeps the member's
//! CalDAV calendars in step with the phone's calendar, so every Android calendar app shows them.
//! The work happens in Kotlin; the app calls it as `plugin:homy-calendar|<command>`. On other
//! platforms the plugin does nothing and its commands don't exist (Apple devices use a
//! configuration profile instead).

use tauri::{
    Runtime,
    plugin::{Builder, TauriPlugin},
};

/// Initializes the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("homy-calendar")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            _api.register_android_plugin("ch.homy.calendar", "HomyCalendarPlugin")?;
            Ok(())
        })
        .build()
}
