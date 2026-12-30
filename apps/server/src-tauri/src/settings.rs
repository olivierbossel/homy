//! What this app keeps for itself, in `server-app.json` beside `homy.toml`. The server's own options
//! are in `homy.toml` (`options.rs`), where it refuses names that it doesn't know.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Where backups go; `None`: `backups` in the data folder.
    pub backup_folder: Option<PathBuf>,
    /// Updates install by themselves when nobody is working.
    pub auto_update: bool,
}

fn file(config: &Path) -> PathBuf {
    config.with_file_name("server-app.json")
}

/// Its defaults when there is no file, or one that can't be read: nothing in it is needed to start.
pub fn read(config: &Path) -> Settings {
    std::fs::read(file(config))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn write(config: &Path, settings: &Settings) -> Result<(), String> {
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    crate::options::save(&file(config), &text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_kept_and_a_broken_file_is_the_defaults() {
        let d = std::env::temp_dir().join(format!("homy-settings-{}", std::process::id()));
        let config = d.join("homy.toml");
        assert_eq!(read(&config), Settings::default());
        let mine = Settings {
            backup_folder: Some("/mnt/nas".into()),
            auto_update: true,
        };
        write(&config, &mine).unwrap();
        assert_eq!(read(&config), mine);
        std::fs::write(d.join("server-app.json"), "{").unwrap();
        assert_eq!(read(&config), Settings::default());
        std::fs::remove_dir_all(d).unwrap();
    }
}
