//! The server's options, in the same `homy.toml` as `homy-server setup` (homy-api's `options.rs`).
//! Only what the window shows is read and written: anything else in the file stays as it is.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use toml_edit::{DocumentMut, Item, value};

pub const DEFAULT_PORT: u16 = 8787;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Options {
    pub data_dir: PathBuf,
    pub port: u16,
    /// `network`, `computer` (only this one), or an address.
    pub listen: String,
    /// What the apps call it; empty: the computer's name.
    pub name: String,
    pub discovery: bool,
    pub tunnel: bool,
}

/// Where `homy.toml` is: `HOMY_CONFIG`, else the system's folder for settings, as the server.
pub fn file() -> Option<PathBuf> {
    let dir = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(path) = dir("HOMY_CONFIG") {
        return Some(path);
    }
    let base = if cfg!(windows) {
        dir("APPDATA")?.join("Homy")
    } else if cfg!(target_os = "macos") {
        dir("HOME")?.join("Library/Application Support/Homy")
    } else {
        dir("XDG_CONFIG_HOME")
            .or_else(|| Some(dir("HOME")?.join(".config")))?
            .join("homy")
    };
    Some(base.join("homy.toml"))
}

/// Where a new Homy keeps its data unless the person chooses another folder.
pub fn default_data_dir() -> PathBuf {
    let dir = |k: &str| std::env::var_os(k).map(PathBuf::from).unwrap_or_default();
    if cfg!(windows) {
        dir("LOCALAPPDATA").join("Homy").join("data")
    } else if cfg!(target_os = "macos") {
        dir("HOME").join("Library/Application Support/Homy/data")
    } else {
        dir("HOME").join(".local/share/homy")
    }
}

/// `on`, `"on"`, `true` and `8787` are all fine in the file.
fn text(item: &Item) -> Option<String> {
    item.as_str()
        .map(str::to_string)
        .or_else(|| item.as_integer().map(|n| n.to_string()))
        .or_else(|| item.as_bool().map(|b| if b { "on" } else { "off" }.into()))
}

fn is_on(v: &str) -> bool {
    matches!(v.to_lowercase().as_str(), "on" | "true" | "1" | "yes")
}

