//! Blob storage. The installation keeps files on the server's disk (or one S3 bucket); a household
//! can connect its own storages: S3-compatible buckets, WebDAV, SFTP, SMB shares and, for the
//! installation admin, folders on the server.

mod smb;

use bytes::Bytes;
use opendal::{
    ErrorKind, Operator,
    layers::{RetryLayer, TimeoutLayer},
    services,
};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("object not found")]
    NotFound,
    #[error("{0}")]
    Other(String),
}

impl From<opendal::Error> for StorageError {
    fn from(e: opendal::Error) -> Self {
        match e.kind() {
            ErrorKind::NotFound => Self::NotFound,
            _ => Self::Other(e.to_string()),
        }
    }
}

pub type Result<T> = std::result::Result<T, StorageError>;

/// A kind of storage and how to reach it.
#[derive(Debug, Clone)]
pub enum Backend {
    /// A folder on the server.
    Folder { path: PathBuf },
    /// Any S3-compatible bucket (AWS, MinIO, R2, B2, Wasabi, Garage…).
    S3 {
        bucket: String,
        region: Option<String>,
        endpoint: Option<String>,
        access_key_id: Option<String>,
        secret_access_key: Option<String>,
    },
    /// WebDAV (Nextcloud, ownCloud, most NAS).
    Webdav {
        url: String,
        username: Option<String>,
        password: Option<String>,
    },
    /// SFTP over SSH, with a password or a private key file.
    Sftp {
        host: String,
        port: u16,
        user: String,
        password: Option<String>,
        key_path: Option<PathBuf>,
    },
    /// An SMB 2/3 share (Windows, Samba, Synology, QNAP…).
    Smb {
        host: String,
        port: u16,
        share: String,
        domain: Option<String>,
        user: String,
        password: String,
    },
    /// In memory, for tests.
    Memory,
}

/// The installation's own storage, from the environment.
pub type StorageConfig = Backend;

/// Size and modification time of a stored object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meta {
    pub size: u64,
    /// Unix seconds, when the storage knows it.
    pub modified: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct Entry {
    /// Path relative to the storage's root, `/`-separated, without a leading slash.
    pub path: String,
    pub meta: Meta,
}

/// What a folder holds, one level deep.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DirListing {
    /// Names of the folders directly in it.
    pub folders: Vec<String>,
    /// Names of the files directly in it.
    pub files: Vec<String>,
}

#[derive(Clone)]
enum Inner {
    Dal(Operator),
    Smb(Arc<smb::SmbStore>),
}

#[derive(Clone)]
pub struct Storage {
    inner: Inner,
}

impl std::fmt::Debug for Storage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Storage")
    }
}

fn clean(key: &str) -> String {
    key.trim_start_matches('/').to_string()
}

fn root_of(root: &str) -> String {
    let r = root.trim().trim_matches('/');
    if r.is_empty() {
        "/".into()
    } else {
        format!("/{r}/")
    }
}

impl Storage {
    /// Open a storage. `root` is the folder within it that Homy uses ("" for its top).
    pub fn open(backend: &Backend) -> Result<Self> {
        Self::open_at(backend, "")
    }

    pub fn open_at(backend: &Backend, root: &str) -> Result<Self> {
        let root = root_of(root);
        let op = match backend {
            Backend::Folder { path } => {
                std::fs::create_dir_all(path).map_err(|e| StorageError::Other(e.to_string()))?;
                let base = path.join(root.trim_matches('/'));
                Operator::new(services::Fs::default().root(&base.to_string_lossy()))?
            }
            Backend::S3 {
                bucket,
                region,
                endpoint,
                access_key_id,
                secret_access_key,
            } => {
                let mut b = services::S3::default().bucket(bucket).root(&root);
                b = b.region(region.as_deref().unwrap_or("us-east-1"));
                if let Some(e) = endpoint {
                    b = b.endpoint(e);
                }
                if let Some(k) = access_key_id {
                    b = b.access_key_id(k);
                }
                if let Some(s) = secret_access_key {
                    b = b.secret_access_key(s);
                }
                Operator::new(b)?
            }
            Backend::Webdav {
                url,
                username,
                password,
            } => {
                let mut b = services::Webdav::default().endpoint(url).root(&root);
                if let Some(u) = username {
                    b = b.username(u);
                }
                if let Some(p) = password {
                    b = b.password(p);
                }
                Operator::new(b)?
            }
            Backend::Sftp {
                host,
                port,
                user,
                password,
                key_path,
            } => {
                let mut b = services::Sftp::default()
                    .endpoint(&format!("ssh://{host}:{port}"))
                    .user(user)
                    .root(&root)
                    .known_hosts_strategy("accept");
                if let Some(p) = password {
                    b = b.password(p);
                }
                if let Some(k) = key_path {
                    b = b.key(&k.to_string_lossy());
                }
                Operator::new(b)?
            }
            Backend::Smb {
                host,
                port,
                share,
                domain,
                user,
                password,
            } => {
                return Ok(Self {
                    inner: Inner::Smb(Arc::new(smb::SmbStore::new(
                        host,
                        *port,
                        share,
                        domain.as_deref(),
                        user,
                        password,
                        root.trim_matches('/'),
                    ))),
                });
            }
            Backend::Memory => Operator::new(services::Memory::default())?,
        };
        Ok(Self {
            inner: Inner::Dal(
                op.layer(
                    TimeoutLayer::new()
                        .with_timeout(Duration::from_secs(60))
                        .with_io_timeout(Duration::from_secs(20)),
                )
                .layer(RetryLayer::new().with_max_times(2)),
            ),
        })
    }

