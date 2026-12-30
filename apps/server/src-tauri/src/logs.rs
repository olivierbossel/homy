//! What the server says, for the window and in files: `server.log`, then `server.1.log` (older) to
//! `server.4.log`. Kept across restarts, to read what came before a crash.

use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Lines in the window.
const LINES: usize = 2000;
const FILE_BYTES: u64 = 5 * 1024 * 1024;
const FILES: usize = 5;

pub struct Logs {
    lines: VecDeque<String>,
    /// `None`: no folder could be written. The window still shows the lines.
    dir: Option<PathBuf>,
    file: Option<File>,
    bytes: u64,
    most: u64,
}

impl Logs {
    /// Goes on where the last run of the app ended.
    pub fn open(dir: Option<PathBuf>) -> Logs {
        let dir = dir.filter(|d| fs::create_dir_all(d).is_ok());
        let mut logs = Logs {
            lines: VecDeque::new(),
            file: None,
            bytes: 0,
            most: FILE_BYTES,
            dir,
        };
        if let Some(dir) = logs.dir.clone() {
            // A new file may have begun a moment before the app closed.
            for n in [1, 0] {
                let read = fs::read(path(&dir, n)).unwrap_or_default();
                for line in String::from_utf8_lossy(&read).lines() {
                    logs.show(line.into());
                }
            }
            logs.append_to(&dir);
        }
        logs
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    pub fn lines(&self) -> Vec<String> {
        self.lines.iter().cloned().collect()
    }

    pub fn add(&mut self, line: String) {
        if self.bytes >= self.most {
            self.rotate();
        }
        if let Some(file) = &mut self.file {
            // A full disk stops the files, not the window.
            if file.write_all(format!("{line}\n").as_bytes()).is_ok() {
                self.bytes += line.len() as u64 + 1;
            }
        }
        self.show(line);
    }

    fn show(&mut self, line: String) {
        if self.lines.len() == LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }

    fn append_to(&mut self, dir: &Path) {
        let mut open = OpenOptions::new();
        open.create(true).append(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
        self.file = open.open(path(dir, 0)).ok();
        self.bytes = self
            .file
            .as_ref()
            .and_then(|f| f.metadata().ok())
            .map_or(0, |m| m.len());
    }

    fn rotate(&mut self) {
        let Some(dir) = self.dir.clone() else { return };
        // Closed first: Windows doesn't rename an open file.
        self.file = None;
        for n in (0..FILES - 1).rev() {
            let _ = fs::rename(path(&dir, n), path(&dir, n + 1));
        }
        self.append_to(&dir);
    }
}

fn path(dir: &Path, n: usize) -> PathBuf {
    dir.join(match n {
        0 => "server.log".into(),
        n => format!("server.{n}.log"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("homy-logs-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn they_are_there_after_a_restart() {
        let d = folder("kept");
        let mut logs = Logs::open(Some(d.clone()));
        logs.add("before the crash é".into());
        drop(logs);
        let mut logs = Logs::open(Some(d.clone()));
        logs.add("after".into());
        assert_eq!(logs.lines(), ["before the crash é", "after"]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(d.join("server.log"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn old_files_make_room() {
        let d = folder("rotated");
        let mut logs = Logs::open(Some(d.clone()));
        logs.most = 10;
        for n in 0..20 {
            logs.add(format!("line {n:05}"));
        }
        let mut names: Vec<_> = fs::read_dir(&d)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "server.1.log",
                "server.2.log",
                "server.3.log",
                "server.4.log",
                "server.log"
            ]
        );
        let newest = fs::read_to_string(d.join("server.log")).unwrap();
        let oldest = fs::read_to_string(d.join("server.4.log")).unwrap();
        assert_eq!((&*newest, &*oldest), ("line 00019\n", "line 00015\n"));
        // The window holds them all.
        assert_eq!(logs.lines().len(), 20);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn without_a_folder_the_window_still_shows_them() {
        let mut logs = Logs::open(None);
        for n in 0..LINES + 1 {
            logs.add(n.to_string());
        }
        assert_eq!(logs.lines().len(), LINES);
        assert_eq!(logs.lines()[0], "1");
    }
}