fn document(path: &Path) -> Result<Option<DocumentMut>, String> {
    match std::fs::read_to_string(path) {
        Ok(t) => t.parse().map(Some).map_err(|e| format!("{e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// The options in `path`; `None` until a data folder was chosen: the first steps come then.
pub fn read(path: &Path) -> Result<Option<Options>, String> {
    let Some(doc) = document(path)? else {
        return Ok(None);
    };
    let get = |k: &str| doc.get(k).and_then(text);
    let Some(data_dir) = get("data-dir").filter(|d| !d.is_empty()) else {
        return Ok(None);
    };
    Ok(Some(Options {
        data_dir: data_dir.into(),
        port: match get("port") {
            Some(p) => p.parse().map_err(|_| format!("port = {p}"))?,
            None => DEFAULT_PORT,
        },
        listen: get("listen").unwrap_or_else(|| "network".into()),
        name: get("name").unwrap_or_default(),
        discovery: get("discovery").is_none_or(|v| is_on(&v)),
        tunnel: get("tunnel").is_some_and(|v| is_on(&v)),
    }))
}

pub fn write(path: &Path, o: &Options) -> Result<(), String> {
    if !o.data_dir.is_absolute() {
        return Err("the data folder needs its whole path".into());
    }
    let mut doc = document(path)?.unwrap_or_default();
    let switch = |on: bool| value(if on { "on" } else { "off" });
    doc["data-dir"] = value(o.data_dir.display().to_string());
    doc["port"] = value(i64::from(o.port));
    doc["listen"] = value(&o.listen);
    match o.name.trim() {
        "" => drop(doc.remove("name")),
        name => doc["name"] = value(name),
    }
    doc["discovery"] = switch(o.discovery);
    doc["tunnel"] = switch(o.tunnel);
    save(path, &doc.to_string()).map_err(|e| e.to_string())
}

/// Readable by its owner only, since `[env]` may hold keys. Never half written.
pub fn save(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let partial = path.with_extension("partial");
    let mut open = std::fs::OpenOptions::new();
    open.create(true).truncate(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    open.open(&partial)?.write_all(text.as_bytes())?;
    std::fs::rename(partial, path)
}

/// What a folder is, before it is chosen.
#[derive(Debug, PartialEq, Serialize)]
pub struct Folder {
    /// It already holds a Homy, which will be used.
    pub homy: bool,
    /// It holds other things: Homy gets a folder of its own inside.
    pub occupied: bool,
    pub writable: bool,
    pub free_bytes: Option<u64>,
}

pub fn inspect(dir: &Path) -> Folder {
    // The folder may not exist yet: its first parent that does tells the disk.
    let existing = dir.ancestors().find(|p| p.is_dir());
    let probe = existing.map(|p| p.join(format!(".homy-{}", std::process::id())));
    let writable = probe.is_some_and(|p| {
        let made = std::fs::File::create(&p).is_ok();
        let _ = std::fs::remove_file(p);
        made
    });
    let homy = dir.join("postgres/data/PG_VERSION").is_file() || dir.join("secret.key").is_file();
    let mut entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    Folder {
        homy,
        occupied: !homy && entries.any(|e| e.file_name() != ".DS_Store"),
        writable,
        free_bytes: existing.and_then(|p| fs4::available_space(p).ok()),
    }
}

/// Whether a server could listen there now.
pub fn port_is_free(port: u16) -> bool {
    // Both: on some systems, one can be taken without the other.
    port != 0
        && TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).is_ok()
        && TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
}

pub fn next_free_port(from: u16) -> Option<u16> {
    (from..=from.saturating_add(200)).find(|p| port_is_free(*p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("homy-app-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn what_the_window_does_not_show_stays() {
        let d = dir("options");
        let path = d.join("homy.toml");
        std::fs::write(
            &path,
            "# mine\nport = 9000\nupdate-backups = 9\n\n[env]\nOPENAI_API_KEY = \"k\"\n",
        )
        .unwrap();
        // No data folder yet: the first steps.
        assert_eq!(read(&path).unwrap(), None);
        let o = Options {
            data_dir: d.join("Zoé's data"),
            port: 9001,
            listen: "computer".into(),
            name: " Maison ".into(),
            discovery: false,
            tunnel: true,
        };
        write(&path, &o).unwrap();
        let back = read(&path).unwrap().unwrap();
        assert_eq!((back.port, back.name.as_str()), (9001, "Maison"));
        assert_eq!(back.data_dir, o.data_dir);
        assert!(back.tunnel && !back.discovery);
        let text = std::fs::read_to_string(&path).unwrap();
        for kept in ["# mine", "update-backups = 9", "OPENAI_API_KEY = \"k\""] {
            assert!(text.contains(kept), "{text}");
        }
        // Options come before the first table, or they would be in it.
        assert!(text.find("data-dir").unwrap() < text.find("[env]").unwrap());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_broken_file_is_never_overwritten() {
        let d = dir("broken");
        let path = d.join("homy.toml");
        std::fs::write(&path, "port = = 1").unwrap();
        assert!(read(&path).is_err());
        let o = Options {
            data_dir: d.clone(),
            port: 1,
            listen: "network".into(),
            name: String::new(),
            discovery: true,
            tunnel: false,
        };
        assert!(write(&path, &o).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "port = = 1");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn folders_are_told_apart() {
        let d = dir("folders");
        let new = inspect(&d.join("not/yet"));
        assert!(new.writable && !new.homy && !new.occupied && new.free_bytes > Some(0));
        std::fs::write(d.join("letter.txt"), "x").unwrap();
        assert!(inspect(&d).occupied);
        std::fs::write(d.join("secret.key"), "x").unwrap();
        let used = inspect(&d);
        assert!(used.homy && !used.occupied);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_taken_port_gives_the_next_free_one() {
        let taken = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
        let port = taken.local_addr().unwrap().port();
        assert!(!port_is_free(port));
        assert_ne!(next_free_port(port), Some(port));
    }
}
