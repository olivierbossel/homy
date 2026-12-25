//! The folders of a storage, one level at a time, for the app's folder explorer: to import one,
//! to choose where Homy keeps its files (before the storage is saved too), or to pick a folder of
//! the server.

use super::Stores;
use super::import::{clean_path, ignored};
use super::locations::{self, LocationSettings};
use crate::auth::AuthContext;
use crate::households::Role;
use crate::{Error, Result, new_id};
use homy_storage::{DirListing, Storage, StorageError};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use utoipa::ToSchema;
use uuid::Uuid;

const TIMEOUT: Duration = Duration::from_secs(20);

/// A folder and what it holds, one level deep.
#[derive(Debug, Serialize, ToSchema)]
pub struct FolderListing {
    /// The folder listed; empty for the top.
    pub path: String,
    /// The way down to it, without the top.
    pub crumbs: Vec<FolderCrumb>,
    pub folders: Vec<FolderEntry>,
    /// How many files are directly in it.
    pub files: usize,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FolderCrumb {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FolderEntry {
    pub name: String,
    pub path: String,
    /// The folder where Homy keeps its own files, which can't be imported.
    pub homy: bool,
}

/// A folder of a storage as its form describes it, saved or not.
#[derive(Debug, Deserialize, ToSchema)]
pub struct BrowseStorage {
    /// The storage being edited: secrets left out of `settings` keep their stored value.
    pub location_id: Option<Uuid>,
    pub settings: LocationSettings,
    /// From the storage's top; empty for the top itself.
    #[serde(default)]
    pub path: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ServerFolder {
    /// An absolute path under one of `HOMY_STORAGE_ROOTS`.
    pub path: String,
}

fn failed(e: StorageError) -> Error {
    match e {
        StorageError::NotFound => Error::not_found("folder"),
        StorageError::Other(e) => Error::validation(format!("Couldn't connect: {e}")),
    }
}

async fn in_time<T>(run: impl Future<Output = homy_storage::Result<T>>) -> Result<T> {
    tokio::time::timeout(TIMEOUT, run)
        .await
        .map_err(|_| Error::validation("Couldn't connect: no answer within 20 seconds"))?
        .map_err(failed)
}

/// Names in the order people read them, without hidden and system ones.
fn tidy(names: Vec<String>) -> Vec<String> {
    let mut names: Vec<String> = names.into_iter().filter(|n| !ignored(n)).collect();
    names.sort_by_cached_key(|n| (n.to_lowercase(), n.clone()));
    names
}

/// `homy`: the folder where Homy keeps its files, when it is known.
fn listing(path: String, homy: Option<&str>, found: DirListing) -> FolderListing {
    let mut crumbs: Vec<FolderCrumb> = Vec::new();
    for name in path.split('/').filter(|p| !p.is_empty()) {
        let at = match crumbs.last() {
            Some(up) => format!("{}/{name}", up.path),
            None => name.to_string(),
        };
        crumbs.push(FolderCrumb {
            name: name.into(),
            path: at,
        });
    }
    let folders = tidy(found.folders)
        .into_iter()
        .map(|name| {
            let at = if path.is_empty() {
                name.clone()
            } else {
                format!("{path}/{name}")
            };
            FolderEntry {
                homy: homy.is_some_and(|h| h == at),
                name,
                path: at,
            }
        })
        .collect();
    FolderListing {
        crumbs,
        folders,
        files: tidy(found.files).len(),
        path,
    }
}

/// The folders of a connected storage, from its top.
pub async fn location(
    db: &PgPool,
    stores: &Stores,
    ctx: &AuthContext,
    id: Uuid,
    path: &str,
) -> Result<FolderListing> {
    ctx.require(Role::Owner)?;
    let row = locations::load_in(db, ctx.household_id, id).await?;
    let path = clean_path(path)?;
    let root = clean_path(&row.root)?;
    let storage = stores.location_top(db, id).await?;
    let found = in_time(storage.list_dir(&path)).await?;
    Ok(listing(
        path,
        Some(&root).filter(|r| !r.is_empty()).map(String::as_str),
        found,
    ))
}

/// The folders of a storage as described by its form. Nothing is saved.
pub async fn settings(
    db: &PgPool,
    stores: &Stores,
    ctx: &AuthContext,
    input: BrowseStorage,
) -> Result<FolderListing> {
    browse(db, stores, ctx, input, false).await
}

/// Make a folder on a storage as described by its form; answers what the new folder holds.
pub async fn create(
    db: &PgPool,
    stores: &Stores,
    ctx: &AuthContext,
    input: BrowseStorage,
) -> Result<FolderListing> {
    browse(db, stores, ctx, input, true).await
}

async fn browse(
    db: &PgPool,
    stores: &Stores,
    ctx: &AuthContext,
    input: BrowseStorage,
    create: bool,
) -> Result<FolderListing> {
    ctx.require(Role::Owner)?;
    let saved = match input.location_id {
        Some(id) => locations::load_in(db, ctx.household_id, id)
            .await?
            .settings(stores.key())
            .ok(),
        None => None,
    };
    let settings = input.settings.over(saved.as_ref())?;
    locations::authorize(db, stores, ctx, &settings).await?;
    let path = clean_path(&input.path)?;
    if create && path.is_empty() {
        return Err(Error::validation("name the folder"));
    }
    // An id of its own: a private key is written to a file while the storage is open, and the
    // saved storage's file must not change.
    let id = new_id();
    let run = async {
        let backend = settings.backend(id, stores.data_dir())?;
        let storage = Storage::open_at(&backend, "").map_err(failed)?;
        in_time(async {
            if create {
                storage.create_dir(&path).await?;
            }
            storage.list_dir(&path).await
        })
        .await
    };
    let found = run.await;
    let _ = std::fs::remove_file(locations::key_file(stores.data_dir(), id));
    Ok(listing(path, None, found?))
}

/// Where an absolute path is under the installation's roots, following links.
fn under_roots(stores: &Stores, path: &Path) -> bool {
    std::fs::canonicalize(path).is_ok_and(|real| {
        stores
            .roots()
            .iter()
            .any(|r| std::fs::canonicalize(r).is_ok_and(|r| real.starts_with(r)))
    })
}

/// The folders of the server that may be connected; without a path, `HOMY_STORAGE_ROOTS`.
pub async fn server(
    db: &PgPool,
    stores: &Stores,
    ctx: &AuthContext,
    path: &str,
) -> Result<FolderListing> {
    locations::may_use_server_folders(db, ctx).await?;
    let path = path.trim();
    if path.is_empty() {
        return Ok(FolderListing {
            path: String::new(),
            crumbs: vec![],
            folders: stores
                .roots()
                .iter()
                .filter(|r| r.is_dir())
                .map(|r| entry(r.display().to_string(), r))
                .collect(),
            files: 0,
        });
    }
    let folder = LocationSettings::Folder { path: path.into() };
    locations::authorize(db, stores, ctx, &folder).await?;
    let at = plain(path)?;
    let mut found = DirListing::default();
    let entries = std::fs::read_dir(&at)
        .map_err(|e| Error::validation(format!("this folder can't be opened: {e}")))?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !e.path().is_dir() {
            found.files.push(name);
        } else if under_roots(stores, &e.path()) {
            found.folders.push(name);
        }
    }
    Ok(FolderListing {
        crumbs: server_crumbs(stores.roots(), &at),
        folders: tidy(found.folders)
            .into_iter()
            .map(|name| {
                let path = at.join(&name);
                entry(name, &path)
            })
            .collect(),
        files: tidy(found.files).len(),
        path: at.display().to_string(),
    })
}

/// Make a folder on the server, in one that may be connected.
pub async fn create_server(
    db: &PgPool,
    stores: &Stores,
    ctx: &AuthContext,
    path: &str,
) -> Result<FolderListing> {
    locations::may_use_server_folders(db, ctx).await?;
    let at = plain(path.trim())?;
    let parent = at
        .parent()
        .filter(|p| under_roots(stores, p))
        .ok_or_else(|| {
            Error::validation(
                "this folder isn't in HOMY_STORAGE_ROOTS, the folders the installation may use",
            )
        })?;
    if !parent.is_dir() {
        return Err(Error::not_found("folder"));
    }
    match std::fs::create_dir(&at) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        other => {
            other.map_err(|e| Error::validation(format!("the folder can't be created: {e}")))?
        }
    }
    server(db, stores, ctx, &at.display().to_string()).await
}

fn entry(name: String, path: &Path) -> FolderEntry {
    FolderEntry {
        name,
        path: path.display().to_string(),
        homy: false,
    }
}

/// An absolute path without `..`, tidied (`/a//b/` → `/a/b`).
fn plain(path: &str) -> Result<PathBuf> {
    let p = Path::new(path);
    if !p.is_absolute() || p.components().any(|c| c == Component::ParentDir) {
        return Err(Error::validation("use an absolute path without `..`"));
    }
    Ok(p.components().collect())
}

/// The way from the root holding `at` down to it.
fn server_crumbs(roots: &[PathBuf], at: &Path) -> Vec<FolderCrumb> {
    let crumb = |name: String, path: &Path| FolderCrumb {
        name,
        path: path.display().to_string(),
    };
    let Some(root) = roots
        .iter()
        .filter(|r| at.starts_with(r))
        .max_by_key(|r| r.components().count())
    else {
        return vec![crumb(at.display().to_string(), at)];
    };
    let mut out = vec![crumb(root.display().to_string(), root)];
    let mut here = root.clone();
    for part in at.strip_prefix(root).into_iter().flat_map(Path::components) {
        here.push(part);
        out.push(crumb(
            part.as_os_str().to_string_lossy().into_owned(),
            &here,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listing_is_tidy_and_knows_the_way_down() {
        let l = listing(
            "photo/2019".into(),
            Some("photo/2019/Homy"),
            DirListing {
                folders: ["été", "Homy", "@eaDir", "alps", ".git"]
                    .map(String::from)
                    .to_vec(),
                files: vec!["a.jpg".into(), ".DS_Store".into()],
            },
        );
        let names: Vec<_> = l
            .folders
            .iter()
            .map(|f| (f.name.as_str(), f.homy))
            .collect();
        assert_eq!(names, [("alps", false), ("Homy", true), ("été", false)]);
        assert_eq!(l.folders[0].path, "photo/2019/alps");
        assert_eq!(l.files, 1);
        let crumbs: Vec<_> = l.crumbs.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(crumbs, ["photo", "photo/2019"]);
    }

    #[test]
    fn server_paths_start_at_their_root() {
        let roots = [PathBuf::from("/srv"), PathBuf::from("/srv/nas")];
        let crumbs: Vec<_> = server_crumbs(&roots, Path::new("/srv/nas/a/b"))
            .into_iter()
            .map(|c| (c.name, c.path))
            .collect();
        let want = [
            ("/srv/nas", "/srv/nas"),
            ("a", "/srv/nas/a"),
            ("b", "/srv/nas/a/b"),
        ]
        .map(|(n, p)| (n.to_string(), p.to_string()));
        assert_eq!(crumbs, want);
        assert!(plain("/srv/../etc").is_err());
        assert!(plain("srv").is_err());
        assert_eq!(plain("/srv//nas/").unwrap(), PathBuf::from("/srv/nas"));
    }
}
