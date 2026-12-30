//! The backups in the window. `homy-server` lists and checks them (`backup.rs` in homy-api), so that
//! this works while the server is stopped too.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// As `homy-server backups` prints it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    pub file: PathBuf,
    /// `whole`, or `before_update`.
    pub kind: String,
    pub bytes: u64,
    pub created_at: String,
    pub version: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Backups {
    pub folder: PathBuf,
    /// The one that is used unless the person chooses another.
    pub usual: bool,
    /// A folder that was chosen, and isn't there now: its disk isn't connected.
    pub missing: bool,
    /// Lost together with the data.
    pub same_disk: bool,
    pub list: Vec<Backup>,
}

/// In the data folder: backups made before updates are always there.
pub fn usual(data: &Path) -> PathBuf {
    data.join("backups")
}

/// Where a new backup called `name` goes. `chosen` has to be there: making it would fill the disk
/// that its own is normally connected to.
pub fn target(data: &Path, chosen: Option<&Path>, name: &str) -> Result<PathBuf, String> {
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', ':']) {
        return Err(format!("not a file name: {name}"));
    }
    match chosen {
        Some(folder) if !folder.is_dir() => Err(format!("{} is not there", folder.display())),
        Some(folder) => Ok(folder.join(name)),
        None => Ok(usual(data).join(name)),
    }
}

/// Deletes `file` only when it is one of those that were `listed`.
pub fn delete(file: &Path, listed: &[PathBuf]) -> Result<(), String> {
    if !listed.iter().any(|f| f == file) {
        return Err(format!("{} is not in the list", file.display()));
    }
    std::fs::remove_file(file).map_err(|e| e.to_string())
}

/// Whether both are on one disk. Not sure: no, since that only leaves out a piece of advice.
pub fn same_disk(a: &Path, b: &Path) -> bool {
    let there = |p: &Path| p.ancestors().find(|p| p.is_dir()).map(Path::to_path_buf);
    let (Some(a), Some(b)) = (there(a), there(b)) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let disk = |p: PathBuf| std::fs::metadata(p).map(|m| m.dev()).ok();
        disk(a).is_some_and(|d| disk(b) == Some(d))
    }
    #[cfg(not(unix))]
    {
        // The drive's letter, or the network share.
        let disk = |p: &PathBuf| {
            p.canonicalize()
                .ok()?
                .components()
                .next()
                .map(|c| c.as_os_str().to_owned())
        };
        disk(&a).is_some_and(|d| disk(&b) == Some(d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_was_listed_is_deleted() {
        let d = std::env::temp_dir().join(format!("homy-delete-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (mine, other) = (d.join("homy-a.tar.gz"), d.join("letter.txt"));
        std::fs::write(&mine, "x").unwrap();
        std::fs::write(&other, "x").unwrap();
        let listed = [mine.clone()];
        assert!(delete(&other, &listed).is_err());
        assert!(delete(&d.join("./x/../letter.txt"), &listed).is_err());
        assert!(other.exists());
        delete(&mine, &listed).unwrap();
        assert!(!mine.exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_new_backup_stays_in_its_folder() {
        let data = std::env::temp_dir();
        assert_eq!(
            target(&data, None, "homy-1.tar.gz").unwrap(),
            data.join("backups/homy-1.tar.gz")
        );
        for name in ["", "../a.tar.gz", "a/b", ".hidden", "C:\\a"] {
            assert!(target(&data, None, name).is_err(), "{name}");
        }
        // The disk isn't connected.
        assert!(target(&data, Some(&data.join("gone-1")), "homy-1.tar.gz").is_err());
        assert!(same_disk(&data, &data.join("not/yet")));
    }
}
