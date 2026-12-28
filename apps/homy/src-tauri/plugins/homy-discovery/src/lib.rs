//! What setting the app up needs from the system. `find` lists the Homy servers that announce
//! themselves on the home network (mDNS, `_homy._tcp`: homy-api's `discovery.rs`). `probe` asks an
//! address for `/api/health` and says why it can't: a web view doesn't tell a refused certificate
//! from no answer. In Rust on desktops, in Kotlin and Swift on phones, with the same answers
//! (`FoundServer` and `ProbeAnswer` in `packages/core/src/setup.ts`).

use tauri::{
    Runtime,
    plugin::{Builder, TauriPlugin},
};

#[cfg(desktop)]
mod desktop;

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_homy_discovery);

/// Initializes the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    let builder = Builder::new("homy-discovery");
    #[cfg(desktop)]
    let builder = builder.invoke_handler(tauri::generate_handler![desktop::find, desktop::probe]);
    builder
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            _api.register_android_plugin("ch.homy.discovery", "HomyDiscoveryPlugin")?;
            #[cfg(target_os = "ios")]
            _api.register_ios_plugin(init_plugin_homy_discovery)?;
            Ok(())
        })
        .build()
}
