//! SMB 2/3 shares through the pure-Rust `smb2` client. Paths are `/`-separated below the share's
//! Homy folder; folders are created as needed.

use crate::{DirListing, Entry, Meta, Result, StorageError};
use bytes::Bytes;
use smb2::{ClientConfig, ErrorKind, SmbClient, Tree};
use std::ops::Range;
use std::time::{Duration, UNIX_EPOCH};
use tokio::sync::Mutex;

pub(crate) struct SmbStore {
    config: ClientConfig,
    share: String,
    root: String,
    conn: Mutex<Option<(SmbClient, Tree)>>,
}

fn map(e: smb2::Error) -> StorageError {
    match e.kind() {
        ErrorKind::NotFound => StorageError::NotFound,
        _ => StorageError::Other(e.to_string()),
    }
}

fn seconds(t: smb2::pack::FileTime) -> Option<i64> {
    t.to_system_time()
        .and_then(|s| s.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
}

impl SmbStore {
    pub(crate) fn new(
        host: &str,
        port: u16,
        share: &str,
        domain: Option<&str>,
        user: &str,
        password: &str,
        root: &str,
    ) -> Self {
        Self {
            config: ClientConfig {
                addr: format!("{host}:{port}"),
                timeout: Duration::from_secs(10),
                username: user.to_string(),
                password: password.to_string(),
                domain: domain.unwrap_or("").trim().to_string(),
                auto_reconnect: true,
                ..Default::default()
            },
            share: share.trim_matches(['/', '\\']).to_string(),
            root: root.trim_matches('/').to_string(),
            conn: Mutex::new(None),
        }
    }

    /// The path within the share.
    fn inner(&self, key: &str) -> String {
        let key = key.trim_matches('/');
        match (self.root.is_empty(), key.is_empty()) {
            (true, _) => key.to_string(),
            (false, true) => self.root.clone(),
            (false, false) => format!("{}/{key}", self.root),
        }
    }

    /// Run `f` on a connected share; a failed connection is dropped so the next call redials.
    async fn with<T>(
        &self,
        f: impl AsyncFnOnce(&mut SmbClient, &mut Tree) -> std::result::Result<T, smb2::Error>,
    ) -> Result<T> {
        let mut guard = self.conn.lock().await;
        if guard.is_none() {
            let mut client = SmbClient::connect(self.config.clone()).await.map_err(map)?;
            let tree = client.connect_share(&self.share).await.map_err(map)?;
            *guard = Some((client, tree));
        }
        let (client, tree) = guard.as_mut().expect("connected");
        match f(client, tree).await {
            Ok(v) => Ok(v),
            Err(e) => {
                let kind = e.kind();
                let mapped = map(e);
                if !matches!(
                    kind,
                    ErrorKind::NotFound | ErrorKind::AlreadyExists | ErrorKind::AccessDenied
                ) {
                    *guard = None;
                }
                Err(mapped)
            }
        }
    }

    async fn ensure_parents(&self, path: &str) -> Result<()> {
        let parts: Vec<&str> = path.split('/').collect();
        let mut current = String::new();
        for part in &parts[..parts.len().saturating_sub(1)] {
            if !current.is_empty() {
                current.push('/');
            }
            current.push_str(part);
            let dir = current.clone();
            let r = self
                .with(async |c, t| match c.create_directory(t, &dir).await {
                    Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(()),
                    other => other,
                })
                .await;
            r?;
        }
        Ok(())
    }

    pub(crate) async fn put(&self, key: &str, bytes: &Bytes) -> Result<()> {
        let path = self.inner(key);
        self.ensure_parents(&path).await?;
        self.with(async |c, t| c.write_file(t, &path, bytes).await.map(|_| ()))
            .await
    }

    pub(crate) async fn get(&self, key: &str, range: Option<Range<u64>>) -> Result<Bytes> {
        let path = self.inner(key);
        let data = self.with(async |c, t| c.read_file(t, &path).await).await?;
        Ok(match range {
            None => Bytes::from(data),
            Some(r) => {
                let len = data.len() as u64;
                let (s, e) = (r.start.min(len) as usize, r.end.min(len) as usize);
                Bytes::copy_from_slice(&data[s..e])
            }
        })
    }

    pub(crate) async fn stat(&self, key: &str) -> Result<Meta> {
        let path = self.inner(key);
        let info = self.with(async |c, t| c.stat(t, &path).await).await?;
        if info.is_directory {
            return Err(StorageError::NotFound);
        }
        Ok(Meta {
            size: info.size,
            modified: seconds(info.modified),
        })
    }

    pub(crate) async fn delete(&self, key: &str) -> Result<()> {
        let path = self.inner(key);
        self.with(async |c, t| c.delete_file(t, &path).await).await
    }

    pub(crate) async fn rename(&self, from: &str, to: &str) -> Result<()> {
        let (from, to) = (self.inner(from), self.inner(to));
        self.ensure_parents(&to).await?;
        // Replace what's there, like the other backends.
        let _ = self.with(async |c, t| c.delete_file(t, &to).await).await;
        self.with(async |c, t| c.rename(t, &from, &to).await).await
    }

    pub(crate) async fn list(&self, prefix: &str) -> Result<Vec<Entry>> {
        let mut out = Vec::new();
        let mut pending = vec![prefix.trim_matches('/').to_string()];
        while let Some(dir) = pending.pop() {
            let inner = self.inner(&dir);
            let entries = match self
                .with(async |c, t| c.list_directory(t, &inner).await)
                .await
            {
                Ok(e) => e,
                Err(StorageError::NotFound) => continue,
                Err(e) => return Err(e),
            };
            for e in entries {
                if e.name == "." || e.name == ".." {
                    continue;
                }
                let path = if dir.is_empty() {
                    e.name.clone()
                } else {
                    format!("{dir}/{}", e.name)
                };
                if e.is_directory {
                    pending.push(path);
                } else {
                    out.push(Entry {
                        path,
                        meta: Meta {
                            size: e.size,
                            modified: seconds(e.modified),
                        },
                    });
                }
            }
        }
        Ok(out)
    }

    pub(crate) async fn list_dir(&self, path: &str) -> Result<DirListing> {
        let inner = self.inner(path);
        let entries = self
            .with(async |c, t| c.list_directory(t, &inner).await)
            .await?;
        let mut out = DirListing::default();
        for e in entries {
            if e.name == "." || e.name == ".." {
                continue;
            }
            if e.is_directory {
                out.folders.push(e.name);
            } else {
                out.files.push(e.name);
            }
        }
        Ok(out)
    }

    pub(crate) async fn create_dir(&self, path: &str) -> Result<()> {
        // Every part but the last is made: end with an empty one.
        self.ensure_parents(&format!("{}/", self.inner(path))).await
    }
}
