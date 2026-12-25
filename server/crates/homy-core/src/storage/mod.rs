//! Where a household's files live. Every file is written to the Homy server first; a household
//! owner can connect storages (S3, WebDAV, SFTP, SMB, a folder on the server) and route each kind
//! of data to one. A `storage.place` job then moves each file to its storage under a readable
//! path (`shared/Photos/2026/12/IMG_1234.jpg`), and moves it again when it is renamed or its
//! route changes. The database stays the source of truth.

pub mod browse;
pub mod crypt;
pub mod import;
pub mod layout;
pub mod locations;
pub mod place;

pub use locations::{
    ExportKey, ExportedKey, Location, LocationSettings, MoveStatus, NewLocation, Route,
    SetPrivateEncryption, SetRoutes, StorageOverview, Target, UpdateLocation,
};
pub use place::{DELETE_JOB, PLACE_JOB};

use crate::secret::ServerKey;
use crate::{Error, Result};
use chrono::{DateTime, Utc};
use homy_storage::Storage;
use sqlx::PgPool;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

/// A storage as opened, with the settings version it was opened with.
type Opened = (DateTime<Utc>, Storage);

struct Inner {
    server: Storage,
    key: ServerKey,
    data_dir: PathBuf,
    roots: Vec<PathBuf>,
    /// Opened storages by (location, at its top rather than in its Homy folder).
    open: Mutex<HashMap<(Uuid, bool), Opened>>,
}

/// The Homy server's own storage plus the households' connected storages, opened on demand.
#[derive(Clone)]
pub struct Stores(Arc<Inner>);

impl std::fmt::Debug for Stores {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Stores")
    }
}

impl Stores {
    /// `roots`: the folders on the server that may be connected as storages.
    pub fn new(server: Storage, key: ServerKey, data_dir: PathBuf, roots: Vec<PathBuf>) -> Self {
        Self(Arc::new(Inner {
            server,
            key,
            data_dir,
            roots,
            open: Mutex::new(HashMap::new()),
        }))
    }

    /// In memory, for tests.
    pub fn memory() -> Self {
        Self::new(
            Storage::memory(),
            ServerKey::from_bytes([42; 32]),
            std::env::temp_dir().join("homy-test-data"),
            Vec::new(),
        )
    }

    /// The Homy server's storage.
    pub fn server(&self) -> &Storage {
        &self.0.server
    }

    pub fn key(&self) -> &ServerKey {
        &self.0.key
    }

    pub(crate) fn data_dir(&self) -> &std::path::Path {
        &self.0.data_dir
    }

    pub(crate) fn roots(&self) -> &[PathBuf] {
        &self.0.roots
    }

    /// The storage holding files with this `location_id` (`None` = the Homy server).
    pub async fn at(&self, db: &PgPool, location: Option<Uuid>) -> Result<Storage> {
        match location {
            None => Ok(self.0.server.clone()),
            Some(id) => self.location(db, id).await,
        }
    }

    /// A connected storage, opened once and reopened after its settings change.
    pub async fn location(&self, db: &PgPool, id: Uuid) -> Result<Storage> {
        self.open(db, id, false).await
    }

    /// A connected storage from its top, above its Homy folder: where imported folders are.
    pub async fn location_top(&self, db: &PgPool, id: Uuid) -> Result<Storage> {
        self.open(db, id, true).await
    }

    /// The storage and the key to use on it: keys starting with `/` (imported files) are from
    /// the storage's top, others from its Homy folder.
    pub async fn for_key<'k>(
        &self,
        db: &PgPool,
        id: Uuid,
        key: &'k str,
    ) -> Result<(Storage, &'k str)> {
        match key.strip_prefix('/') {
            Some(rest) => Ok((self.location_top(db, id).await?, rest)),
            None => Ok((self.location(db, id).await?, key)),
        }
    }

    async fn open(&self, db: &PgPool, id: Uuid, top: bool) -> Result<Storage> {
        let row = locations::load(db, id).await?;
        if let Some((at, s)) = self.0.open.lock().expect("lock").get(&(id, top))
            && *at == row.updated_at
        {
            return Ok(s.clone());
        }
        let settings = row.settings(self.key())?;
        let backend = settings.backend(id, self.data_dir())?;
        let root = if top { "" } else { row.root.as_str() };
        let storage = match Storage::open_at(&backend, root) {
            Ok(s) => s,
            Err(e) => {
                locations::mark_unreachable(db, id, &e.to_string()).await;
                return Err(unreachable(&row.name));
            }
        };
        self.0
            .open
            .lock()
            .expect("lock")
            .insert((id, top), (row.updated_at, storage.clone()));
        Ok(storage)
    }

    pub(crate) fn forget(&self, id: Uuid) {
        let mut open = self.0.open.lock().expect("lock");
        open.remove(&(id, false));
        open.remove(&(id, true));
    }
}

/// The message for a file whose storage can't be reached.
pub(crate) fn unreachable(name: &str) -> Error {
    Error::Unavailable(format!(
        "The storage ‘{name}’ can't be reached. Your files will be back when it is."
    ))
}
