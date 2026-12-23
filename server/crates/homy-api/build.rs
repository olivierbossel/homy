fn main() {
    // `embed-web` builds apps/homy/dist into the binary: it must exist (`pnpm build` first).
    if std::env::var_os("CARGO_FEATURE_EMBED_WEB").is_some() {
        let dist = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../apps/homy/dist");
        println!("cargo:rerun-if-changed={}", dist.display());
        if !dist.join("index.html").is_file() {
            panic!(
                "the embed-web feature needs the built web app in {}: run `pnpm --filter @homy/app build`",
                dist.display()
            );
        }
    }
}
