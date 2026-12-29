fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Builds that carry the migrations (see `MIGRATOR`) take them again when one is added or changed.
    let debug = std::env::var_os("CARGO_CFG_DEBUG_ASSERTIONS").is_some();
    if !debug || std::env::var_os("CARGO_FEATURE_EMBEDDED_DB").is_some() {
        println!("cargo:rerun-if-changed=migrations");
    }
}