    /// In-memory store for tests.
    pub fn memory() -> Self {
        Self::open(&Backend::Memory).expect("memory storage")
    }

    pub async fn put(&self, key: &str, bytes: Bytes) -> Result<()> {
        let key = clean(key);
        match &self.inner {
            Inner::Dal(op) => {
                op.write(&key, bytes).await?;
                Ok(())
            }
            Inner::Smb(s) => s.put(&key, &bytes).await,
        }
    }

    pub async fn get(&self, key: &str) -> Result<Bytes> {
        let key = clean(key);
        match &self.inner {
            Inner::Dal(op) => Ok(op.read(&key).await?.to_bytes()),
            Inner::Smb(s) => s.get(&key, None).await,
        }
    }

    /// Part of an object.
    pub async fn get_range(&self, key: &str, range: Range<u64>) -> Result<Bytes> {
        let key = clean(key);
        match &self.inner {
            Inner::Dal(op) => Ok(op.read_with(&key).range(range).await?.to_bytes()),
            Inner::Smb(s) => s.get(&key, Some(range)).await,
        }
    }

    /// Delete an object; deleting one that doesn't exist is fine.
    pub async fn delete(&self, key: &str) -> Result<()> {
        let key = clean(key);
        let r = match &self.inner {
            Inner::Dal(op) => op.delete(&key).await.map_err(StorageError::from),
            Inner::Smb(s) => s.delete(&key).await,
        };
        match r {
            Ok(()) | Err(StorageError::NotFound) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Size and modification time, or `None` when nothing is there.
    pub async fn stat(&self, key: &str) -> Result<Option<Meta>> {
        let key = clean(key);
        let r = match &self.inner {
            Inner::Dal(op) => op
                .stat(&key)
                .await
                .map_err(StorageError::from)
                .map(|m| Meta {
                    size: m.content_length(),
                    modified: m.last_modified().map(|t| t.into_inner().as_second()),
                }),
            Inner::Smb(s) => s.stat(&key).await,
        };
        match r {
            Ok(m) => Ok(Some(m)),
            Err(StorageError::NotFound) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Every file under `prefix` (a folder, "" for the whole storage), recursively.
    pub async fn list(&self, prefix: &str) -> Result<Vec<Entry>> {
        let prefix = clean(prefix);
        let prefix = if prefix.is_empty() || prefix.ends_with('/') {
            prefix
        } else {
            format!("{prefix}/")
        };
        match &self.inner {
            Inner::Dal(op) => {
                let entries = op.list_with(&prefix).recursive(true).await?;
                let mut out = Vec::new();
                for e in entries {
                    if e.metadata().is_dir() {
                        continue;
                    }
                    // Listings don't always carry sizes; ask when missing.
                    let meta = if e.metadata().content_length() == 0 {
                        match self.stat(e.path()).await? {
                            Some(m) => m,
                            None => continue,
                        }
                    } else {
                        Meta {
                            size: e.metadata().content_length(),
                            modified: e
                                .metadata()
                                .last_modified()
                                .map(|t| t.into_inner().as_second()),
                        }
                    };
                    out.push(Entry {
                        path: clean(e.path()),
                        meta,
                    });
                }
                Ok(out)
            }
            Inner::Smb(s) => s.list(&prefix).await,
        }
    }

    /// The names directly in the folder `path` ("" for the top); `NotFound` when it doesn't exist.
    pub async fn list_dir(&self, path: &str) -> Result<DirListing> {
        let path = path.trim_matches('/');
        let op = match &self.inner {
            Inner::Dal(op) => op,
            Inner::Smb(s) => return s.list_dir(path).await,
        };
        let prefix = if path.is_empty() {
            String::new()
        } else {
            format!("{path}/")
        };
        let entries = op.list_with(&prefix).recursive(false).await?;
        if entries.is_empty() && !prefix.is_empty() {
            // Most services list a missing folder as an empty one.
            op.stat(&prefix).await?;
        }
        let mut out = DirListing::default();
        for e in entries {
            // Services may list the folder itself.
            let full = e.path().trim_matches('/');
            if full == path {
                continue;
            }
            let name = full.rsplit('/').next().unwrap_or(full).to_string();
            if e.metadata().is_dir() {
                out.folders.push(name);
            } else {
                out.files.push(name);
            }
        }
        Ok(out)
    }

    /// Make a folder and its parents; one that exists already is fine.
    pub async fn create_dir(&self, path: &str) -> Result<()> {
        let path = path.trim_matches('/');
        match &self.inner {
            Inner::Dal(op) => {
                op.create_dir(&format!("{path}/")).await?;
                Ok(())
            }
            Inner::Smb(s) => s.create_dir(path).await,
        }
    }

    /// Move an object, copying when the storage can't rename.
    pub async fn rename(&self, from: &str, to: &str) -> Result<()> {
        let (from, to) = (clean(from), clean(to));
        match &self.inner {
            Inner::Dal(op) => {
                let caps = op.info().capability();
                if caps.rename() {
                    op.rename(&from, &to).await?;
                } else if caps.copy() {
                    op.copy(&from, &to).await?;
                    op.delete(&from).await?;
                } else {
                    let bytes = op.read(&from).await?;
                    op.write(&to, bytes).await?;
                    op.delete(&from).await?;
                }
                Ok(())
            }
            Inner::Smb(s) => s.rename(&from, &to).await,
        }
    }

    /// Check that the storage answers and Homy can write to it.
    pub async fn check(&self) -> Result<()> {
        let probe = ".homy-check";
        self.put(probe, Bytes::from_static(b"homy")).await?;
        let back = self.get(probe).await?;
        self.delete(probe).await?;
        if back.as_ref() != b"homy" {
            return Err(StorageError::Other(
                "the storage returned other bytes".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn conformance(s: &Storage) {
        s.put(
            "Photos/Family/2026/a b.jpg",
            Bytes::from_static(b"hello world"),
        )
        .await
        .unwrap();
        assert_eq!(
            s.get("Photos/Family/2026/a b.jpg").await.unwrap(),
            "hello world"
        );
        assert_eq!(
            s.get_range("Photos/Family/2026/a b.jpg", 6..11)
                .await
                .unwrap(),
            "world"
        );
        let meta = s.stat("Photos/Family/2026/a b.jpg").await.unwrap().unwrap();
        assert_eq!(meta.size, 11);
        assert!(s.stat("nope.txt").await.unwrap().is_none());
        s.put("Photos/Other/b.jpg", Bytes::from_static(b"b"))
            .await
            .unwrap();
        let mut listed: Vec<String> = s
            .list("Photos")
            .await
            .unwrap()
            .into_iter()
            .map(|e| e.path)
            .collect();
        listed.sort();
        assert_eq!(listed, ["Photos/Family/2026/a b.jpg", "Photos/Other/b.jpg"]);
        s.put("Photos/top.jpg", Bytes::from_static(b"t"))
            .await
            .unwrap();
        s.create_dir("Photos/New one/Deep").await.unwrap();
        s.create_dir("Photos/New one/Deep").await.unwrap();
        let mut level = s.list_dir("Photos").await.unwrap();
        // Live backends keep folders emptied by an earlier run.
        level.folders.retain(|f| f != "Moved");
        level.folders.sort();
        assert_eq!(level.folders, ["Family", "New one", "Other"]);
        assert_eq!(level.files, ["top.jpg"]);
        assert_eq!(
            s.list_dir("Photos/New one").await.unwrap().folders,
            ["Deep"]
        );
        assert_eq!(
            s.list_dir("Photos/New one/Deep").await.unwrap(),
            DirListing::default()
        );
        assert!(
            s.list_dir("")
                .await
                .unwrap()
                .folders
                .contains(&"Photos".to_string())
        );
        assert!(matches!(
            s.list_dir("Photos/Nowhere").await,
            Err(StorageError::NotFound)
        ));
        s.delete("Photos/top.jpg").await.unwrap();
        s.rename("Photos/Other/b.jpg", "Photos/Moved/c.jpg")
            .await
            .unwrap();
        assert_eq!(s.get("Photos/Moved/c.jpg").await.unwrap(), "b");
        assert!(matches!(
            s.get("Photos/Other/b.jpg").await,
            Err(StorageError::NotFound)
        ));
        s.delete("Photos/Moved/c.jpg").await.unwrap();
        s.delete("Photos/Moved/c.jpg").await.unwrap();
        s.delete("Photos/Family/2026/a b.jpg").await.unwrap();
        s.check().await.unwrap();
    }

    /// A storage opened at its top (as imported folders are read) sees what is under a sub-folder.
    async fn top_sees(rooted: &Storage, top: &Storage, root: &str) {
        rooted
            .put("Imported/x y.jpg", Bytes::from_static(b"top"))
            .await
            .unwrap();
        let listed: Vec<String> = top
            .list(&format!("{root}/Imported"))
            .await
            .unwrap()
            .into_iter()
            .map(|e| e.path)
            .collect();
        assert_eq!(listed, [format!("{root}/Imported/x y.jpg")]);
        let path = format!("{root}/Imported/x y.jpg");
        assert_eq!(top.get(&path).await.unwrap(), "top");
        assert!(top.stat(&path).await.unwrap().is_some_and(|m| m.size == 3));
        top.delete(&path).await.unwrap();
        assert!(rooted.stat("Imported/x y.jpg").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn folder_and_memory() {
        let dir = std::env::temp_dir().join(format!("homy-storage-{}", std::process::id()));
        let b = Backend::Folder { path: dir.clone() };
        let s = Storage::open_at(&b, "Homy").unwrap();
        conformance(&s).await;
        top_sees(&s, &Storage::open_at(&b, "").unwrap(), "Homy").await;
        let _ = std::fs::remove_dir_all(dir);
        conformance(&Storage::memory()).await;
    }

    /// Run with a live server, e.g. `HOMY_TEST_S3=http://127.0.0.1:9000` (bucket `homy`,
    /// minioadmin/minioadmin), `HOMY_TEST_WEBDAV=http://127.0.0.1:8081/` (homy/homy),
    /// `HOMY_TEST_SFTP=127.0.0.1:2222` (homy/homy, writable `upload`),
    /// `HOMY_TEST_SMB=127.0.0.1:1445` (share `homy`, homy/homy).
    #[tokio::test]
    async fn live_backends() {
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        if let Some(url) = env("HOMY_TEST_S3") {
            let b = Backend::S3 {
                bucket: "homy".into(),
                region: None,
                endpoint: Some(url),
                access_key_id: Some("minioadmin".into()),
                secret_access_key: Some("minioadmin".into()),
            };
            let s = Storage::open_at(&b, "conformance").unwrap();
            conformance(&s).await;
            top_sees(&s, &Storage::open_at(&b, "").unwrap(), "conformance").await;
        }
        if let Some(url) = env("HOMY_TEST_WEBDAV") {
            let b = Backend::Webdav {
                url,
                username: Some("homy".into()),
                password: Some("homy".into()),
            };
            let s = Storage::open_at(&b, "conformance").unwrap();
            conformance(&s).await;
            top_sees(&s, &Storage::open_at(&b, "").unwrap(), "conformance").await;
        }
        if let Some(addr) = env("HOMY_TEST_SFTP") {
            let (host, port) = addr.split_once(':').unwrap();
            let b = Backend::Sftp {
                host: host.into(),
                port: port.parse().unwrap(),
                user: "homy".into(),
                password: Some("homy".into()),
                key_path: None,
            };
            let s = Storage::open_at(&b, "upload/conformance").unwrap();
            conformance(&s).await;
            top_sees(&s, &Storage::open_at(&b, "").unwrap(), "upload/conformance").await;
        }
        if let Some(addr) = env("HOMY_TEST_SMB") {
            let (host, port) = addr.split_once(':').unwrap();
            let b = Backend::Smb {
                host: host.into(),
                port: port.parse().unwrap(),
                share: "homy".into(),
                domain: None,
                user: "homy".into(),
                password: "homy".into(),
            };
            let s = Storage::open_at(&b, "conformance").unwrap();
            conformance(&s).await;
            top_sees(&s, &Storage::open_at(&b, "").unwrap(), "conformance").await;
        }
    }
}
